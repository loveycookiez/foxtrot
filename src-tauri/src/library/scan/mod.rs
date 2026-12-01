//! Folder scanner (OWNER: scan agent). Walks `settings.library_folders` recursively, reads
//! tags read-only, adds/updates tracks (source "local") and their files, groups duplicate
//! copies, and queues new tracks for online matching. NEVER writes to audio files.
//! See ARCHITECTURE.md ("Library folders and scanning").

pub mod asf;
pub mod covers;
pub mod filename;
pub mod formats;
pub mod group;
pub mod status;
pub mod tags;
pub mod walk;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::db::{kv_get, kv_set, Db};
use crate::error::{now_ms, AppResult};
use crate::library::{online, removal};
use crate::models::{ScanStatus, TrackId};
use crate::state::AppState;

use covers::CoverStore;
use group::{Grouper, Incoming, Outcome, Relocator};
use walk::Found;

const BATCH: usize = 200;
const FLUSH_EVERY: Duration = Duration::from_millis(300);
const CHANGED_EMIT_EVERY: Duration = Duration::from_millis(2500);
const IDS_PER_EVENT: usize = 5000;
const KV_LAST_SCAN: &str = "scan_last_at";

/// Serialises database writes of the scan and of watcher imports.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

// ───────────────────────────── reading one file ─────────────────────────────

/// Stored form of a path (Windows: backslashes only, so the same file never has two spellings).
pub fn norm_path(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if cfg!(windows) { s.replace('/', "\\") } else { s }
}

/// Read one file (tags, properties, cover). Never writes. A reader that panics on a corrupt
/// file only fails that file.
fn read_one(f: &Found, roots: &[PathBuf], covers: &CoverStore) -> Result<Incoming, String> {
    let work = || -> Result<Incoming, String> {
        let root = roots.get(f.root).map(PathBuf::as_path);
        let derived = filename::derive(&f.path, root);
        let raw = tags::read_raw(&f.path, f.size)?;
        let (mut meta, cover) = tags::resolve(raw, &derived);
        meta.format = formats::format_of(&f.path);
        meta.file_size = f.size;
        meta.mtime_ms = f.mtime_ms;
        meta.cover_path = cover
            .and_then(|b| covers.store(&b))
            .or_else(|| f.path.parent().and_then(|d| covers.folder_cover(d)));
        Ok(Incoming { path: norm_path(&f.path), meta })
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("reader crashed".into()))
}

// ───────────────────────────── core scan (no Tauri) ─────────────────────────────

#[derive(Debug, Default, Clone)]
pub struct Counters {
    pub files_seen: u32,
    pub files_processed: u32,
    pub added: u32,
    pub updated: u32,
    pub grouped: u32,
    pub failed: u32,
    pub needs_ffmpeg: u32,
    pub skipped_cloud: u32,
    pub unavailable: Vec<String>,
}

pub trait Sink {
    fn progress(&mut self, c: &Counters, current: Option<&str>, force: bool);
    fn changed(&mut self, ids: &[TrackId]);
}

pub struct CoreOpts {
    pub roots: Vec<PathBuf>,
    pub exclude: Vec<PathBuf>,
    pub full: bool,
    pub group: bool,
    /// `settings.remove_missing_tracks`: whether a track may lose its last file row.
    pub allow_empty: bool,
    pub covers_dir: PathBuf,
    pub ffmpeg_installed: bool,
}

pub struct CoreResult {
    pub counters: Counters,
    pub changed: Vec<TrackId>,
    pub pruned: group::Pruned,
    /// Number of tracks that existed before this scan added anything (for the mass-missing guard).
    pub tracks_before: usize,
}

fn short_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn run_core(db: &Db, o: &CoreOpts, sink: &mut dyn Sink) -> AppResult<CoreResult> {
    let tracks_before: usize = db.with(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get::<_, i64>(0))?))? as usize;
    let mut c = Counters::default();
    // path key -> (size, mtime) of every file we already know
    let known: HashMap<String, (u64, i64)> = db.with(|conn| {
        let mut st = conn.prepare("SELECT path, file_size, mtime_ms FROM track_files")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64, r.get::<_, i64>(2)?)))?;
        let mut m = HashMap::new();
        for r in rows {
            let (p, s, t) = r?;
            m.insert(walk::key(&p), (s, t));
        }
        Ok(m)
    })?;

    // 1. walk
    let mut seen: HashSet<String> = HashSet::new();
    let mut todo: Vec<Found> = Vec::new();
    let mut stamps: Vec<(String, i64)> = Vec::new();
    let mut reachable = vec![true; o.roots.len()];
    for (i, root) in o.roots.iter().enumerate() {
        let ok = walk::walk_root(root, i, &o.exclude, &mut |f: Found| {
            c.files_seen += 1;
            let k = walk::key(&norm_path(&f.path));
            if formats::needs_ffmpeg(&f.path) && !o.ffmpeg_installed {
                c.needs_ffmpeg += 1;
            }
            if f.cloud {
                c.skipped_cloud += 1;
                seen.insert(k);
                return;
            }
            match known.get(&k) {
                Some(&(size, mtime)) if !o.full && size == f.size => {
                    if mtime == 0 {
                        stamps.push((norm_path(&f.path), f.mtime_ms));
                    } else if mtime != f.mtime_ms {
                        todo.push(f.clone());
                    }
                }
                _ => todo.push(f.clone()),
            }
            if c.files_seen % 250 == 0 {
                sink.progress(&c, Some(&short_name(&f.path)), false);
            }
            seen.insert(k);
        });
        if !ok {
            reachable[i] = false;
            c.unavailable.push(root.to_string_lossy().into_owned());
        }
        sink.progress(&c, None, true);
    }
    if !stamps.is_empty() {
        let _w = WRITE_LOCK.lock();
        db.tx(|tx| {
            for (p, m) in &stamps {
                group::stamp_mtime(tx, p, *m)?;
            }
            Ok(())
        })?;
    }

    // 1b. files that were moved while we were not looking keep their track (and its likes,
    // plays, playlists): relocate instead of re-adding. Must run before `prune`.
    let mut changed: Vec<TrackId> = Vec::new();
    let mut reloc: Option<Relocator> = None;
    {
        let is_new = |f: &Found| !known.contains_key(&walk::key(&norm_path(&f.path)));
        if todo.iter().any(|f| is_new(f)) {
            match group::load_orphans(db, &o.roots, &reachable, &seen) {
                Ok(orphans) if !orphans.is_empty() => {
                    let mut r = Relocator::new(orphans);
                    let ids = relocate_by_stamp(db, &mut r, &mut todo, &is_new, &mut c);
                    sink.changed(&ids);
                    changed.extend(ids);
                    r.count_new(todo.iter().filter(|f| is_new(f)).map(|f| (f.size, f.mtime_ms)));
                    reloc = Some(r);
                }
                Ok(_) => {}
                Err(e) => log::warn!("scan: could not look for moved files: {e}"),
            }
        }
    }

    // 2. read new/changed files in parallel, write in batches
    if !todo.is_empty() {
        let mut grouper = db.with(Grouper::load)?;
        let store = CoverStore::new(&o.covers_dir);
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(2, 6);
        let (tx, rx) = mpsc::sync_channel::<(usize, Result<Incoming, String>)>(128);
        let next = AtomicUsize::new(0);
        let (todo_ref, store_ref, next_ref, roots_ref) = (&todo, &store, &next, &o.roots);
        std::thread::scope(|s| {
            for _ in 0..workers {
                let tx = tx.clone();
                s.spawn(move || loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    let Some(f) = todo_ref.get(i) else { break };
                    if tx.send((i, read_one(f, roots_ref, store_ref))).is_err() {
                        break;
                    }
                });
            }
            drop(tx);
            let mut batch: Vec<Result<Incoming, String>> = Vec::new();
            let mut last_flush = Instant::now();
            let mut current: Option<String> = None;
            loop {
                let done = match rx.recv_timeout(Duration::from_millis(150)) {
                    Ok((i, r)) => {
                        c.files_processed += 1;
                        current = Some(short_name(&todo[i].path));
                        batch.push(r);
                        false
                    }
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => true,
                };
                if !batch.is_empty() && (done || batch.len() >= BATCH || last_flush.elapsed() >= FLUSH_EVERY) {
                    let items = std::mem::take(&mut batch);
                    let ids = write_batch(db, &mut grouper, o.group, items, &mut c, &mut reloc);
                    sink.changed(&ids);
                    changed.extend(ids);
                    last_flush = Instant::now();
                }
                sink.progress(&c, current.as_deref(), done);
                if done {
                    break;
                }
            }
        });
    }

    // 3. files that vanished / folders that left the settings
    let pruned = group::prune(db, &o.roots, &reachable, &seen, o.allow_empty)?;
    changed.extend(pruned.changed.iter().copied());
    sink.changed(&pruned.changed);
    Ok(CoreResult { counters: c, changed, pruned, tracks_before })
}

/// Relocate new files that are unmistakably a known file that moved (same size and mtime).
/// Relocated files are removed from `todo`. Returns the affected track ids.
fn relocate_by_stamp(db: &Db, r: &mut Relocator, todo: &mut Vec<Found>, is_new: &dyn Fn(&Found) -> bool, c: &mut Counters) -> Vec<TrackId> {
    r.count_new(todo.iter().filter(|f| is_new(f)).map(|f| (f.size, f.mtime_ms)));
    let moves: Vec<(usize, group::Orphan)> = todo
        .iter()
        .enumerate()
        .filter(|(_, f)| is_new(f))
        .filter_map(|(i, f)| r.by_stamp(f.size, f.mtime_ms).map(|o| (i, o.clone())))
        .collect();
    if moves.is_empty() {
        return Vec::new();
    }
    let _w = WRITE_LOCK.lock();
    let mut done: Vec<usize> = Vec::new();
    let mut ids: Vec<TrackId> = Vec::new();
    let res = db.tx(|tx| {
        for (i, o) in &moves {
            if group::relocate_to(tx, o, &norm_path(&todo[*i].path))? {
                done.push(*i);
                ids.push(o.track_id);
                r.mark_used(o.file_id);
            }
        }
        Ok(())
    });
    if let Err(e) = res {
        log::warn!("scan: relocating moved files failed: {e}");
        return Vec::new();
    }
    c.updated += done.len() as u32;
    let mut k = 0;
    todo.retain(|_| {
        let keep = !done.contains(&k);
        k += 1;
        keep
    });
    ids
}

/// `group::apply`, after checking whether the file is a known file that moved (same size,
/// duration within 1 s and same title + artist as exactly one vanished file).
fn apply_one(tx: &rusqlite::Connection, g: &mut Grouper, group_dups: bool, inc: &Incoming, reloc: &mut Option<Relocator>) -> AppResult<Outcome> {
    if let Some(r) = reloc.as_mut() {
        if let Some(o) = r.by_meta(&inc.meta).cloned() {
            tx.execute_batch("SAVEPOINT relocate_item")?;
            match group::relocate_to(tx, &o, &inc.path) {
                Ok(moved) => {
                    tx.execute_batch("RELEASE relocate_item")?;
                    if moved {
                        r.mark_used(o.file_id);
                    }
                }
                Err(e) => {
                    let _ = tx.execute_batch("ROLLBACK TO relocate_item; RELEASE relocate_item");
                    log::warn!("scan: relocation failed: {e}");
                }
            }
        }
    }
    group::apply(tx, g, group_dups, inc)
}

/// Write one batch inside a transaction; returns the ids of tracks that were added/changed.
fn write_batch(
    db: &Db,
    g: &mut Grouper,
    group_dups: bool,
    items: Vec<Result<Incoming, String>>,
    c: &mut Counters,
    reloc: &mut Option<Relocator>,
) -> Vec<TrackId> {
    let _w = WRITE_LOCK.lock();
    let mut ids = Vec::with_capacity(items.len());
    let r = db.tx(|tx| {
        for it in &items {
            match it {
                Ok(inc) => match apply_one(tx, g, group_dups, inc, reloc) {
                    Ok(o) => {
                        match o {
                            Outcome::Added(_) => c.added += 1,
                            Outcome::Grouped(_) => c.grouped += 1,
                            Outcome::Updated(_) => c.updated += 1,
                        }
                        ids.push(o.track_id());
                    }
                    Err(e) => {
                        log::warn!("scan: could not store {}: {e}", inc.path);
                        c.failed += 1;
                    }
                },
                Err(e) => {
                    log::debug!("scan: unreadable file: {e}");
                    c.failed += 1;
                }
            }
        }
        Ok(())
    });
    if let Err(e) = r {
        log::warn!("scan: batch write failed: {e}");
    }
    ids
}

// ───────────────────────────── app glue ─────────────────────────────

static RUNNING: AtomicBool = AtomicBool::new(false);
/// 0 = nothing queued, 1 = rescan, 2 = full rescan (a request that arrived while scanning).
static RESCAN: AtomicU8 = AtomicU8::new(0);
static LAST_ROOTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct AppSink<'a> {
    app: &'a AppHandle,
    pending: Vec<TrackId>,
    last_emit: Instant,
}

impl AppSink<'_> {
    fn emit_changed(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        self.pending.sort_unstable();
        self.pending.dedup();
        for chunk in self.pending.chunks(IDS_PER_EVENT) {
            let _ = self.app.emit("library:changed", serde_json::json!({ "trackIds": chunk }));
        }
        self.pending.clear();
        self.last_emit = Instant::now();
    }
}

impl Sink for AppSink<'_> {
    fn progress(&mut self, c: &Counters, current: Option<&str>, force: bool) {
        status::update(self.app, force, |s| {
            s.phase = "scanning".into();
            s.files_seen = c.files_seen;
            s.files_processed = c.files_processed;
            s.added = c.added;
            s.updated = c.updated;
            s.grouped = c.grouped;
            s.failed = c.failed;
            s.needs_ffmpeg = c.needs_ffmpeg;
            s.skipped_cloud = c.skipped_cloud;
            s.unavailable_folders = c.unavailable.clone();
            if let Some(cur) = current {
                s.current = Some(cur.to_string());
            }
        });
    }
    fn changed(&mut self, ids: &[TrackId]) {
        self.pending.extend_from_slice(ids);
        if self.last_emit.elapsed() >= CHANGED_EMIT_EVERY {
            self.emit_changed();
        }
    }
}

/// Folders as the settings currently define them (library folders + downloads folder).
fn current_roots(app: &AppHandle) -> Vec<PathBuf> {
    let st = app.state::<AppState>();
    let s = st.settings.read();
    walk::effective_roots(&s.library_folders, &s.music_dir)
}

fn run_scan(app: &AppHandle, full: bool) {
    let st = app.state::<AppState>();
    let (roots, group_dups, allow_empty) = {
        let s = st.settings.read();
        (walk::effective_roots(&s.library_folders, &s.music_dir), s.group_duplicates, s.remove_missing_tracks)
    };
    status::update(app, true, |s| {
        *s = ScanStatus {
            phase: "scanning".into(),
            last_scan_at: s.last_scan_at,
            match_done: s.match_done,
            match_total: s.match_total,
            matched: s.matched,
            ..Default::default()
        };
    });
    let opts = CoreOpts {
        roots,
        exclude: vec![st.paths.temp_dir.clone(), st.paths.app_data.clone()],
        full,
        group: group_dups,
        allow_empty,
        covers_dir: st.paths.covers_dir.clone(),
        ffmpeg_installed: crate::audio::ffdec::ffmpeg_exe().is_some(),
    };
    let mut sink = AppSink { app, pending: Vec::new(), last_emit: Instant::now() };
    let mut removed = 0u32;
    match run_core(&st.db, &opts, &mut sink) {
        Ok(res) => {
            let p = &res.pruned;
            if !p.outside.is_empty() {
                match removal::remove_tracks(app, &p.outside, false) {
                    Ok(r) => removed += r.ids.len() as u32,
                    Err(e) => log::warn!("scan: removing tracks outside the library folders failed: {e}"),
                }
            }
            if !p.emptied.is_empty() && allow_empty {
                removed += removal::remove_or_ask(app, p.emptied.clone(), 0, Some(res.tracks_before)) as u32;
            }
            log::info!(
                "scan finished: {} files, {} added, {} grouped, {} updated, {} failed, {} removed",
                res.counters.files_seen, res.counters.added, res.counters.grouped, res.counters.updated,
                res.counters.failed, removed
            );
        }
        Err(e) => log::warn!("scan failed: {e}"),
    }
    sink.emit_changed();
    let now = now_ms();
    let _ = kv_set(&st.db, KV_LAST_SCAN, &now);
    status::update(app, true, |s| {
        s.phase = "idle".into();
        s.removed = removed;
        s.current = None;
        s.last_scan_at = Some(now);
    });
    online::spawn_worker(app);
}

/// SHARED (commands, watcher): start a background scan unless one is running. `full` re-reads
/// every file instead of skipping unchanged ones (same path, size and mtime). Returns at once.
pub fn start(app: &AppHandle, full: bool) -> ScanStatus {
    if RUNNING.swap(true, Ordering::SeqCst) {
        RESCAN.fetch_max(if full { 2 } else { 1 }, Ordering::SeqCst);
        return status::get();
    }
    status::update(app, true, |s| s.phase = "scanning".into());
    let app2 = app.clone();
    let spawned = std::thread::Builder::new().name("library-scan".into()).spawn(move || {
        let mut full = full;
        loop {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_scan(&app2, full)));
            if r.is_err() {
                log::error!("scan thread panicked");
                status::update(&app2, true, |s| {
                    s.phase = "idle".into();
                    s.current = None;
                });
            }
            let q = RESCAN.swap(0, Ordering::SeqCst);
            if q != 0 {
                full = q == 2;
                continue;
            }
            RUNNING.store(false, Ordering::SeqCst);
            // A request may have slipped in between the check and the release.
            if RESCAN.load(Ordering::SeqCst) != 0 && !RUNNING.swap(true, Ordering::SeqCst) {
                continue;
            }
            break;
        }
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        status::update(app, true, |s| s.phase = "idle".into());
    }
    status::get()
}

/// SHARED (watcher): import or refresh specific files (created or modified while running).
/// Paths outside every library folder and music_dir, and non-audio files, are ignored.
pub fn import_paths(app: &AppHandle, paths: Vec<PathBuf>) {
    let st = app.state::<AppState>();
    let (roots, group_dups) = {
        let s = st.settings.read();
        (walk::effective_roots(&s.library_folders, &s.music_dir), s.group_duplicates)
    };
    let exclude = [st.paths.temp_dir.clone(), st.paths.app_data.clone()];
    let ids = import_into(&st.db, &roots, &exclude, group_dups, &st.paths.covers_dir, paths);
    if !ids.0.is_empty() {
        let _ = app.emit("library:changed", serde_json::json!({ "trackIds": ids.0 }));
    }
    if ids.1 {
        online::spawn_worker(app);
    }
}

/// Core of `import_paths`: returns (affected track ids, whether anything new needs matching).
pub fn import_into(db: &Db, roots: &[PathBuf], exclude: &[PathBuf], group_dups: bool, covers_dir: &Path, paths: Vec<PathBuf>) -> (Vec<TrackId>, bool) {
    let mut found: Vec<Found> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for p in paths {
        if !formats::is_audio(&p) || !seen.insert(walk::key(&norm_path(&p))) {
            continue;
        }
        let ps = norm_path(&p);
        let Some(root) = walk::root_of(roots, &ps) else { continue };
        if exclude.iter().any(|x| p.starts_with(x)) {
            continue;
        }
        let Ok(md) = std::fs::metadata(&p) else { continue };
        if !md.is_file() || walk::is_cloud_only(walk::attrs(&md)) {
            continue;
        }
        found.push(Found { path: p, size: md.len(), mtime_ms: walk::mtime_ms(&md), cloud: false, root });
    }
    if found.is_empty() {
        return (Vec::new(), false);
    }
    // skip files that are already stored unchanged
    let todo: Vec<Found> = found
        .into_iter()
        .filter(|f| {
            let known: Option<(i64, i64)> = db
                .with(|c| {
                    use rusqlite::OptionalExtension;
                    Ok(c.query_row("SELECT file_size, mtime_ms FROM track_files WHERE path = ?1", [norm_path(&f.path)], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?)
                })
                .unwrap_or(None);
            match known {
                Some((size, mtime)) if size as u64 == f.size && (mtime == f.mtime_ms || mtime == 0) => {
                    if mtime == 0 {
                        let _ = db.with(|c| group::stamp_mtime(c, &norm_path(&f.path), f.mtime_ms));
                    }
                    false
                }
                _ => true,
            }
        })
        .collect();
    if todo.is_empty() {
        return (Vec::new(), false);
    }
    let mut c = Counters::default();
    // moved files keep their track: relocate before anything is added
    let mut changed_ids: Vec<TrackId> = Vec::new();
    let mut todo = todo;
    let mut reloc: Option<Relocator> = None;
    {
        let is_new = |f: &Found| {
            db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM track_files WHERE path = ?1", [norm_path(&f.path)], |r| r.get::<_, i64>(0))?))
                .unwrap_or(1)
                == 0
        };
        if todo.iter().any(|f| is_new(f)) {
            let reachable: Vec<bool> = roots.iter().map(|r| removal::music_dir_ok(&r.to_string_lossy())).collect();
            let seen: HashSet<String> = todo.iter().map(|f| walk::key(&norm_path(&f.path))).collect();
            match group::load_orphans(db, roots, &reachable, &seen) {
                Ok(orphans) if !orphans.is_empty() => {
                    let mut r = Relocator::new(orphans);
                    changed_ids = relocate_by_stamp(db, &mut r, &mut todo, &is_new, &mut c);
                    r.count_new(todo.iter().filter(|f| is_new(f)).map(|f| (f.size, f.mtime_ms)));
                    reloc = Some(r);
                }
                Ok(_) => {}
                Err(e) => log::warn!("import: could not look for moved files: {e}"),
            }
        }
    }
    if todo.is_empty() {
        return (changed_ids, false);
    }
    let store = CoverStore::new(covers_dir);
    let items: Vec<Result<Incoming, String>> = todo.iter().map(|f| read_one(f, roots, &store)).collect();
    let mut grouper = match db.with(Grouper::load) {
        Ok(g) => g,
        Err(e) => {
            log::warn!("import: {e}");
            return (changed_ids, false);
        }
    };
    let mut ids = write_batch(db, &mut grouper, group_dups, items, &mut c, &mut reloc);
    ids.extend(changed_ids);
    (ids, c.added + c.grouped + c.updated > 0)
}

/// SHARED (bootstrap): called once at startup. Runs a scan after a short delay when
/// `settings.scan_on_startup`, then starts online matching for pending tracks.
pub fn init(app: &AppHandle) {
    let st = app.state::<AppState>();
    if let Ok(Some(at)) = kv_get::<i64>(&st.db, KV_LAST_SCAN) {
        status::update(app, true, |s| s.last_scan_at = Some(at));
    }
    *LAST_ROOTS.lock() = roots_as_strings(&current_roots(app));
    let on_start = st.settings.read().scan_on_startup;
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if on_start {
            start(&h, false);
        } else {
            online::spawn_worker(&h);
        }
    });
    // Folder list changed in the settings: scan the new set (and prune removed folders).
    let h = app.clone();
    app.listen("settings:changed", move |_| {
        let now = roots_as_strings(&current_roots(&h));
        let changed = {
            let mut last = LAST_ROOTS.lock();
            if *last == now {
                false
            } else {
                *last = now;
                true
            }
        };
        if changed {
            start(&h, false);
        }
    });
}

fn roots_as_strings(r: &[PathBuf]) -> Vec<String> {
    let mut v: Vec<String> = r.iter().map(|p| walk::key(&p.to_string_lossy())).collect();
    v.sort();
    v
}

// ───────────────────────────── tests ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    struct Quiet;
    impl Sink for Quiet {
        fn progress(&mut self, _: &Counters, _: Option<&str>, _: bool) {}
        fn changed(&mut self, _: &[TrackId]) {}
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("foxtrot-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn opts(root: &Path, covers: &Path, full: bool) -> CoreOpts {
        CoreOpts {
            roots: vec![root.to_path_buf()],
            exclude: vec![],
            full,
            group: true,
            allow_empty: true,
            covers_dir: covers.to_path_buf(),
            ffmpeg_installed: false,
        }
    }

    fn hash_tree(dir: &Path) -> Vec<(String, String)> {
        let mut v = Vec::new();
        for e in walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let b = std::fs::read(e.path()).unwrap();
            let h: String = Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect();
            v.push((e.path().to_string_lossy().into_owned(), h));
        }
        v.sort();
        v
    }

    fn copy_dir(from: &Path, to: &Path) {
        for e in walkdir::WalkDir::new(from).into_iter().flatten() {
            let rel = e.path().strip_prefix(from).unwrap();
            let dest = to.join(rel);
            if e.file_type().is_dir() {
                std::fs::create_dir_all(&dest).unwrap();
            } else {
                std::fs::copy(e.path(), &dest).unwrap();
            }
        }
    }

    #[test]
    fn incremental_scan_skips_unchanged_and_detects_changes() {
        let root = tmp("inc");
        let covers = tmp("inc-covers");
        // "files" lofty cannot parse are still added when they are ffmpeg formats
        std::fs::write(root.join("Band - One.wma"), vec![0u8; 64]).unwrap();
        std::fs::write(root.join("Band - Two.ape"), vec![0u8; 64]).unwrap();
        std::fs::write(root.join("notes.txt"), b"x").unwrap();
        let db = Db::open_in_memory().unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.files_seen, r.counters.added, r.counters.failed), (2, 2, 0));
        assert_eq!(r.counters.needs_ffmpeg, 2);
        let tracks = crate::library::tracks::list(&db, &Default::default()).unwrap();
        assert!(tracks.iter().any(|t| t.title == "One" && t.artist == "Band" && t.source.as_deref() == Some("local") && t.match_status == "pending"));
        // unchanged: nothing is read
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.files_processed, r.counters.added, r.counters.updated), (0, 0, 0));
        // full re-reads
        let r = run_core(&db, &opts(&root, &covers, true), &mut Quiet).unwrap();
        assert_eq!((r.counters.files_processed, r.counters.updated), (2, 2));
        // a changed file (size) is re-read, a deleted one is dropped
        std::fs::write(root.join("Band - One.wma"), vec![0u8; 80]).unwrap();
        std::fs::remove_file(root.join("Band - Two.ape")).unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.files_processed, r.counters.updated), (1, 1));
        assert_eq!(r.pruned.emptied.len(), 1);
        // an unreachable root never counts files as missing
        let gone = tmp("inc-gone");
        let mut o = opts(&gone, &covers, false);
        std::fs::remove_dir_all(&gone).unwrap();
        o.roots.push(root.clone());
        let r = run_core(&db, &o, &mut Quiet).unwrap();
        assert_eq!(r.counters.unavailable.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn insert_creates_file_row_and_does_not_duplicate_scanned_file() {
        let root = tmp("ins");
        let covers = tmp("ins-covers");
        let p = root.join("Artist - Song.wma");
        std::fs::write(&p, vec![0u8; 64]).unwrap();
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        // the downloader inserts the same path afterwards: same track, now a download
        let nt = crate::models::NewTrack {
            title: "Song".into(),
            artist: "Artist".into(),
            path: norm_path(&p),
            source: Some("youtube".into()),
            format: "wma".into(),
            file_size: 64,
            ..Default::default()
        };
        let before = crate::library::tracks::list(&db, &Default::default()).unwrap();
        let id = crate::library::tracks::insert(&db, &nt).unwrap();
        let after = crate::library::tracks::list(&db, &Default::default()).unwrap();
        assert_eq!((before.len(), after.len()), (1, 1));
        assert_eq!(before[0].id, id);
        assert_eq!(after[0].source.as_deref(), Some("youtube"));
        assert_eq!(after[0].file_count, 1);
        // a plain insert gets its file row
        let id2 = crate::library::tracks::insert(&db, &crate::models::NewTrack { title: "X".into(), artist: "Y".into(), path: "C:\\z\\x.opus".into(), format: "opus".into(), ..Default::default() }).unwrap();
        assert_eq!(crate::library::tracks::get(&db, id2).unwrap().file_count, 1);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    const FIXTURES: &str = "C:/Users/Kasutaja/AppData/Local/Temp/claude/1aed6b09613fb755/b43851f3-48f4-44c4-b9ab-09c1113b8705/scratchpad/fixtures";

    #[test]
    #[ignore = "needs the fixture folder"]
    fn real_fixtures_are_all_detected_and_untouched() {
        let src = Path::new(FIXTURES);
        let root = tmp("fix");
        let covers = tmp("fix-covers");
        copy_dir(src, &root);
        let before = hash_tree(&root);
        let db = Db::open_in_memory().unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        let after = hash_tree(&root);
        assert_eq!(before, after, "scan modified a file");
        let n_audio = before.iter().filter(|(p, _)| formats::is_audio(Path::new(p))).count();
        eprintln!("{:?}", r.counters);
        assert_eq!(r.counters.files_seen as usize, n_audio);
        assert_eq!(r.counters.failed, 0);
        let tracks = crate::library::tracks::list(&db, &Default::default()).unwrap();
        for t in &tracks {
            eprintln!(
                "{:>3} files={} {:5} {:>7}ms {:>5?}kbps | {} - {} | album={:?} no={:?} year={:?} isrc={:?} cover={} | {}",
                t.id, t.file_count, t.format, t.duration_ms, t.bitrate_kbps, t.artist, t.title, t.album, t.track_no, t.year,
                t.isrc, t.cover_path.is_some(), t.path
            );
        }
        let total_files: u32 = tracks.iter().map(|t| t.file_count).sum();
        assert_eq!(total_files as usize, n_audio, "every file belongs to a track");
        assert!(tracks.iter().all(|t| t.duration_ms > 500), "all files have a duration");
        // the Loose copy groups with 01 tone.mp3
        let grouped: Vec<_> = tracks.iter().filter(|t| t.file_count > 1).collect();
        assert!(grouped.iter().any(|t| t.path.ends_with("duplicate copy of 01.flac")), "flac copy should be primary of the group");
        assert!(r.counters.grouped >= 1);
        let tone01 = tracks.iter().find(|t| t.path.ends_with("duplicate copy of 01.flac")).unwrap();
        assert_eq!(tone01.file_count, 2);
        // untagged file named "Artist - Title"
        assert!(tracks.iter().any(|t| t.title == "Untagged Song" && t.artist == "Some Band"));
        // embedded cover + ISRC
        let emb = tracks.iter().find(|t| t.path.ends_with("embedded.mp3")).unwrap();
        assert!(emb.cover_path.is_some() && emb.isrc.is_some(), "{emb:?}");
        // folder cover shared by the album
        let album: Vec<_> = tracks.iter().filter(|t| t.path.contains("Album X")).collect();
        assert!(album.iter().all(|t| t.cover_path.is_some()));
        // WMA read through the ASF parser
        let n: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM track_files WHERE format IN ('wma','wv') AND duration_ms > 500", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(n, 2, "wma and wv files are read");
        // rescan: nothing to read
        let r2 = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!(r2.counters.files_processed, 0);
        assert_eq!(hash_tree(&root), before);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn import_into_reads_new_files_only_once() {
        let root = tmp("imp");
        let covers = tmp("imp-covers");
        let p = root.join("Band - Live Wire.wma");
        std::fs::write(&p, vec![0u8; 64]).unwrap();
        let db = Db::open_in_memory().unwrap();
        let roots = vec![root.clone()];
        let (ids, new) = import_into(&db, &roots, &[], true, &covers, vec![p.clone(), root.join("x.jpg"), PathBuf::from("Z:\\elsewhere\\a.mp3")]);
        assert_eq!((ids.len(), new), (1, true));
        let (ids, _) = import_into(&db, &roots, &[], true, &covers, vec![p.clone()]);
        assert!(ids.is_empty(), "unchanged file must be skipped");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    // ───────────── relocation of moved files ─────────────

    fn set_mtime(p: &Path, secs: u64) {
        let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    /// Minimal 8 kHz mono 8-bit WAV of `secs` seconds (readable by the tag reader).
    fn wav(secs: u32) -> Vec<u8> {
        let n = 8000 * secs;
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&(36 + n).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&8000u32.to_le_bytes());
        v.extend_from_slice(&8000u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&8u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&n.to_le_bytes());
        v.extend(std::iter::repeat(128u8).take(n as usize));
        v
    }

    fn all_tracks(db: &Db) -> Vec<crate::models::Track> {
        crate::library::tracks::list(db, &Default::default()).unwrap()
    }

    fn make_liked_with_play(db: &Db, id: TrackId) {
        db.with(|c| {
            c.execute("UPDATE tracks SET favorite = 1 WHERE id = ?1", [id])?;
            c.execute("INSERT INTO plays (track_id, started_at, listened_ms, completed, skipped) VALUES (?1, 1, 1000, 1, 0)", [id])?;
            Ok(())
        })
        .unwrap();
    }

    fn assert_kept(db: &Db, id: TrackId, new_path: &Path) {
        let t = all_tracks(db);
        assert_eq!(t.len(), 1, "no new track");
        assert_eq!(t[0].id, id);
        assert!(t[0].favorite);
        assert_eq!(t[0].path, norm_path(new_path));
        let plays: i64 = db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM plays WHERE track_id = ?1", [id], |r| r.get(0))?)).unwrap();
        assert_eq!(plays, 1);
        let files: i64 = db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM track_files", [], |r| r.get(0))?)).unwrap();
        assert_eq!(files, 1);
    }

    #[test]
    fn moved_file_keeps_its_track_likes_and_plays() {
        let root = tmp("mv");
        let covers = tmp("mv-covers");
        let p = root.join("Band - One.wma");
        std::fs::write(&p, vec![0u8; 64]).unwrap();
        set_mtime(&p, 1_600_000_000);
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        let id = all_tracks(&db)[0].id;
        make_liked_with_play(&db, id);
        // moved into a subfolder with Explorer: same name, same bytes, same mtime
        std::fs::create_dir_all(root.join("wow")).unwrap();
        let np = root.join("wow").join("Band - One.wma");
        std::fs::rename(&p, &np).unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.added, r.counters.grouped, r.counters.updated), (0, 0, 1));
        assert!(r.pruned.emptied.is_empty() && r.pruned.outside.is_empty());
        assert!(r.changed.contains(&id));
        assert_kept(&db, id, &np);
        // and a further rescan has nothing to do
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.files_processed, r.counters.added, r.counters.updated), (0, 0, 0));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn moved_and_renamed_file_is_relocated() {
        let root = tmp("mvr");
        let covers = tmp("mvr-covers");
        let p = root.join("Band - One.wma");
        std::fs::write(&p, vec![0u8; 64]).unwrap();
        set_mtime(&p, 1_600_000_000);
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        let id = all_tracks(&db)[0].id;
        make_liked_with_play(&db, id);
        std::fs::create_dir_all(root.join("x").join("y")).unwrap();
        let np = root.join("x").join("y").join("renamed song.wma");
        std::fs::rename(&p, &np).unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.added, r.counters.updated), (0, 1));
        assert!(r.pruned.emptied.is_empty());
        assert_kept(&db, id, &np);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn moved_file_with_new_mtime_is_matched_by_tags_and_duration() {
        let root = tmp("mvm");
        let covers = tmp("mvm-covers");
        let p = root.join("Band - Tune.wav");
        std::fs::write(&p, wav(2)).unwrap();
        set_mtime(&p, 1_600_000_000);
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        let id = all_tracks(&db)[0].id;
        make_liked_with_play(&db, id);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let np = root.join("sub").join("Band - Tune.wav");
        std::fs::rename(&p, &np).unwrap();
        set_mtime(&np, 1_700_000_000); // copied through a tool that changed the mtime
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!((r.counters.added, r.counters.grouped), (0, 0), "{:?}", r.counters);
        assert!(r.pruned.emptied.is_empty());
        assert_kept(&db, id, &np);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn ambiguous_identical_copies_are_not_relocated() {
        let root = tmp("amb");
        let covers = tmp("amb-covers");
        let (a, b) = (root.join("Band - One.wma"), root.join("Band - Two.wma"));
        for p in [&a, &b] {
            std::fs::write(p, vec![0u8; 64]).unwrap();
            set_mtime(p, 1_600_000_000);
        }
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!(all_tracks(&db).len(), 2);
        std::fs::create_dir_all(root.join("moved")).unwrap();
        std::fs::rename(&a, root.join("moved").join("a.wma")).unwrap();
        std::fs::rename(&b, root.join("moved").join("b.wma")).unwrap();
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        // no guess: old rows are reported missing, the files come in as new tracks
        assert_eq!(r.counters.updated, 0);
        assert_eq!(r.counters.added + r.counters.grouped, 2);
        assert_eq!(r.pruned.emptied.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn mass_missing_guard_counts_the_library_before_the_scan() {
        let root = tmp("mass");
        let covers = tmp("mass-covers");
        for i in 0..14u8 {
            std::fs::write(root.join(format!("Old - Song {i}.wma")), vec![0u8; 100 + i as usize]).unwrap();
        }
        let db = Db::open_in_memory().unwrap();
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!(all_tracks(&db).len(), 14);
        // everything vanishes (not a move: other sizes) while 16 other files arrive
        for e in std::fs::read_dir(&root).unwrap().flatten() {
            std::fs::remove_file(e.path()).unwrap();
        }
        for i in 0..16u8 {
            std::fs::write(root.join(format!("New - Tune {i}.wma")), vec![0u8; 300 + i as usize]).unwrap();
        }
        let r = run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        assert_eq!(r.counters.added, 16);
        assert_eq!(r.pruned.emptied.len(), 14);
        assert_eq!(r.tracks_before, 14);
        // the library now holds 30 tracks, but the guard looks at the 14 that existed
        assert_eq!(removal::guard(true, r.tracks_before, r.pruned.emptied.len()), removal::Guard::Hold("mass-missing"));
        assert_eq!(removal::guard(true, 30, 14), removal::Guard::Remove, "the old computation let this through");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn import_into_relocates_a_moved_file() {
        let root = tmp("impmv");
        let covers = tmp("impmv-covers");
        let p = root.join("Band - Live Wire.wma");
        std::fs::write(&p, vec![0u8; 64]).unwrap();
        set_mtime(&p, 1_600_000_000);
        let db = Db::open_in_memory().unwrap();
        let roots = vec![root.clone()];
        run_core(&db, &opts(&root, &covers, false), &mut Quiet).unwrap();
        let id = all_tracks(&db)[0].id;
        make_liked_with_play(&db, id);
        std::fs::create_dir_all(root.join("new")).unwrap();
        let np = root.join("new").join("Band - Live Wire.wma");
        std::fs::rename(&p, &np).unwrap();
        let (ids, _) = import_into(&db, &roots, &[], true, &covers, vec![np.clone()]);
        assert_eq!(ids, vec![id]);
        assert_kept(&db, id, &np);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&covers);
    }
}
