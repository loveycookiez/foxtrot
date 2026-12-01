//! Live folder watcher: keeps the library in sync with the library folders and the downloads
//! folder, plus the startup reconciliation pass. See ARCHITECTURE.md ("Folder watcher").
//!
//! - Removals and renames of audio files update `track_files` (and the mirrored `tracks.path`).
//!   A track loses its last file only after a grace period, through `removal::remove_or_ask`.
//! - With `settings.watch_library_folders`, created or modified audio files are imported through
//!   `scan::import_paths` once they have stopped changing for a few seconds.
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::event::{DataChange, ModifyKind, RenameMode};
use notify::{Event, EventKind, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, DebouncedEvent};
use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::library::scan::{self, formats, group, walk};
use crate::library::{removal, tracks};
use crate::models::TrackId;
use crate::state::AppState;

/// How long a disappeared file is given to reappear (delete+recreate) or be paired with a new file.
const GRACE: Duration = Duration::from_secs(2);
/// A new or modified file is imported after this long without further changes.
const SETTLE: Duration = Duration::from_secs(4);
const STARTUP_DELAY: Duration = Duration::from_secs(5);

pub fn is_audio(p: &Path) -> bool {
    formats::is_audio(p)
}

/// Audio files, or extension-less paths (possibly directories holding tracks).
fn relevant(p: &Path) -> bool {
    is_audio(p) || p.extension().is_none()
}

/// Files that are never imported: hidden or temporary names.
fn importable(p: &Path) -> bool {
    is_audio(p)
        && p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| !n.starts_with('.') && !n.starts_with('~') && !n.starts_with('$'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Removed(PathBuf),
    Renamed(PathBuf, PathBuf),
    Created(PathBuf),
    /// Content of an audio file changed (a copy in progress, or an edit by another program).
    Modified(PathBuf),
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
        EventKind::Modify(ModifyKind::Data(DataChange::Any | DataChange::Size | DataChange::Content))
        | EventKind::Modify(ModifyKind::Any) => p.first().filter(|a| is_audio(a)).map(|a| Change::Modified(a.clone())),
        _ => None,
    };
    out.into_iter()
        .filter(|c| match c {
            Change::Removed(a) | Change::Created(a) | Change::Modified(a) => relevant(a),
            Change::Renamed(a, b) => relevant(a) || relevant(b),
        })
        .collect()
}

fn norm(p: &str) -> String {
    walk::key(p)
}

/// True when `path` equals `prefix` or lies inside it (case-insensitive, either slash style).
pub fn path_under(prefix: &str, path: &str) -> bool {
    walk::is_under(prefix, path)
}

/// A file that disappeared and may still come back (`id` is the `track_files` row).
#[derive(Debug, Clone)]
pub struct Pending {
    pub id: i64,
    pub path: String,
    pub size: u64,
    /// Stored mtime of the file (0 when unknown).
    pub mtime_ms: i64,
    pub deadline: Instant,
    /// The deadline may be pushed back while imports are still settling, but never past this.
    pub hard_deadline: Instant,
}

fn ext_of(p: &str) -> String {
    Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

fn name_of(p: &str) -> String {
    Path::new(p).file_name().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Pairs a newly created file with a disappeared one: same extension and size, and the same
/// mtime when both are known (a move keeps it). When several match, only the one with the
/// same file name is taken; otherwise nothing is paired (the import decides later).
/// Removes and returns the match.
pub fn pair_rename(pending: &mut Vec<Pending>, created: &str, size: u64, mtime_ms: i64) -> Option<Pending> {
    let ext = ext_of(created);
    let cands: Vec<usize> = pending
        .iter()
        .enumerate()
        .filter(|(_, p)| p.size == size && ext_of(&p.path) == ext && (p.mtime_ms <= 0 || mtime_ms <= 0 || p.mtime_ms == mtime_ms))
        .map(|(i, _)| i)
        .collect();
    let i = match cands.as_slice() {
        [] => return None,
        [i] => *i,
        many => {
            let n = name_of(created);
            let same: Vec<usize> = many.iter().copied().filter(|i| name_of(&pending[*i].path) == n).collect();
            match same.as_slice() {
                [i] => *i,
                _ => return None,
            }
        }
    };
    Some(pending.remove(i))
}

struct FileRow {
    mtime_ms: i64,
    id: i64,
    track_id: TrackId,
    path: String,
    size: u64,
}

fn files_under(app: &AppHandle, prefix: &Path) -> Vec<FileRow> {
    let st = app.state::<AppState>();
    let pre = prefix.to_string_lossy().to_string();
    let rows: Vec<FileRow> = st
        .db
        .with(|c| {
            let mut s = c.prepare("SELECT id, track_id, path, file_size, mtime_ms FROM track_files")?;
            let r = s.query_map([], |r| {
                Ok(FileRow { id: r.get(0)?, track_id: r.get(1)?, path: r.get(2)?, size: r.get::<_, i64>(3)?.max(0) as u64, mtime_ms: r.get(4)? })
            })?;
            Ok(r.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap_or_default();
    rows.into_iter().filter(|r| path_under(&pre, &r.path)).collect()
}

fn file_row(app: &AppHandle, file_id: i64) -> Option<FileRow> {
    let st = app.state::<AppState>();
    st.db
        .with(|c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row("SELECT id, track_id, path, file_size, mtime_ms FROM track_files WHERE id = ?1", [file_id], |r| {
                Ok(FileRow { id: r.get(0)?, track_id: r.get(1)?, path: r.get(2)?, size: r.get::<_, i64>(3)?.max(0) as u64, mtime_ms: r.get(4)? })
            })
            .optional()?)
        })
        .unwrap_or(None)
}

/// Point a file row (and the track mirroring it) at a new path.
fn set_path(app: &AppHandle, file: &FileRow, new_path: &str) -> bool {
    let st = app.state::<AppState>();
    let r = st.db.tx(|c| {
        c.execute("UPDATE track_files SET path = ?1 WHERE id = ?2", rusqlite::params![new_path, file.id])?;
        c.execute(
            "UPDATE tracks SET path = ?1 WHERE id = ?2 AND path = ?3 COLLATE NOCASE",
            rusqlite::params![new_path, file.track_id, file.path],
        )?;
        Ok(())
    });
    if let Err(e) = &r {
        log::warn!("could not update path of file {}: {e}", file.id);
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
    for r in files_under(app, from) {
        // Keep the remainder of the original path (after the old file/folder prefix).
        let new = format!("{}{}", to_s, &r.path[from_s.len().min(r.path.len())..]);
        if set_path(app, &r, &new) {
            changed.push(r.track_id);
        }
    }
    changed.sort_unstable();
    changed.dedup();
    emit_changed(app, &changed);
}

#[derive(Default)]
struct Work {
    pending: Vec<Pending>,
    /// Created/modified audio files and when they last changed.
    settling: HashMap<PathBuf, Instant>,
}

/// (remove_missing_tracks, watch_library_folders)
fn flags(app: &AppHandle) -> (bool, bool) {
    let st = app.state::<AppState>();
    let s = st.settings.read();
    (s.remove_missing_tracks, s.watch_library_folders)
}

fn handle_changes(app: &AppHandle, changes: Vec<Change>, w: &mut Work) {
    let (remove_missing, watch_library) = flags(app);
    for c in changes {
        match c {
            Change::Renamed(from, to) => {
                if relevant(&to) {
                    handle_rename(app, &from, &to);
                } else if remove_missing {
                    // renamed to a non-audio name: the track's file is effectively gone
                    queue_removed(app, &from, &mut w.pending);
                }
            }
            Change::Removed(p) => {
                w.settling.remove(&p);
                if remove_missing {
                    queue_removed(app, &p, &mut w.pending);
                }
            }
            Change::Created(p) => {
                let ps = p.to_string_lossy().to_string();
                w.pending.retain(|x| norm(&x.path) != norm(&ps)); // delete + recreate in place
                if !is_audio(&p) {
                    continue;
                }
                let Ok(md) = std::fs::metadata(&p) else { continue };
                let paired = pair_rename(&mut w.pending, &ps, md.len(), walk::mtime_ms(&md));
                if let Some(file) = paired.and_then(|m| file_row(app, m.id)) {
                    if set_path(app, &file, &ps) {
                        emit_changed(app, &[file.track_id]);
                    }
                } else if watch_library && importable(&p) {
                    w.settling.insert(p, Instant::now());
                }
            }
            Change::Modified(p) => {
                if watch_library && importable(&p) {
                    w.settling.insert(p, Instant::now());
                }
            }
        }
    }
}

fn queue_removed(app: &AppHandle, p: &Path, pending: &mut Vec<Pending>) {
    for r in files_under(app, p) {
        if pending.iter().all(|x| x.id != r.id) {
            let now = Instant::now();
            pending.push(Pending { id: r.id, path: r.path, size: r.size, mtime_ms: r.mtime_ms, deadline: now + GRACE, hard_deadline: now + GRACE + SETTLE + Duration::from_secs(6) });
        }
    }
}

/// Resolves pending removals whose grace period has passed.
fn flush_pending(app: &AppHandle, pending: &mut Vec<Pending>, imports_waiting: bool) {
    let now = Instant::now();
    if !pending.iter().any(|p| p.deadline <= now) {
        return;
    }
    let (expired, mut rest): (Vec<_>, Vec<_>) = pending.drain(..).partition(|p| p.deadline <= now);
    // A new file is still waiting to be imported: it may be this file at its new place (the
    // import relocates it). Give the removal a little longer, within a hard limit.
    let (expired, postponed): (Vec<_>, Vec<_>) = if imports_waiting {
        expired.into_iter().partition(|p| p.hard_deadline <= now)
    } else {
        (expired, Vec::new())
    };
    rest.extend(postponed.into_iter().map(|mut p| {
        p.deadline = (now + Duration::from_millis(1000)).min(p.hard_deadline);
        p
    }));
    *pending = rest;
    let st = app.state::<AppState>();
    let mut emptied: Vec<TrackId> = Vec::new();
    let mut changed: Vec<TrackId> = Vec::new();
    for p in expired.into_iter().filter(|p| !Path::new(&p.path).exists()) {
        let Some(row) = file_row(app, p.id) else { continue };
        // relocated by an import in the meantime: the row points at its new place now
        if norm(&row.path) != norm(&p.path) {
            continue;
        }
        match group::remove_file_row(&st.db, p.id) {
            Ok(Some(t)) => emptied.push(t),
            Ok(None) => changed.push(row.track_id),
            Err(e) => log::warn!("could not drop file {}: {e}", p.path),
        }
    }
    emit_changed(app, &changed);
    emptied.sort_unstable();
    emptied.dedup();
    removal::remove_or_ask(app, emptied, pending.len(), None);
}

/// Hand files that stopped changing to the scanner.
fn flush_settled(app: &AppHandle, settling: &mut HashMap<PathBuf, Instant>) {
    let ready: Vec<PathBuf> = settling.iter().filter(|(_, t)| t.elapsed() >= SETTLE).map(|(p, _)| p.clone()).collect();
    if ready.is_empty() {
        return;
    }
    for p in &ready {
        settling.remove(p);
    }
    // a file still being written by another program cannot be opened; it comes back with its next event
    let ready: Vec<PathBuf> = ready.into_iter().filter(|p| std::fs::File::open(p).is_ok()).collect();
    if !ready.is_empty() {
        scan::import_paths(app, ready);
    }
}

fn run(app: AppHandle, rx: mpsc::Receiver<Vec<DebouncedEvent>>) {
    let mut w = Work::default();
    loop {
        let busy = !w.pending.is_empty() || !w.settling.is_empty();
        let wait = if busy { Duration::from_millis(300) } else { Duration::from_secs(2) };
        match rx.recv_timeout(wait) {
            Ok(events) => {
                let changes = events.iter().flat_map(|e| classify(&e.event)).collect();
                handle_changes(&app, changes, &mut w);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        flush_pending(&app, &mut w.pending, !w.settling.is_empty());
        flush_settled(&app, &mut w.settling);
    }
}

#[derive(Default)]
struct Current {
    roots: Vec<String>,
    enabled: bool,
    /// Keeps the watcher alive; dropping it stops the watch and ends the worker thread.
    handle: Option<Box<dyn Any + Send>>,
}

#[derive(Default)]
struct WatcherState(Mutex<Current>);

/// (roots, remove_missing_tracks, watch_library_folders)
fn config(app: &AppHandle) -> (Vec<PathBuf>, bool, bool) {
    let st = app.state::<AppState>();
    let s = st.settings.read();
    (walk::effective_roots(&s.library_folders, &s.music_dir), s.remove_missing_tracks, s.watch_library_folders)
}

fn launch(app: &AppHandle) {
    let (roots, remove_missing, watch_library) = config(app);
    let root_keys: Vec<String> = roots.iter().map(|r| walk::key(&r.to_string_lossy())).collect();
    let enabled = remove_missing || watch_library;
    let ws = app.state::<WatcherState>();
    let mut g = ws.0.lock();
    if g.handle.is_some() && g.roots == root_keys && g.enabled == enabled {
        return;
    }
    g.handle = None;
    g.roots = root_keys;
    g.enabled = enabled;
    if !enabled || roots.is_empty() {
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
    let mut watching = 0;
    for r in &roots {
        match deb.watch(r, RecursiveMode::Recursive) {
            Ok(()) => watching += 1,
            Err(e) => log::warn!("folder watcher could not watch {}: {e}", r.display()),
        }
    }
    if watching == 0 {
        return;
    }
    log::info!("watching {watching} library folder(s)");
    let h = app.clone();
    std::thread::spawn(move || run(h, rx));
    g.handle = Some(Box::new(deb));
}

/// Startup check for tracks whose files are gone. With `scan_on_startup` the scan does this
/// itself (after it saw the new location of moved files), so nothing runs here: removing
/// before the scan finished would delete moved tracks and their likes and plays. Without it,
/// a missing file triggers a scan instead of removing right away, for the same reason.
fn reconcile(app: &AppHandle) {
    if !flags(app).0 {
        return;
    }
    let st = app.state::<AppState>();
    if st.settings.read().scan_on_startup {
        return;
    }
    match tracks::find_missing(&st.db) {
        Ok(missing) if !missing.is_empty() => {
            log::info!("{} tracks have no file; scanning to see whether they moved", missing.len());
            scan::start(app, false);
        }
        Ok(_) => {}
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
        for f in ["a.opus", "a.M4A", "a.mp3", "a.flac", "a.ogg", "a.wav", "a.aac", "a.wma", "a.APE", "a.mka", "a.aiff"] {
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
        // content modifications of audio files are reported (imports wait for them to settle)
        let md = ev(EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Any)), &["C:\\m\\a.mp3"]);
        assert_eq!(classify(&md), vec![Change::Modified("C:\\m\\a.mp3".into())]);
        let img = ev(EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Any)), &["C:/m/a.jpg"]);
        assert!(classify(&img).is_empty());
        let cr = ev(EventKind::Create(CreateKind::File), &["C:\\m\\a.mp3"]);
        assert_eq!(classify(&cr), vec![Change::Created("C:\\m\\a.mp3".into())]);
    }

    #[test]
    fn prefix_matching() {
        assert!(path_under("C:\\Music\\Sub", "c:/music/sub/a.mp3"));
        assert!(path_under("C:\\Music\\a.mp3", "C:\\Music\\A.MP3"));
        assert!(!path_under("C:\\Music\\Sub", "C:\\Music\\Subway\\a.mp3"));
    }
    fn mk(id: i64, path: &str, size: u64, mtime_ms: i64) -> Pending {
        let now = Instant::now();
        Pending { id, path: path.into(), size, mtime_ms, deadline: now, hard_deadline: now }
    }

    #[test]
    fn rename_pairing() {
        let mut pending = vec![mk(1, "C:/m/a.mp3", 100, 0), mk(2, "C:/m/b.flac", 100, 0), mk(3, "C:/m/c.mp3", 200, 0)];
        assert!(pair_rename(&mut pending, "C:/x/new.mp3", 999, 0).is_none());
        assert!(pair_rename(&mut pending, "C:/x/new.opus", 100, 0).is_none());
        assert_eq!(pair_rename(&mut pending, "C:/x/new.MP3", 100, 0).map(|p| p.id), Some(1));
        assert_eq!(pending.len(), 2);
        assert_eq!(pair_rename(&mut pending, "C:/x/n2.mp3", 200, 0).map(|p| p.id), Some(3));
    }

    #[test]
    fn move_pairing_uses_mtime_and_refuses_ambiguity() {
        // a move keeps size and mtime; a different mtime is a different file
        let mut pending = vec![mk(1, "C:/m/a.mp3", 100, 5000), mk(2, "C:/m/b.mp3", 100, 7000)];
        assert!(pair_rename(&mut pending, "C:/m/sub/z.mp3", 100, 9999).is_none());
        assert_eq!(pair_rename(&mut pending, "C:/m/sub/z.mp3", 100, 7000).map(|p| p.id), Some(2));
        // two identical candidates and a different name: no pairing (import decides)
        let mut pending = vec![mk(1, "C:/m/a.mp3", 100, 5000), mk(2, "C:/m/b.mp3", 100, 5000)];
        assert!(pair_rename(&mut pending, "C:/m/sub/z.mp3", 100, 5000).is_none());
        assert_eq!(pending.len(), 2);
        // ... but the same file name resolves it
        assert_eq!(pair_rename(&mut pending, "C:/m/sub/B.mp3", 100, 5000).map(|p| p.id), Some(2));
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
