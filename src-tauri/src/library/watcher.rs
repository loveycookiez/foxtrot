//! Live folder watcher: keeps the library in sync when audio files are deleted or moved
//! outside the app, plus the startup reconciliation pass. See ARCHITECTURE.md ("Folder watcher").
//!
//! Only removals and renames matter: create/modify events are ignored (no auto-import), except
//! that a created file may complete a rename whose halves arrived separately.
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::event::{ModifyKind, RenameMode};
use notify::{Event, EventKind, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, DebouncedEvent};
use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::library::{removal, tracks};
use crate::models::TrackId;
use crate::state::AppState;

pub const AUDIO_EXTS: [&str; 7] = ["opus", "m4a", "mp3", "flac", "ogg", "wav", "aac"];
/// How long a disappeared file is given to reappear (delete+recreate) or be paired with a new file.
const GRACE: Duration = Duration::from_secs(2);
const STARTUP_DELAY: Duration = Duration::from_secs(5);

pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTS.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// Audio files, or extension-less paths (possibly directories holding tracks).
fn relevant(p: &Path) -> bool {
    is_audio(p) || p.extension().is_none()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Removed(PathBuf),
    Renamed(PathBuf, PathBuf),
    Created(PathBuf),
}

/// Turns a raw notify event into the changes we care about.
pub fn classify(ev: &Event) -> Vec<Change> {
    let p = &ev.paths;
    let out = match &ev.kind {
        EventKind::Remove(_) => p.first().map(|a| Change::Removed(a.clone())),
        EventKind::Create(_) => p.first().map(|a| Change::Created(a.clone())),
        EventKind::Modify(ModifyKind::Name(mode)) => match (mode, p.as_slice()) {
            (RenameMode::Both, [a, b]) => Some(Change::Renamed(a.clone(), b.clone())),
            (RenameMode::From, [a, ..]) => Some(Change::Removed(a.clone())),
            (RenameMode::To, [a, ..]) => Some(Change::Created(a.clone())),
            (_, [a, ..]) => Some(if a.exists() { Change::Created(a.clone()) } else { Change::Removed(a.clone()) }),
            _ => None,
        },
        _ => None,
    };
    out.into_iter()
        .filter(|c| match c {
            Change::Removed(a) | Change::Created(a) => relevant(a),
            Change::Renamed(a, b) => relevant(a) || relevant(b),
        })
        .collect()
}

fn norm(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// True when `path` equals `prefix` or lies inside it (case-insensitive, either slash style).
pub fn path_under(prefix: &str, path: &str) -> bool {
    let (pre, p) = (norm(prefix), norm(path));
    p == pre || p.strip_prefix(&pre).is_some_and(|r| r.starts_with('\\'))
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub id: TrackId,
    pub path: String,
    pub size: u64,
    pub deadline: Instant,
}

fn ext_of(p: &str) -> String {
    Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Pairs a newly created file with a disappeared one (same extension and size). Removes and
/// returns the match.
pub fn pair_rename(pending: &mut Vec<Pending>, created: &str, size: u64) -> Option<Pending> {
    let ext = ext_of(created);
    let i = pending.iter().position(|p| p.size == size && ext_of(&p.path) == ext)?;
    Some(pending.remove(i))
}

struct Row {
    id: TrackId,
    path: String,
    size: u64,
}

fn tracks_under(app: &AppHandle, prefix: &Path) -> Vec<Row> {
    let st = app.state::<AppState>();
    let pre = prefix.to_string_lossy().to_string();
    let rows: Vec<Row> = st
        .db
        .with(|c| {
            let mut s = c.prepare("SELECT id, path, file_size FROM tracks")?;
            let r = s.query_map([], |r| {
                Ok(Row { id: r.get(0)?, path: r.get(1)?, size: r.get::<_, Option<i64>>(2)?.unwrap_or(0).max(0) as u64 })
            })?;
            Ok(r.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap_or_default();
    rows.into_iter().filter(|r| path_under(&pre, &r.path)).collect()
}

fn set_path(app: &AppHandle, id: TrackId, new_path: &str) -> bool {
    let st = app.state::<AppState>();
    let r = st.db.with(|c| {
        c.execute("UPDATE tracks SET path = ?1 WHERE id = ?2", rusqlite::params![new_path, id])?;
        Ok(())
    });
    if let Err(e) = &r {
        log::warn!("could not update path of track {id}: {e}");
    }
    r.is_ok()
}

fn emit_changed(app: &AppHandle, ids: &[TrackId]) {
    if !ids.is_empty() {
        let _ = app.emit("library:changed", serde_json::json!({ "trackIds": ids }));
    }
}

/// Rename of a file or a whole folder: rewrite the stored paths.
fn handle_rename(app: &AppHandle, from: &Path, to: &Path) {
    let from_s = from.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    let to_s = to.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    let mut changed = Vec::new();
    for r in tracks_under(app, from) {
        // Keep the remainder of the original path (after the old file/folder prefix).
        let new = format!("{}{}", to_s, &r.path[from_s.len().min(r.path.len())..]);
        if set_path(app, r.id, &new) {
            changed.push(r.id);
        }
    }
    emit_changed(app, &changed);
}

fn handle_changes(app: &AppHandle, changes: Vec<Change>, pending: &mut Vec<Pending>) {
    for c in changes {
        match c {
            Change::Renamed(from, to) => {
                if relevant(&to) {
                    handle_rename(app, &from, &to);
                } else {
                    // renamed to a non-audio name: the track's file is effectively gone
                    queue_removed(app, &from, pending);
                }
            }
            Change::Removed(p) => queue_removed(app, &p, pending),
            Change::Created(p) => {
                let ps = p.to_string_lossy().to_string();
                pending.retain(|x| norm(&x.path) != norm(&ps)); // delete + recreate in place
                if !is_audio(&p) {
                    continue;
                }
                let Ok(md) = std::fs::metadata(&p) else { continue };
                if let Some(m) = pair_rename(pending, &ps, md.len()) {
                    if set_path(app, m.id, &ps) {
                        emit_changed(app, &[m.id]);
                    }
                }
            }
        }
    }
}

fn queue_removed(app: &AppHandle, p: &Path, pending: &mut Vec<Pending>) {
    for r in tracks_under(app, p) {
        if pending.iter().all(|x| x.id != r.id) {
            pending.push(Pending { id: r.id, path: r.path, size: r.size, deadline: Instant::now() + GRACE });
        }
    }
}

/// Resolves pending removals whose grace period has passed.
fn flush_pending(app: &AppHandle, pending: &mut Vec<Pending>) {
    let now = Instant::now();
    if !pending.iter().any(|p| p.deadline <= now) {
        return;
    }
    let (expired, rest): (Vec<_>, Vec<_>) = pending.drain(..).partition(|p| p.deadline <= now);
    *pending = rest;
    let gone: Vec<TrackId> = expired.into_iter().filter(|p| !Path::new(&p.path).exists()).map(|p| p.id).collect();
    removal::remove_or_ask(app, gone, pending.len());
}

fn run(app: AppHandle, rx: mpsc::Receiver<Vec<DebouncedEvent>>) {
    let mut pending: Vec<Pending> = Vec::new();
    loop {
        let wait = if pending.is_empty() { Duration::from_secs(2) } else { Duration::from_millis(300) };
        match rx.recv_timeout(wait) {
            Ok(events) => {
                let changes = events.iter().flat_map(|e| classify(&e.event)).collect();
                handle_changes(&app, changes, &mut pending);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        flush_pending(&app, &mut pending);
    }
}

#[derive(Default)]
struct Current {
    dir: String,
    enabled: bool,
    /// Keeps the watcher alive; dropping it stops the watch and ends the worker thread.
    handle: Option<Box<dyn Any + Send>>,
}

#[derive(Default)]
struct WatcherState(Mutex<Current>);

fn config(app: &AppHandle) -> (String, bool) {
    let st = app.state::<AppState>();
    let s = st.settings.read();
    (s.music_dir.clone(), s.remove_missing_tracks)
}

fn launch(app: &AppHandle) {
    let (dir, enabled) = config(app);
    let ws = app.state::<WatcherState>();
    let mut g = ws.0.lock();
    if g.handle.is_some() && g.dir == dir && g.enabled == enabled {
        return;
    }
    g.handle = None;
    g.dir = dir.clone();
    g.enabled = enabled;
    if !enabled || dir.is_empty() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let built = new_debouncer(Duration::from_millis(500), None, move |res: DebounceEventResult| {
        if let Ok(ev) = res {
            let _ = tx.send(ev);
        }
    });
    let mut deb = match built {
        Ok(d) => d,
        Err(e) => return log::warn!("folder watcher could not start: {e}"),
    };
    if let Err(e) = deb.watch(Path::new(&dir), RecursiveMode::Recursive) {
        return log::warn!("folder watcher could not watch {dir}: {e}");
    }
    log::info!("watching {dir} for removed songs");
    let h = app.clone();
    std::thread::spawn(move || run(h, rx));
    g.handle = Some(Box::new(deb));
}

fn reconcile(app: &AppHandle) {
    if !config(app).1 {
        return;
    }
    let st = app.state::<AppState>();
    match tracks::find_missing(&st.db) {
        Ok(missing) => removal::remove_or_ask(app, missing, 0),
        Err(e) => log::warn!("startup reconciliation failed: {e}"),
    }
}

/// Call from setup after `AppState` is managed.
pub fn start(app: &AppHandle) {
    app.manage(WatcherState::default());
    launch(app);
    let h = app.clone();
    app.listen("settings:changed", move |_| {
        let h2 = h.clone();
        std::thread::spawn(move || launch(&h2));
    });
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(STARTUP_DELAY);
        reconcile(&h);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, RemoveKind};

    fn ev(kind: EventKind, paths: &[&str]) -> Event {
        let mut e = Event::new(kind);
        for p in paths {
            e = e.add_path(PathBuf::from(p));
        }
        e
    }

    #[test]
    fn audio_filter() {
        for f in ["a.opus", "a.M4A", "a.mp3", "a.flac", "a.ogg", "a.wav", "a.aac"] {
            assert!(is_audio(Path::new(f)), "{f}");
        }
        for f in ["a.jpg", "a.txt", "a.part", "a", "a.mp3.tmp"] {
            assert!(!is_audio(Path::new(f)), "{f}");
        }
    }

    #[test]
    fn classify_events() {
        let rm = ev(EventKind::Remove(RemoveKind::File), &["C:\\m\\a.mp3"]);
        assert_eq!(classify(&rm), vec![Change::Removed("C:\\m\\a.mp3".into())]);
        let img = ev(EventKind::Remove(RemoveKind::File), &["C:\\m\\a.jpg"]);
        assert!(classify(&img).is_empty());
        let both = ev(EventKind::Modify(ModifyKind::Name(RenameMode::Both)), &["C:\\m\\a.mp3", "C:\\m\\b.mp3"]);
        assert_eq!(classify(&both), vec![Change::Renamed("C:\\m\\a.mp3".into(), "C:\\m\\b.mp3".into())]);
        let from = ev(EventKind::Modify(ModifyKind::Name(RenameMode::From)), &["C:\\m\\a.flac"]);
        assert_eq!(classify(&from), vec![Change::Removed("C:\\m\\a.flac".into())]);
        let to = ev(EventKind::Modify(ModifyKind::Name(RenameMode::To)), &["C:\\m\\a.flac"]);
        assert_eq!(classify(&to), vec![Change::Created("C:\\m\\a.flac".into())]);
        // plain content modifications are ignored
        let md = ev(EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Any)), &["C:\\m\\a.mp3"]);
        assert!(classify(&md).is_empty());
        let cr = ev(EventKind::Create(CreateKind::File), &["C:\\m\\a.mp3"]);
        assert_eq!(classify(&cr), vec![Change::Created("C:\\m\\a.mp3".into())]);
    }

    #[test]
    fn prefix_matching() {
        assert!(path_under("C:\\Music\\Sub", "c:/music/sub/a.mp3"));
        assert!(path_under("C:\\Music\\a.mp3", "C:\\Music\\A.MP3"));
        assert!(!path_under("C:\\Music\\Sub", "C:\\Music\\Subway\\a.mp3"));
    }

    #[test]
    fn rename_pairing() {
        let mk = |id, path: &str, size| Pending { id, path: path.into(), size, deadline: Instant::now() };
        let mut pending = vec![mk(1, "C:\\m\\a.mp3", 100), mk(2, "C:\\m\\b.flac", 100), mk(3, "C:\\m\\c.mp3", 200)];
        assert!(pair_rename(&mut pending, "C:\\x\\new.mp3", 999).is_none());
        assert!(pair_rename(&mut pending, "C:\\x\\new.opus", 100).is_none());
        assert_eq!(pair_rename(&mut pending, "C:\\x\\new.MP3", 100).map(|p| p.id), Some(1));
        assert_eq!(pending.len(), 2);
        assert_eq!(pair_rename(&mut pending, "C:\\x\\n2.mp3", 200).map(|p| p.id), Some(3));
    }

    /// Real watcher on a temp dir: a rename and a delete must surface as the right changes.
    #[test]
    fn real_watcher_reports_rename_and_remove() {
        let dir = std::env::temp_dir().join(format!("foxtrot-watch-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut deb = new_debouncer(Duration::from_millis(200), None, move |res: DebounceEventResult| {
            if let Ok(ev) = res {
                let _ = tx.send(ev);
            }
        })
        .unwrap();
        deb.watch(&dir, RecursiveMode::Recursive).unwrap();
        let a = dir.join("a.mp3");
        let b = dir.join("b.mp3");
        std::fs::write(&a, b"12345").unwrap();
        std::thread::sleep(Duration::from_millis(600));
        std::fs::rename(&a, &b).unwrap();
        std::thread::sleep(Duration::from_millis(800));
        std::fs::remove_file(&b).unwrap();

        let deadline = Instant::now() + Duration::from_secs(6);
        let (mut renamed, mut removed) = (false, false);
        while Instant::now() < deadline && !(renamed && removed) {
            if let Ok(evs) = rx.recv_timeout(Duration::from_millis(500)) {
                for c in evs.iter().flat_map(|e| classify(&e.event)) {
                    match c {
                        Change::Renamed(f, t) if f.ends_with("a.mp3") && t.ends_with("b.mp3") => renamed = true,
                        Change::Removed(p) if p.ends_with("b.mp3") => removed = true,
                        _ => {}
                    }
                }
            }
        }
        drop(deb);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(renamed, "rename not reported");
        assert!(removed, "removal not reported");
    }
}
