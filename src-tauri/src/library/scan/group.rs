//! Database side of the scanner: adding/updating tracks and their files, grouping duplicate
//! copies under one track, choosing the primary file, and pruning vanished files.
//! Nothing here touches the audio files themselves.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};

use super::tags::Meta;
use super::walk;
use crate::db::Db;
use crate::error::{now_ms, AppResult};
use crate::library::tracks::{normalize_title, primary_artist};
use crate::models::TrackId;

/// Durations of two copies of the same song may differ by this much.
pub const DURATION_TOLERANCE_MS: u64 = 3000;

#[derive(Debug, Clone, Default)]
pub struct FileRec {
    pub id: i64,
    pub track_id: TrackId,
    pub path: String,
    pub format: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub duration_ms: u64,
    pub file_size: u64,
    pub mtime_ms: i64,
}

fn rec(r: &rusqlite::Row) -> rusqlite::Result<FileRec> {
    Ok(FileRec {
        id: r.get(0)?,
        track_id: r.get(1)?,
        path: r.get(2)?,
        format: r.get(3)?,
        bitrate_kbps: r.get::<_, Option<i64>>(4)?.map(|v| v.max(0) as u32),
        sample_rate: r.get::<_, Option<i64>>(5)?.map(|v| v.max(0) as u32),
        bit_depth: r.get::<_, Option<i64>>(6)?.map(|v| v.max(0) as u32),
        duration_ms: r.get::<_, i64>(7)?.max(0) as u64,
        file_size: r.get::<_, i64>(8)?.max(0) as u64,
        mtime_ms: r.get(9)?,
    })
}

pub const FILE_COLS: &str = "id, track_id, path, format, bitrate_kbps, sample_rate, bit_depth, duration_ms, file_size, mtime_ms";

pub fn files_of(c: &Connection, track_id: TrackId) -> AppResult<Vec<FileRec>> {
    let mut st = c.prepare_cached(&format!("SELECT {FILE_COLS} FROM track_files WHERE track_id = ?1 ORDER BY id"))?;
    let rows = st.query_map([track_id], rec)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Quality rank: lossless first, then higher bitrate, sample rate and size.
fn rank(f: &FileRec) -> (bool, u32, u32, u64) {
    (
        super::formats::is_lossless_format(&f.format),
        f.bitrate_kbps.unwrap_or(0),
        f.sample_rate.unwrap_or(0),
        f.file_size,
    )
}

/// The best file of a set (ties go to the oldest row).
pub fn best_file(files: &[FileRec]) -> Option<&FileRec> {
    files.iter().max_by(|a, b| rank(a).cmp(&rank(b)).then(b.id.cmp(&a.id)))
}

/// Make `f` the file mirrored in `tracks`.
pub fn mirror(c: &Connection, track_id: TrackId, f: &FileRec) -> AppResult<()> {
    c.execute(
        "UPDATE tracks SET path = ?1, format = ?2, bitrate_kbps = ?3, file_size = ?4, duration_ms = ?5 WHERE id = ?6",
        params![f.path, f.format, f.bitrate_kbps, f.file_size as i64, f.duration_ms as i64, track_id],
    )?;
    Ok(())
}

/// Pick the primary file of a track (best quality unless the user pinned one) and mirror it.
/// Returns the chosen file; `None` when the track has no files.
pub fn choose_primary(c: &Connection, track_id: TrackId) -> AppResult<Option<FileRec>> {
    let files = files_of(c, track_id)?;
    if files.is_empty() {
        return Ok(None);
    }
    let (path, pinned): (String, bool) = c.query_row(
        "SELECT path, primary_pinned FROM tracks WHERE id = ?1",
        [track_id],
        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
    )?;
    let current = files.iter().find(|f| f.path.eq_ignore_ascii_case(&path) || walk::key(&f.path) == walk::key(&path));
    let chosen = match (pinned, current) {
        (true, Some(cur)) => cur.clone(),
        _ => {
            if pinned {
                c.execute("UPDATE tracks SET primary_pinned = 0 WHERE id = ?1", [track_id])?;
            }
            match best_file(&files) {
                Some(b) => b.clone(),
                None => return Ok(None),
            }
        }
    };
    mirror(c, track_id, &chosen)?;
    Ok(Some(chosen))
}

// ───────────────────────────── duplicate grouping ─────────────────────────────

#[derive(Debug, Clone)]
struct Cand {
    duration_ms: u64,
    album: Option<String>,
    track_no: Option<u32>,
}

/// In-memory lookup of existing tracks by ISRC and by normalized title + primary artist.
#[derive(Default)]
pub struct Grouper {
    by_isrc: HashMap<String, Vec<TrackId>>,
    by_key: HashMap<(String, String), Vec<TrackId>>,
    info: HashMap<TrackId, Cand>,
}

const UNKNOWN_ARTIST: &str = "unknown artist";

impl Grouper {
    pub fn load(c: &Connection) -> AppResult<Self> {
        let mut g = Grouper::default();
        let mut st = c.prepare("SELECT id, title, artist, isrc, duration_ms, album, track_no FROM tracks")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let id: TrackId = r.get(0)?;
            let title: String = r.get(1)?;
            let artist: String = r.get(2)?;
            let isrc: Option<String> = r.get(3)?;
            let dur: i64 = r.get(4)?;
            let album: Option<String> = r.get(5)?;
            let no: Option<i64> = r.get(6)?;
            g.add(id, &title, &artist, isrc.as_deref(), dur.max(0) as u64, album.as_deref(), no.map(|n| n.max(0) as u32));
        }
        Ok(g)
    }

    pub fn add(&mut self, id: TrackId, title: &str, artist: &str, isrc: Option<&str>, duration_ms: u64, album: Option<&str>, track_no: Option<u32>) {
        if let Some(i) = isrc.map(|i| i.trim().to_uppercase()).filter(|i| !i.is_empty()) {
            self.by_isrc.entry(i).or_default().push(id);
        }
        let key = (normalize_title(title), primary_artist(artist));
        if !key.0.is_empty() {
            self.by_key.entry(key).or_default().push(id);
        }
        self.info.insert(
            id,
            Cand {
                duration_ms,
                album: album.map(crate::library::tracks::normalize_text).filter(|a| !a.is_empty()),
                track_no: track_no.filter(|n| *n > 0),
            },
        );
    }

    /// An existing track the new file is another copy of.
    pub fn find(&self, m: &Meta) -> Option<TrackId> {
        if let Some(i) = m.isrc.as_deref().map(|i| i.trim().to_uppercase()).filter(|i| !i.is_empty()) {
            if let Some(id) = self.by_isrc.get(&i).and_then(|v| v.first()) {
                return Some(*id);
            }
        }
        if m.duration_ms == 0 {
            return None;
        }
        let key = (normalize_title(&m.title), primary_artist(&m.artist));
        if key.0.is_empty() || key.1 == UNKNOWN_ARTIST {
            return None;
        }
        let album = m.album.as_deref().map(crate::library::tracks::normalize_text).filter(|a| !a.is_empty());
        let track_no = m.track_no.filter(|n| *n > 0);
        let mut best: Option<(u64, TrackId)> = None;
        for id in self.by_key.get(&key)? {
            let Some(c) = self.info.get(id) else { continue };
            if c.duration_ms == 0 {
                continue;
            }
            let diff = c.duration_ms.abs_diff(m.duration_ms);
            if diff > DURATION_TOLERANCE_MS {
                continue;
            }
            // Both sides name an album track and they are different ones: not the same song.
            if let (Some(a1), Some(n1), Some(a2), Some(n2)) = (&album, track_no, &c.album, c.track_no) {
                if a1 != a2 || n1 != n2 {
                    continue;
                }
            }
            if best.is_none_or(|(d, _)| diff < d) {
                best = Some((diff, *id));
            }
        }
        best.map(|(_, id)| id)
    }
}

// ───────────────────────────── applying one file ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Added(TrackId),
    Grouped(TrackId),
    Updated(TrackId),
}

impl Outcome {
    pub fn track_id(&self) -> TrackId {
        match self {
            Outcome::Added(i) | Outcome::Grouped(i) | Outcome::Updated(i) => *i,
        }
    }
}

/// A file that was read and is ready to be stored.
#[derive(Debug, Clone)]
pub struct Incoming {
    pub path: String,
    pub meta: Meta,
}

fn insert_file(c: &Connection, track_id: TrackId, inc: &Incoming) -> AppResult<()> {
    let m = &inc.meta;
    c.execute(
        "INSERT INTO track_files (track_id, path, format, bitrate_kbps, sample_rate, bit_depth, duration_ms, file_size, mtime_ms, added_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            track_id, inc.path, m.format, m.bitrate_kbps, m.sample_rate, m.bit_depth,
            m.duration_ms as i64, m.file_size as i64, m.mtime_ms, now_ms()
        ],
    )?;
    Ok(())
}

/// Store one read file: refresh it when its path is known, otherwise group it under an
/// existing track (when `group` and a match is found) or create a new local track.
pub fn apply(c: &Connection, g: &mut Grouper, group: bool, inc: &Incoming) -> AppResult<Outcome> {
    c.execute_batch("SAVEPOINT scan_item")?;
    match apply_inner(c, g, group, inc) {
        Ok(o) => {
            c.execute_batch("RELEASE scan_item")?;
            Ok(o)
        }
        Err(e) => {
            let _ = c.execute_batch("ROLLBACK TO scan_item; RELEASE scan_item");
            Err(e)
        }
    }
}

fn apply_inner(c: &Connection, g: &mut Grouper, group: bool, inc: &Incoming) -> AppResult<Outcome> {
    let m = &inc.meta;
    let existing: Option<(i64, TrackId)> = c
        .query_row("SELECT id, track_id FROM track_files WHERE path = ?1", [&inc.path], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    if let Some((file_id, track_id)) = existing {
        c.execute(
            "UPDATE track_files SET format=?1, bitrate_kbps=?2, sample_rate=?3, bit_depth=?4, duration_ms=?5, file_size=?6, mtime_ms=?7 WHERE id=?8",
            params![m.format, m.bitrate_kbps, m.sample_rate, m.bit_depth, m.duration_ms as i64, m.file_size as i64, m.mtime_ms, file_id],
        )?;
        let primary = choose_primary(c, track_id)?;
        let is_primary = primary.is_some_and(|p| p.id == file_id);
        let (source, edited, status): (Option<String>, bool, String) = c.query_row(
            "SELECT source, user_edited, match_status FROM tracks WHERE id = ?1",
            [track_id],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0, r.get(2)?)),
        )?;
        let local = source.as_deref() == Some("local");
        if local && is_primary && !edited && status != "manual" {
            refresh_tags(c, track_id, m)?;
        }
        return Ok(Outcome::Updated(track_id));
    }

    if group {
        if let Some(tid) = g.find(m) {
            insert_file(c, tid, inc)?;
            choose_primary(c, tid)?;
            // Fill gaps in a local, unedited track from the new copy.
            c.execute(
                "UPDATE tracks SET
                    album = COALESCE(album, ?1), album_artist = COALESCE(album_artist, ?2), genre = COALESCE(genre, ?3),
                    year = COALESCE(year, ?4), track_no = COALESCE(track_no, ?5), isrc = COALESCE(isrc, ?6),
                    cover_path = COALESCE(cover_path, ?7), loudness_lufs = COALESCE(loudness_lufs, ?8)
                 WHERE id = ?9 AND source = 'local' AND user_edited = 0",
                params![m.album, m.album_artist, m.genre, m.year, m.track_no, m.isrc, m.cover_path, m.loudness_lufs, tid],
            )?;
            return Ok(Outcome::Grouped(tid));
        }
    }

    let now = now_ms();
    let added = if m.mtime_ms > 0 { m.mtime_ms.min(now) } else { now };
    let id: TrackId = c.query_row(
        "INSERT INTO tracks (title, artist, album, album_artist, genre, year, track_no, duration_ms, path, cover_path,
            source, isrc, loudness_lufs, added_at, file_size, format, bitrate_kbps, match_status)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'local',?11,?12,?13,?14,?15,?16,'pending') RETURNING id",
        params![
            m.title, m.artist, m.album, m.album_artist, m.genre, m.year, m.track_no, m.duration_ms as i64, inc.path,
            m.cover_path, m.isrc, m.loudness_lufs, added, m.file_size as i64, m.format, m.bitrate_kbps
        ],
        |r| r.get(0),
    )?;
    insert_file(c, id, inc)?;
    g.add(id, &m.title, &m.artist, m.isrc.as_deref(), m.duration_ms, m.album.as_deref(), m.track_no);
    Ok(Outcome::Added(id))
}

/// Re-apply the file's own tags to its (local, unedited) track. Values the file lacks are kept
/// (they may have been filled in by online matching). A real change queues a new match.
fn refresh_tags(c: &Connection, track_id: TrackId, m: &Meta) -> AppResult<()> {
    let old = crate::library::tracks::get_conn(c, track_id)?;
    let differs = old.title != m.title
        || old.artist != m.artist
        || m.album.is_some() && old.album != m.album
        || m.album_artist.is_some() && old.album_artist != m.album_artist
        || m.genre.is_some() && old.genre != m.genre
        || m.year.is_some() && old.year != m.year
        || m.track_no.is_some() && old.track_no != m.track_no
        || m.isrc.is_some() && old.isrc != m.isrc;
    c.execute(
        "UPDATE tracks SET title = ?1, artist = ?2, album = COALESCE(?3, album), album_artist = COALESCE(?4, album_artist),
            genre = COALESCE(?5, genre), year = COALESCE(?6, year), track_no = COALESCE(?7, track_no),
            isrc = COALESCE(?8, isrc), loudness_lufs = COALESCE(?9, loudness_lufs), cover_path = COALESCE(?10, cover_path)
         WHERE id = ?11",
        params![m.title, m.artist, m.album, m.album_artist, m.genre, m.year, m.track_no, m.isrc, m.loudness_lufs, m.cover_path, track_id],
    )?;
    if differs {
        c.execute("UPDATE tracks SET match_status = 'pending' WHERE id = ?1 AND source = 'local'", [track_id])?;
    }
    Ok(())
}

/// Stamp `mtime` on files whose stored mtime is 0 (rows migrated from before scanning), when
/// their size still matches, so they are skipped from now on.
pub fn stamp_mtime(c: &Connection, path: &str, mtime_ms: i64) -> AppResult<()> {
    c.execute("UPDATE track_files SET mtime_ms = ?1 WHERE path = ?2 AND mtime_ms = 0", params![mtime_ms, path])?;
    Ok(())
}

// ───────────────────────────── pruning / missing files ─────────────────────────────

#[derive(Debug, Default)]
pub struct Pruned {
    /// Tracks that lost their last file (go through `removal::remove_or_ask`).
    pub emptied: Vec<TrackId>,
    /// Local tracks whose files are all outside every library folder.
    pub outside: Vec<TrackId>,
    /// Tracks whose file list or primary changed.
    pub changed: Vec<TrackId>,
    pub files_removed: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum Fate {
    Keep,
    Gone,
    Outside,
}

fn file_gone(path: &str) -> bool {
    matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Remove `track_files` rows whose file vanished (below a reachable root) or lies outside
/// every root (local tracks only). `seen` holds `walk::key` of every file the walk found.
/// With `allow_empty` false the last row of a track is kept (removal of missing tracks is off).
pub fn prune(
    db: &Db,
    roots: &[PathBuf],
    reachable: &[bool],
    seen: &HashSet<String>,
    allow_empty: bool,
) -> AppResult<Pruned> {
    let rows: Vec<(i64, TrackId, String, bool)> = db.with(|c| {
        let mut st = c.prepare(
            "SELECT f.id, f.track_id, f.path, COALESCE(t.source,'') = 'local' FROM track_files f JOIN tracks t ON t.id = f.track_id",
        )?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, bool>(3)?)))?;
        Ok(r.collect::<Result<Vec<_>, _>>()?)
    })?;

    let mut fate: HashMap<i64, Fate> = HashMap::new();
    for (id, _, path, local) in &rows {
        let f = if seen.contains(&walk::key(path)) {
            Fate::Keep
        } else {
            match walk::root_of(roots, path) {
                Some(i) if !reachable.get(i).copied().unwrap_or(false) => Fate::Keep,
                Some(_) => {
                    if file_gone(path) { Fate::Gone } else { Fate::Keep }
                }
                None if *local => Fate::Outside,
                None => Fate::Keep,
            }
        };
        if f != Fate::Keep {
            fate.insert(*id, f);
        }
    }
    let mut out = Pruned::default();
    if fate.is_empty() {
        return Ok(out);
    }

    let mut by_track: HashMap<TrackId, Vec<(i64, bool)>> = HashMap::new(); // (file id, removable)
    for (id, tid, _, _) in &rows {
        by_track.entry(*tid).or_default().push((*id, fate.contains_key(id)));
    }
    let mut delete_ids: Vec<i64> = Vec::new();
    let mut touched: Vec<TrackId> = Vec::new();
    for (tid, files) in &by_track {
        if !files.iter().any(|(_, rm)| *rm) {
            continue;
        }
        let all_removed = files.iter().all(|(_, rm)| *rm);
        if all_removed {
            let all_outside = files.iter().all(|(id, _)| fate.get(id) == Some(&Fate::Outside));
            if all_outside {
                out.outside.push(*tid);
            } else if allow_empty {
                out.emptied.push(*tid);
            }
            // The track itself goes away through the removal code (its rows cascade).
            continue;
        }
        for (id, rm) in files {
            if *rm {
                delete_ids.push(*id);
            }
        }
        touched.push(*tid);
    }
    out.emptied.sort_unstable();
    out.outside.sort_unstable();
    out.files_removed = delete_ids.len();
    db.tx(|tx| {
        for chunk in delete_ids.chunks(400) {
            let ph = vec!["?"; chunk.len()].join(",");
            tx.execute(&format!("DELETE FROM track_files WHERE id IN ({ph})"), rusqlite::params_from_iter(chunk.iter()))?;
        }
        for tid in &touched {
            choose_primary(tx, *tid)?;
        }
        Ok(())
    })?;
    out.changed = touched;
    Ok(out)
}

// ───────────────────────────── relocation of moved files ─────────────────────────────

/// A file row whose file is gone from a reachable folder and was not seen by the walk: the
/// old location of a file that may just have been moved.
#[derive(Debug, Clone)]
pub struct Orphan {
    pub file_id: i64,
    pub track_id: TrackId,
    pub path: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub duration_ms: u64,
    /// (normalized title, primary artist) of the owning track.
    pub key: (String, String),
}

/// Orphan file rows: not in `seen`, below a reachable root, and really gone from disk.
pub fn load_orphans(db: &Db, roots: &[PathBuf], reachable: &[bool], seen: &HashSet<String>) -> AppResult<Vec<Orphan>> {
    let rows: Vec<(i64, TrackId, String, i64, i64, i64, String, String)> = db.with(|c| {
        let mut st = c.prepare(
            "SELECT f.id, f.track_id, f.path, f.file_size, f.mtime_ms, f.duration_ms, t.title, t.artist
             FROM track_files f JOIN tracks t ON t.id = f.track_id",
        )?;
        let r = st.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?;
        Ok(r.collect::<Result<Vec<_>, _>>()?)
    })?;
    let mut out = Vec::new();
    for (file_id, track_id, path, size, mtime_ms, dur, title, artist) in rows {
        if seen.contains(&walk::key(&path)) {
            continue;
        }
        let Some(i) = walk::root_of(roots, &path) else { continue };
        if !reachable.get(i).copied().unwrap_or(false) || !file_gone(&path) {
            continue;
        }
        out.push(Orphan {
            file_id,
            track_id,
            path,
            size: size.max(0) as u64,
            mtime_ms,
            duration_ms: dur.max(0) as u64,
            key: (normalize_title(&title), primary_artist(&artist)),
        });
    }
    Ok(out)
}

/// Matches new files to orphans. A match must be unique in both directions.
#[derive(Debug, Default)]
pub struct Relocator {
    orphans: Vec<Orphan>,
    used: HashSet<i64>,
    new_by_size: HashMap<u64, usize>,
    new_by_stamp: HashMap<(u64, i64), usize>,
}

/// Two copies of a moved file have the same length; allow for rounding differences.
const RELOCATE_DURATION_MS: u64 = 1000;

impl Relocator {
    pub fn new(orphans: Vec<Orphan>) -> Self {
        Relocator { orphans, ..Default::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.orphans.iter().all(|o| self.used.contains(&o.file_id))
    }

    /// Record the (size, mtime) of every file still waiting to be stored as new.
    pub fn count_new(&mut self, new: impl Iterator<Item = (u64, i64)>) {
        self.new_by_size.clear();
        self.new_by_stamp.clear();
        for (s, m) in new {
            *self.new_by_size.entry(s).or_default() += 1;
            *self.new_by_stamp.entry((s, m)).or_default() += 1;
        }
    }

    fn free(&self) -> impl Iterator<Item = &Orphan> {
        self.orphans.iter().filter(|o| !self.used.contains(&o.file_id))
    }

    pub fn mark_used(&mut self, file_id: i64) {
        self.used.insert(file_id);
    }

    /// Same size and mtime (a plain move or rename keeps both).
    pub fn by_stamp(&self, size: u64, mtime_ms: i64) -> Option<&Orphan> {
        if mtime_ms <= 0 || self.new_by_stamp.get(&(size, mtime_ms)).copied().unwrap_or(0) != 1 {
            return None;
        }
        let mut it = self.free().filter(|o| o.size == size && o.mtime_ms == mtime_ms);
        let first = it.next()?;
        if it.next().is_some() { None } else { Some(first) }
    }

    /// Same size, duration within 1 s and the same normalized title + artist.
    pub fn by_meta(&self, m: &Meta) -> Option<&Orphan> {
        if m.duration_ms == 0 || m.file_size == 0 || self.new_by_size.get(&m.file_size).copied().unwrap_or(0) != 1 {
            return None;
        }
        let key = (normalize_title(&m.title), primary_artist(&m.artist));
        if key.0.is_empty() {
            return None;
        }
        let mut it = self.free().filter(|o| {
            o.size == m.file_size && o.duration_ms > 0 && o.duration_ms.abs_diff(m.duration_ms) <= RELOCATE_DURATION_MS && o.key == key
        });
        let first = it.next()?;
        if it.next().is_some() { None } else { Some(first) }
    }
}

/// Point the orphan's file row (and the track's mirrored path) at `new_path`. Returns false
/// when `new_path` is already stored (nothing to relocate).
pub fn relocate_to(c: &Connection, o: &Orphan, new_path: &str) -> AppResult<bool> {
    let taken: Option<i64> =
        c.query_row("SELECT id FROM track_files WHERE path = ?1", [new_path], |r| r.get(0)).optional()?;
    if taken.is_some() {
        return Ok(false);
    }
    c.execute(
        "UPDATE track_files SET path = ?1, format = ?2 WHERE id = ?3",
        params![new_path, super::formats::format_of(std::path::Path::new(new_path)), o.file_id],
    )?;
    c.execute(
        "UPDATE tracks SET path = ?1 WHERE id = ?2 AND path = ?3 COLLATE NOCASE",
        params![new_path, o.track_id, o.path],
    )?;
    choose_primary(c, o.track_id)?;
    log::info!("relocated {} -> {}", o.path, new_path);
    Ok(true)
}

/// Tracks whose files are ALL missing from disk. A track that only lost its primary (an
/// alternate still exists) gets that alternate promoted instead.
pub fn find_missing(db: &Db) -> AppResult<Vec<TrackId>> {
    let rows: Vec<(TrackId, String)> = db.with(|c| {
        let mut st = c.prepare("SELECT track_id, path FROM track_files ORDER BY track_id")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(r.collect::<Result<Vec<_>, _>>()?)
    })?;
    let mut missing = Vec::new();
    let mut promote = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let tid = rows[i].0;
        let mut j = i;
        let (mut any_ok, mut any_gone) = (false, false);
        while j < rows.len() && rows[j].0 == tid {
            if std::path::Path::new(&rows[j].1).exists() { any_ok = true } else { any_gone = true }
            j += 1;
        }
        if !any_ok {
            missing.push(tid);
        } else if any_gone {
            promote.push((tid, rows[i..j].iter().filter(|(_, p)| !std::path::Path::new(p).exists()).map(|(_, p)| p.clone()).collect::<Vec<_>>()));
        }
        i = j;
    }
    // Tracks with no file row at all (should not happen) fall back to the mirrored path.
    let orphans: Vec<(TrackId, String)> = db.with(|c| {
        let mut st = c.prepare("SELECT id, path FROM tracks WHERE id NOT IN (SELECT track_id FROM track_files)")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(r.collect::<Result<Vec<_>, _>>()?)
    })?;
    missing.extend(orphans.into_iter().filter(|(_, p)| !std::path::Path::new(p).exists()).map(|(i, _)| i));
    if !promote.is_empty() {
        db.tx(|tx| {
            for (tid, gone) in &promote {
                for p in gone {
                    tx.execute("DELETE FROM track_files WHERE track_id = ?1 AND path = ?2", params![tid, p])?;
                }
                choose_primary(tx, *tid)?;
            }
            Ok(())
        })?;
    }
    Ok(missing)
}

/// Remove one file row (the file vanished). Returns the track id when it was the track's last
/// file (the row is then kept and the caller decides whether to remove the track).
pub fn remove_file_row(db: &Db, file_id: i64) -> AppResult<Option<TrackId>> {
    db.tx(|tx| {
        let tid: Option<TrackId> =
            tx.query_row("SELECT track_id FROM track_files WHERE id = ?1", [file_id], |r| r.get(0)).optional()?;
        let Some(tid) = tid else { return Ok(None) };
        let n: i64 = tx.query_row("SELECT COUNT(*) FROM track_files WHERE track_id = ?1", [tid], |r| r.get(0))?;
        if n <= 1 {
            return Ok(Some(tid));
        }
        tx.execute("DELETE FROM track_files WHERE id = ?1", [file_id])?;
        choose_primary(tx, tid)?;
        Ok(None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(title: &str, artist: &str, fmt: &str, dur: u64, bitrate: u32) -> Meta {
        Meta {
            title: title.into(),
            artist: artist.into(),
            duration_ms: dur,
            bitrate_kbps: Some(bitrate),
            format: fmt.into(),
            file_size: 1000,
            mtime_ms: 5_000,
            ..Default::default()
        }
    }
    fn inc(path: &str, m: Meta) -> Incoming {
        Incoming { path: path.into(), meta: m }
    }
    fn run(db: &Db, g: &mut Grouper, i: Incoming) -> Outcome {
        db.with(|c| apply(c, g, true, &i)).unwrap()
    }
    fn files(db: &Db, t: TrackId) -> Vec<FileRec> {
        db.with(|c| files_of(c, t)).unwrap()
    }
    fn path_of(db: &Db, t: TrackId) -> String {
        crate::library::tracks::get(db, t).unwrap().path
    }

    #[test]
    fn same_song_groups_and_lossless_is_primary() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let a = run(&db, &mut g, inc("C:\\m\\a.mp3", meta("Song", "Artist", "mp3", 200_000, 320)));
        let Outcome::Added(t) = a else { panic!("{a:?}") };
        let b = run(&db, &mut g, inc("D:\\x\\Song (copy).flac", meta("Song", "Artist", "flac", 201_500, 900)));
        assert_eq!(b, Outcome::Grouped(t));
        assert_eq!(files(&db, t).len(), 2);
        let tr = crate::library::tracks::get(&db, t).unwrap();
        assert_eq!(tr.path, "D:\\x\\Song (copy).flac");
        assert_eq!(tr.format, "flac");
        assert_eq!(tr.file_count, 2);
        // a lower quality third copy does not take over
        let c = run(&db, &mut g, inc("C:\\m\\other.mp3", meta("Song", "Artist", "mp3", 200_100, 128)));
        assert_eq!(c, Outcome::Grouped(t));
        assert_eq!(path_of(&db, t), "D:\\x\\Song (copy).flac");
    }

    #[test]
    fn variants_lengths_and_album_tracks_do_not_group() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t) = run(&db, &mut g, inc("1.mp3", meta("Song", "Artist", "mp3", 200_000, 192))) else { panic!() };
        // live version, different length, other artist: all separate tracks
        for (i, m) in [
            meta("Song (Live)", "Artist", "mp3", 200_000, 192),
            meta("Song", "Artist", "mp3", 230_000, 192),
            meta("Song", "Someone Else", "mp3", 200_000, 192),
        ]
        .into_iter()
        .enumerate()
        {
            let o = run(&db, &mut g, inc(&format!("v{i}.mp3"), m));
            assert!(matches!(o, Outcome::Added(id) if id != t), "{o:?}");
        }
        // same title/artist/length but different album tracks
        let mut a = meta("Intro", "Band", "mp3", 60_000, 192);
        a.album = Some("Album".into());
        a.track_no = Some(1);
        let Outcome::Added(first) = run(&db, &mut g, inc("i1.mp3", a.clone())) else { panic!() };
        let mut b = a.clone();
        b.track_no = Some(9);
        assert!(matches!(run(&db, &mut g, inc("i2.mp3", b)), Outcome::Added(id) if id != first));
        // identical album + number groups
        assert_eq!(run(&db, &mut g, inc("i3.flac", a)), Outcome::Grouped(first));
    }

    #[test]
    fn isrc_groups_regardless_of_title_and_length() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let mut a = meta("One", "A", "mp3", 100_000, 128);
        a.isrc = Some("USABC1234567".into());
        let Outcome::Added(t) = run(&db, &mut g, inc("a.mp3", a)) else { panic!() };
        let mut b = meta("One - Remastered", "A", "m4a", 140_000, 256);
        b.isrc = Some("usabc1234567".into());
        assert_eq!(run(&db, &mut g, inc("b.m4a", b)), Outcome::Grouped(t));
    }

    #[test]
    fn grouping_can_be_disabled_and_unknown_artist_never_groups() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let m = meta("Song", "Artist", "mp3", 200_000, 128);
        db.with(|c| apply(c, &mut g, false, &inc("a.mp3", m.clone()))).unwrap();
        let o = db.with(|c| apply(c, &mut g, false, &inc("b.mp3", m))).unwrap();
        assert!(matches!(o, Outcome::Added(_)));
        let u = meta("Track", "Unknown Artist", "mp3", 100_000, 128);
        run(&db, &mut g, inc("u1.mp3", u.clone()));
        assert!(matches!(run(&db, &mut g, inc("u2.mp3", u)), Outcome::Added(_)));
    }

    #[test]
    fn pinned_primary_survives_regrouping_and_unpins_when_gone() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t) = run(&db, &mut g, inc("a.mp3", meta("S", "A", "mp3", 100_000, 128))) else { panic!() };
        run(&db, &mut g, inc("b.flac", meta("S", "A", "flac", 100_000, 900)));
        assert_eq!(path_of(&db, t), "b.flac");
        let fa = files(&db, t).into_iter().find(|f| f.path == "a.mp3").unwrap();
        db.with(|c| {
            mirror(c, t, &fa)?;
            c.execute("UPDATE tracks SET primary_pinned = 1 WHERE id = ?1", [t])?;
            Ok(())
        })
        .unwrap();
        run(&db, &mut g, inc("c.flac", meta("S", "A", "flac", 100_000, 1000)));
        assert_eq!(path_of(&db, t), "a.mp3");
        // the pinned file disappears: automatic choice again
        db.with(|c| {
            c.execute("DELETE FROM track_files WHERE path = 'a.mp3'", [])?;
            choose_primary(c, t)?;
            Ok(())
        })
        .unwrap();
        assert_eq!(path_of(&db, t), "c.flac");
    }

    #[test]
    fn changed_file_refreshes_tags_unless_edited() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t) = run(&db, &mut g, inc("a.mp3", meta("Old", "A", "mp3", 100_000, 128))) else { panic!() };
        db.with(|c| {
            c.execute("UPDATE tracks SET match_status = 'matched', album = 'Filled' WHERE id = ?1", [t])?;
            Ok(())
        })
        .unwrap();
        // same tags again: nothing about matching changes, matched album survives
        assert_eq!(run(&db, &mut g, inc("a.mp3", meta("Old", "A", "mp3", 100_000, 128))), Outcome::Updated(t));
        let tr = crate::library::tracks::get(&db, t).unwrap();
        assert_eq!((tr.match_status.as_str(), tr.album.as_deref()), ("matched", Some("Filled")));
        // retagged file: title refreshed, match queued again
        run(&db, &mut g, inc("a.mp3", meta("New", "A", "mp3", 100_000, 128)));
        let tr = crate::library::tracks::get(&db, t).unwrap();
        assert_eq!((tr.title.as_str(), tr.match_status.as_str()), ("New", "pending"));
        // user edit wins
        db.with(|c| {
            c.execute("UPDATE tracks SET user_edited = 1, title = 'Mine' WHERE id = ?1", [t])?;
            Ok(())
        })
        .unwrap();
        run(&db, &mut g, inc("a.mp3", meta("Newer", "A", "mp3", 100_000, 128)));
        assert_eq!(crate::library::tracks::get(&db, t).unwrap().title, "Mine");
        assert_eq!(files(&db, t).len(), 1);
    }

    #[test]
    fn prune_promotes_and_reports_emptied() {
        let dir = std::env::temp_dir().join(format!("foxtrot-prune-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n).to_string_lossy().into_owned();
        std::fs::write(p("keep.mp3"), b"x").unwrap();
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t1) = run(&db, &mut g, inc(&p("gone.flac"), meta("S", "A", "flac", 100_000, 900))) else { panic!() };
        run(&db, &mut g, inc(&p("keep.mp3"), meta("S", "A", "mp3", 100_000, 128)));
        let Outcome::Added(t2) = run(&db, &mut g, inc(&p("all-gone.mp3"), meta("Z", "B", "mp3", 90_000, 128))) else { panic!() };
        // a local track outside every root, and a download outside every root
        let Outcome::Added(t3) = run(&db, &mut g, inc("E:\\old\\x.mp3", meta("Q", "C", "mp3", 90_000, 128))) else { panic!() };
        db.with(|c| {
            c.execute(
                "INSERT INTO tracks (title, artist, path, source, added_at, format) VALUES ('D','D','F:\\dl\\d.opus','youtube',1,'opus')",
                [],
            )?;
            c.execute("INSERT INTO track_files (track_id, path, format, added_at) SELECT id, path, format, 1 FROM tracks WHERE source='youtube'", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(path_of(&db, t1), p("gone.flac"));

        let roots = vec![dir.clone()];
        let seen: HashSet<String> = [walk::key(&p("keep.mp3"))].into_iter().collect();
        // unreachable root: nothing is touched
        let r = prune(&db, &roots, &[false], &seen, true).unwrap();
        assert!(r.emptied.is_empty() && r.changed.is_empty() && r.files_removed == 0);
        assert_eq!(r.outside, vec![t3]);
        let r = prune(&db, &roots, &[true], &seen, true).unwrap();
        assert_eq!(r.emptied, vec![t2]);
        assert_eq!(r.outside, vec![t3]);
        assert_eq!(r.changed, vec![t1]);
        assert_eq!(path_of(&db, t1), p("keep.mp3"));
        assert_eq!(files(&db, t1).len(), 1);
        // removal of missing tracks switched off: the last file row is kept
        let r = prune(&db, &roots, &[true], &seen, false).unwrap();
        assert!(r.emptied.is_empty());
        assert_eq!(files(&db, t2).len(), 1);
        // find_missing: only t2 (all files gone); t3 and the download live elsewhere and are gone too
        let miss = find_missing(&db).unwrap();
        assert!(miss.contains(&t2) && !miss.contains(&t1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_missing_promotes_alternate() {
        let dir = std::env::temp_dir().join(format!("foxtrot-miss-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let alive = dir.join("alive.mp3").to_string_lossy().into_owned();
        std::fs::write(&alive, b"x").unwrap();
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t) = run(&db, &mut g, inc("Z:\\nope\\a.flac", meta("S", "A", "flac", 100_000, 900))) else { panic!() };
        run(&db, &mut g, inc(&alive, meta("S", "A", "mp3", 100_000, 128)));
        assert_eq!(path_of(&db, t), "Z:\\nope\\a.flac");
        assert!(find_missing(&db).unwrap().is_empty());
        assert_eq!(path_of(&db, t), alive);
        assert_eq!(files(&db, t).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
