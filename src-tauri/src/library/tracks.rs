//! Track CRUD, search, duplicate detection, artist/album summaries, covers, tag writing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, Row};
use unicode_normalization::UnicodeNormalization;

use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{
    AlbumSummary, ArtistSummary, NewTrack, Track, TrackId, TrackPatch, TrackQuery, TrackSort,
};

/// Column list for `FROM tracks t` queries; pair with [`row_to_track`].
/// Number of columns in [`COLS`]; queries appending extra columns read them from this index.
pub const N_COLS: usize = 27;
pub const COLS: &str = "t.id, t.title, t.artist, t.album, t.album_artist, t.genre, t.year, \
t.track_no, t.duration_ms, t.path, t.cover_path, t.source, t.source_url, t.isrc, t.loudness_lufs, \
t.favorite, t.play_count, t.skip_count, t.last_played, t.added_at, t.file_size, t.format, t.bitrate_kbps, t.cover_url, \n(SELECT COUNT(*) FROM track_files f WHERE f.track_id = t.id), t.match_status, \n(SELECT m.provider_id FROM track_matches m WHERE m.track_id = t.id)";

pub fn row_to_track(r: &Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        title: r.get(1)?,
        artist: r.get(2)?,
        album: r.get(3)?,
        album_artist: r.get(4)?,
        genre: r.get(5)?,
        year: r.get(6)?,
        track_no: r.get::<_, Option<i64>>(7)?.map(|v| v.max(0) as u32),
        duration_ms: r.get::<_, i64>(8)?.max(0) as u64,
        path: r.get(9)?,
        cover_path: r.get(10)?,
        source: r.get(11)?,
        source_url: r.get(12)?,
        isrc: r.get(13)?,
        loudness_lufs: r.get::<_, Option<f64>>(14)?.map(|v| v as f32),
        favorite: r.get::<_, i64>(15)? != 0,
        play_count: r.get::<_, i64>(16)?.max(0) as u32,
        skip_count: r.get::<_, i64>(17)?.max(0) as u32,
        last_played: r.get(18)?,
        added_at: r.get(19)?,
        file_size: r.get::<_, i64>(20)?.max(0) as u64,
        format: r.get(21)?,
        bitrate_kbps: r.get::<_, Option<i64>>(22)?.map(|v| v.max(0) as u32),
        cover_url: r.get(23)?,
        file_count: r.get::<_, i64>(24)?.max(0) as u32,
        match_status: r.get(25)?,
        match_provider: r.get::<_, Option<String>>(26)?.and_then(|p| p.split_once(':').map(|(a, _)| a.to_string())),
    })
}

pub(crate) fn get_conn(c: &Connection, id: TrackId) -> AppResult<Track> {
    c.query_row(
        &format!("SELECT {COLS} FROM tracks t WHERE t.id = ?1"),
        [id],
        row_to_track,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("track {id}")),
        e => e.into(),
    })
}

pub(crate) fn get_many_conn(c: &Connection, ids: &[TrackId]) -> AppResult<Vec<Track>> {
    let mut map: HashMap<TrackId, Track> = HashMap::new();
    for chunk in ids.chunks(500) {
        let ph = vec!["?"; chunk.len()].join(",");
        let mut st = c.prepare(&format!("SELECT {COLS} FROM tracks t WHERE t.id IN ({ph})"))?;
        let rows = st.query_map(params_from_iter(chunk.iter()), row_to_track)?;
        for r in rows {
            let t = r?;
            map.insert(t.id, t);
        }
    }
    Ok(ids.iter().filter_map(|id| map.get(id).cloned()).collect())
}

/// SHARED (download): insert a finished download, returns new id.
/// If the path already exists the row's metadata is refreshed (counts/favorite are kept).
/// The file also gets its `track_files` row. When the folder scan already imported this very
/// file as a local track, that track is updated instead of creating a second one.
pub fn insert(db: &Db, t: &NewTrack) -> AppResult<TrackId> {
    db.tx(|c| {
        let mtime = std::fs::metadata(&t.path).map(|m| crate::library::scan::walk::mtime_ms(&m)).unwrap_or(0);
        let known: Option<TrackId> = {
            use rusqlite::OptionalExtension;
            c.query_row("SELECT track_id FROM track_files WHERE path = ?1", [&t.path], |r| r.get(0)).optional()?
        };
        let id: TrackId = if let Some(tid) = known {
            // Already known (imported by the scanner first): becomes the download's record.
            c.execute(
                "UPDATE tracks SET title=?1, artist=?2, album=?3, album_artist=?4, genre=?5, year=?6, track_no=?7,
                    cover_path=COALESCE(?8, cover_path), source=?9, source_url=?10, isrc=?11, loudness_lufs=?12,
                    cover_url=COALESCE(?13, cover_url), match_status='' WHERE id=?14",
                params![
                    t.title, t.artist, t.album, t.album_artist, t.genre, t.year, t.track_no, t.cover_path, t.source,
                    t.source_url, t.isrc, t.loudness_lufs, t.cover_url, tid
                ],
            )?;
            tid
        } else {
            c.query_row(
                "INSERT INTO tracks (title, artist, album, album_artist, genre, year, track_no, duration_ms, path,
                    cover_path, source, source_url, isrc, loudness_lufs, added_at, file_size, format, bitrate_kbps, cover_url)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
                 ON CONFLICT(path) DO UPDATE SET
                    title=excluded.title, artist=excluded.artist, album=excluded.album,
                    album_artist=excluded.album_artist, genre=excluded.genre, year=excluded.year,
                    track_no=excluded.track_no, duration_ms=excluded.duration_ms, cover_path=excluded.cover_path,
                    source=excluded.source, source_url=excluded.source_url, isrc=excluded.isrc,
                    loudness_lufs=excluded.loudness_lufs, file_size=excluded.file_size,
                    format=excluded.format, bitrate_kbps=excluded.bitrate_kbps,
                    cover_url=COALESCE(excluded.cover_url, cover_url)
                 RETURNING id",
                params![
                    t.title,
                    t.artist,
                    t.album,
                    t.album_artist,
                    t.genre,
                    t.year,
                    t.track_no,
                    t.duration_ms as i64,
                    t.path,
                    t.cover_path,
                    t.source,
                    t.source_url,
                    t.isrc,
                    t.loudness_lufs,
                    now_ms(),
                    t.file_size as i64,
                    t.format,
                    t.bitrate_kbps,
                    t.cover_url,
                ],
                |r| r.get(0),
            )?
        };
        // The file row of this path (upsert) and, when it is the primary, the mirrored fields.
        c.execute(
            "INSERT INTO track_files (track_id, path, format, bitrate_kbps, duration_ms, file_size, mtime_ms, added_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(path) DO UPDATE SET format=excluded.format, bitrate_kbps=excluded.bitrate_kbps,
                duration_ms=excluded.duration_ms, file_size=excluded.file_size, mtime_ms=excluded.mtime_ms",
            params![id, t.path, t.format, t.bitrate_kbps, t.duration_ms as i64, t.file_size as i64, mtime, now_ms()],
        )?;
        if known.is_some() {
            c.execute(
                "UPDATE tracks SET format=?1, bitrate_kbps=?2, duration_ms=?3, file_size=?4 WHERE id=?5 AND path = ?6 COLLATE NOCASE",
                params![t.format, t.bitrate_kbps, t.duration_ms as i64, t.file_size as i64, id, t.path],
            )?;
        }
        Ok(id)
    })
}

/// SHARED (player, others)
pub fn get(db: &Db, id: TrackId) -> AppResult<Track> {
    db.with(|c| get_conn(c, id))
}

/// SHARED (player): fetch many, preserving the order of `ids`, silently skipping missing.
pub fn get_many(db: &Db, ids: &[TrackId]) -> AppResult<Vec<Track>> {
    db.with(|c| get_many_conn(c, ids))
}

// ───────────────────────── normalization / duplicates ─────────────────────────

static BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\(\[\{][^\)\]\}]*[\)\]\}]").unwrap());
static FEAT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(feat|ft|featuring)\b\.?.*$").unwrap());
static REMASTER_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s-\s[^-]*remaster[^-]*$").unwrap());
static VARIANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)remix|live|acoustic|instrumental|cover|karaoke|sped|slowed|nightcore|demo|mix").unwrap()
});
static ARTIST_SPLIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(,|;|&|/|\bfeat\b\.?|\bft\b\.?|\bfeaturing\b|\bwith\b|\bx\b|\band\b)\s*").unwrap()
});

/// Lowercase, NFKD, drop diacritics and punctuation, collapse whitespace.
pub fn normalize_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.nfkd() {
        if ('\u{0300}'..='\u{036f}').contains(&ch) {
            continue;
        }
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Title normalization: removes "(Remastered 2011)"-style bracket suffixes (but keeps
/// remix/live/acoustic variants), "- 2011 Remaster" suffixes and "feat. X" parts.
pub fn normalize_title(s: &str) -> String {
    let no_brackets = BRACKETS.replace_all(s, |c: &regex::Captures| {
        if VARIANT.is_match(&c[0]) { c[0].to_string() } else { String::new() }
    });
    let t = REMASTER_SUFFIX.replace(&no_brackets, "");
    let t = FEAT.replace(&t, "");
    normalize_text(&t)
}

/// First/primary artist, normalized ("A feat. B", "A & B", "A, B" -> "a").
pub fn primary_artist(s: &str) -> String {
    let s = BRACKETS.replace_all(s, "");
    for part in ARTIST_SPLIT.split(&s) {
        let n = normalize_text(part);
        if !n.is_empty() {
            return n;
        }
    }
    normalize_text(&s)
}

/// SHARED (download): duplicate detection. Match by ISRC first, then normalized
/// (case/punctuation/"feat." insensitive) title + primary artist.
pub fn find_duplicate(
    db: &Db,
    title: &str,
    artist: &str,
    isrc: Option<&str>,
) -> AppResult<Option<TrackId>> {
    db.with(|c| {
        if let Some(i) = isrc.map(str::trim).filter(|i| !i.is_empty()) {
            let hit: Option<TrackId> = c
                .query_row(
                    "SELECT id FROM tracks WHERE isrc = ?1 COLLATE NOCASE LIMIT 1",
                    [i],
                    |r| r.get(0),
                )
                .ok();
            if hit.is_some() {
                return Ok(hit);
            }
        }
        let nt = normalize_title(title);
        if nt.is_empty() {
            return Ok(None);
        }
        let na = primary_artist(artist);
        let mut st = c.prepare_cached("SELECT id, title, artist FROM tracks")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let (id, t, a): (TrackId, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if normalize_title(&t) == nt && primary_artist(&a) == na {
                return Ok(Some(id));
            }
        }
        Ok(None)
    })
}

// ───────────────────────── listing ─────────────────────────

pub(crate) fn sort_sql(s: TrackSort) -> &'static str {
    match s {
        TrackSort::AddedDesc => "t.added_at DESC, t.id DESC",
        TrackSort::AddedAsc => "t.added_at ASC, t.id ASC",
        TrackSort::Title => "t.title COLLATE NOCASE ASC, t.id ASC",
        TrackSort::Artist => "t.artist COLLATE NOCASE ASC, t.album COLLATE NOCASE ASC, t.track_no ASC, t.title COLLATE NOCASE ASC",
        TrackSort::Album => "t.album COLLATE NOCASE ASC, t.track_no ASC, t.title COLLATE NOCASE ASC",
        TrackSort::Duration => "t.duration_ms DESC, t.id ASC",
        TrackSort::PlayCount => "t.play_count DESC, t.id ASC",
        TrackSort::LastPlayed => "(t.last_played IS NULL) ASC, t.last_played DESC, t.id ASC",
    }
}

pub(crate) fn like_escape(s: &str) -> String {
    let mut o = String::from("%");
    for ch in s.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            o.push('\\');
        }
        o.push(ch);
    }
    o.push('%');
    o
}

pub fn list(db: &Db, q: &TrackQuery) -> AppResult<Vec<Track>> {
    let mut wh: Vec<String> = Vec::new();
    let mut ps: Vec<Value> = Vec::new();
    if let Some(s) = &q.search {
        for tok in s.split_whitespace() {
            wh.push(
                "(t.title LIKE ? ESCAPE '\\' OR t.artist LIKE ? ESCAPE '\\' OR t.album LIKE ? ESCAPE '\\' \
                 OR t.genre LIKE ? ESCAPE '\\' OR t.album_artist LIKE ? ESCAPE '\\')"
                    .into(),
            );
            for _ in 0..5 {
                ps.push(Value::Text(like_escape(tok)));
            }
        }
    }
    if let Some(a) = &q.artist {
        wh.push("(t.artist = ? COLLATE NOCASE OR t.album_artist = ? COLLATE NOCASE)".into());
        ps.push(Value::Text(a.clone()));
        ps.push(Value::Text(a.clone()));
    }
    if let Some(a) = &q.album {
        wh.push("t.album = ? COLLATE NOCASE".into());
        ps.push(Value::Text(a.clone()));
    }
    if q.favorites_only {
        wh.push("t.favorite = 1".into());
    }
    let mut sql = format!("SELECT {COLS} FROM tracks t");
    if !wh.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&wh.join(" AND "));
    }
    sql.push_str(" ORDER BY ");
    sql.push_str(sort_sql(q.sort));
    if q.limit.is_some() || q.offset.is_some() {
        sql.push_str(" LIMIT ? OFFSET ?");
        ps.push(Value::Integer(q.limit.map(|l| l as i64).unwrap_or(-1)));
        ps.push(Value::Integer(q.offset.unwrap_or(0) as i64));
    }
    db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let rows = st.query_map(params_from_iter(ps.iter()), row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

// ───────────────────────── update / delete ─────────────────────────

fn opt(s: &Option<String>) -> Option<Option<String>> {
    s.as_ref().map(|v| {
        let v = v.trim();
        if v.is_empty() { None } else { Some(v.to_string()) }
    })
}

/// Apply a patch to the database only. Empty strings clear optional fields.
pub fn update(db: &Db, id: TrackId, p: &TrackPatch) -> AppResult<Track> {
    db.with(|c| {
        get_conn(c, id)?;
        let mut sets: Vec<&str> = Vec::new();
        let mut ps: Vec<Value> = Vec::new();
        let mut text = |col: &'static str, v: Option<Option<String>>, required: bool| {
            if let Some(v) = v {
                if required && v.is_none() {
                    return;
                }
                sets.push(col);
                ps.push(v.map(Value::Text).unwrap_or(Value::Null));
            }
        };
        text("title = ?", opt(&p.title), true);
        text("artist = ?", opt(&p.artist), true);
        text("album = ?", opt(&p.album), false);
        text("album_artist = ?", opt(&p.album_artist), false);
        text("genre = ?", opt(&p.genre), false);
        if let Some(y) = p.year {
            sets.push("year = ?");
            ps.push(if y <= 0 { Value::Null } else { Value::Integer(y as i64) });
        }
        if let Some(n) = p.track_no {
            sets.push("track_no = ?");
            ps.push(if n == 0 { Value::Null } else { Value::Integer(n as i64) });
        }
        if !sets.is_empty() {
            ps.push(Value::Integer(id));
            c.execute(
                &format!("UPDATE tracks SET {} WHERE id = ?", sets.join(", ")),
                params_from_iter(ps.iter()),
            )?;
        }
        get_conn(c, id)
    })
}

/// A track found by the folder scan. Its audio files are NEVER modified (no tag writes, no
/// embedded covers, no renames); edits live in the database only.
pub fn is_local(t: &Track) -> bool {
    t.source.as_deref() == Some("local")
}

/// An edit made by the user in the UI. Database only for local tracks (flagged `user_edited` so
/// rescans keep the values); for other tracks the caller still writes the file tags.
pub fn update_user(db: &Db, id: TrackId, p: &TrackPatch) -> AppResult<Track> {
    let t = update(db, id, p)?;
    if is_local(&t) {
        db.with(|c| {
            c.execute("UPDATE tracks SET user_edited = 1 WHERE id = ?1", [id])?;
            Ok(())
        })?;
    }
    Ok(t)
}

fn lofty_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Other(format!("tag error: {e}"))
}

fn with_tag(path: &Path, f: impl FnOnce(&mut lofty::tag::Tag)) -> AppResult<()> {
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    let mut tf = lofty::read_from_path(path).map_err(lofty_err)?;
    if tf.primary_tag_mut().is_none() {
        let tt = tf.primary_tag_type();
        tf.insert_tag(lofty::tag::Tag::new(tt));
    }
    let tag = tf.primary_tag_mut().ok_or_else(|| AppError::Other("no tag".into()))?;
    f(tag);
    tf.save_to_path(path, WriteOptions::default()).map_err(lofty_err)
}

/// Rewrite the file's tags from the track row (blocking; failure is non-fatal for callers).
pub fn write_tags(t: &Track) -> AppResult<()> {
    use lofty::prelude::*;
    use lofty::tag::ItemKey;
    with_tag(Path::new(&t.path), |tag| {
        tag.set_title(t.title.clone());
        tag.set_artist(t.artist.clone());
        match &t.album {
            Some(a) => tag.set_album(a.clone()),
            None => tag.remove_album(),
        }
        match &t.genre {
            Some(g) => tag.set_genre(g.clone()),
            None => tag.remove_genre(),
        }
        match t.track_no {
            Some(n) => tag.set_track(n),
            None => tag.remove_track(),
        }
        match &t.album_artist {
            Some(a) => {
                tag.insert_text(ItemKey::AlbumArtist, a.clone());
            }
            None => tag.remove_key(ItemKey::AlbumArtist),
        }
        match t.year {
            Some(y) => {
                tag.insert_text(ItemKey::Year, y.to_string());
            }
            None => tag.remove_key(ItemKey::Year),
        }
    })
}

fn cover_in_use(c: &Connection, cover: &str) -> bool {
    let n: i64 = c
        .query_row(
            "SELECT (SELECT COUNT(*) FROM tracks WHERE cover_path = ?1) + (SELECT COUNT(*) FROM playlists WHERE cover_path = ?1)",
            [cover],
            |r| r.get(0),
        )
        .unwrap_or(1);
    n > 0
}

pub(crate) fn cleanup_cover(db: &Db, cover: &str, covers_dir: &Path) {
    let p = Path::new(cover);
    if p.parent().map(|d| d == covers_dir).unwrap_or(false)
        && db.with(|c| Ok(!cover_in_use(c, cover))).unwrap_or(false)
    {
        let _ = std::fs::remove_file(p);
    }
}

/// Delete rows (cascades playlist entries/plays/lyrics), optionally the files, and
/// covers no longer referenced. Returns ids actually removed.
/// Removes tracks from the library (and optionally their files).
/// Returns `(removed_ids, files_that_could_not_be_deleted)`.
pub fn delete(db: &Db, ids: &[TrackId], delete_files: bool, covers_dir: &Path) -> AppResult<(Vec<TrackId>, Vec<String>)> {
    let found = get_many(db, ids)?;
    // Every file of each track (the primary included), read before the rows go away.
    let mut file_paths: Vec<String> = Vec::new();
    if delete_files {
        for t in &found {
            let mut ps: Vec<String> = db.with(|c| {
                let mut st = c.prepare("SELECT path FROM track_files WHERE track_id = ?1")?;
                let r = st.query_map([t.id], |r| r.get::<_, String>(0))?;
                Ok(r.collect::<Result<Vec<_>, _>>()?)
            })?;
            if !ps.iter().any(|p| p.eq_ignore_ascii_case(&t.path)) {
                ps.push(t.path.clone());
            }
            file_paths.extend(ps);
        }
    }
    db.tx(|tx| {
        for t in &found {
            tx.execute("DELETE FROM tracks WHERE id = ?1", [t.id])?;
        }
        Ok(())
    })?;
    let mut failed = Vec::new();
    for p in &file_paths {
        if let Err(e) = remove_file_retry(Path::new(p)) {
            log::warn!("could not delete {p}: {e}");
            failed.push(p.clone());
        }
    }
    for t in &found {
        if let Some(cv) = &t.cover_path {
            cleanup_cover(db, cv, covers_dir);
        }
    }
    Ok((found.into_iter().map(|t| t.id).collect(), failed))
}

/// On Windows a file can be briefly locked (e.g. the audio thread is still releasing its
/// decoder, or an antivirus scan). Retry for ~2 s; a missing file counts as success.
fn remove_file_retry(path: &Path) -> std::io::Result<()> {
    let mut last = None;
    for attempt in 0..10 {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(std::time::Duration::from_millis(100 + attempt * 25));
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("unknown error")))
}

pub fn set_favorite(db: &Db, id: TrackId, fav: bool) -> AppResult<()> {
    db.with(|c| {
        c.execute("UPDATE tracks SET favorite = ?1 WHERE id = ?2", params![fav as i64, id])?;
        Ok(())
    })
}

// ───────────────────────── artists / albums ─────────────────────────

fn most_common(covers: &HashMap<String, u32>) -> Option<String> {
    covers
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(k, _)| k.clone())
}

pub fn artists(db: &Db) -> AppResult<Vec<ArtistSummary>> {
    struct Acc {
        name: String,
        n: u32,
        plays: u32,
        covers: HashMap<String, u32>,
    }
    let mut m: HashMap<String, Acc> = HashMap::new();
    db.with(|c| {
        let mut st = c.prepare("SELECT artist, cover_path, play_count FROM tracks")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            let cover: Option<String> = r.get(1)?;
            let plays: i64 = r.get(2)?;
            let a = m.entry(name.to_lowercase()).or_insert_with(|| Acc {
                name: name.clone(),
                n: 0,
                plays: 0,
                covers: HashMap::new(),
            });
            a.n += 1;
            a.plays += plays.max(0) as u32;
            if let Some(cv) = cover {
                *a.covers.entry(cv).or_default() += 1;
            }
        }
        Ok(())
    })?;
    let mut v: Vec<ArtistSummary> = m
        .into_values()
        .map(|a| ArtistSummary {
            cover_path: most_common(&a.covers),
            name: a.name,
            track_count: a.n,
            total_plays: a.plays,
        })
        .collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    Ok(v)
}

pub fn albums(db: &Db, artist: Option<&str>) -> AppResult<Vec<AlbumSummary>> {
    struct Acc {
        name: String,
        artist: String,
        year: Option<i32>,
        n: u32,
        covers: HashMap<String, u32>,
    }
    let mut m: HashMap<(String, String), Acc> = HashMap::new();
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT album, COALESCE(NULLIF(album_artist,''), artist), year, cover_path, artist, album_artist
             FROM tracks WHERE album IS NOT NULL AND album <> ''",
        )?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            let aa: String = r.get(1)?;
            let year: Option<i32> = r.get(2)?;
            let cover: Option<String> = r.get(3)?;
            let tr_artist: String = r.get(4)?;
            let alb_artist: Option<String> = r.get(5)?;
            if let Some(f) = artist {
                let f = f.to_lowercase();
                if tr_artist.to_lowercase() != f
                    && alb_artist.as_deref().map(|x| x.to_lowercase()) != Some(f)
                {
                    continue;
                }
            }
            let a = m.entry((name.to_lowercase(), aa.to_lowercase())).or_insert_with(|| Acc {
                name: name.clone(),
                artist: aa.clone(),
                year: None,
                n: 0,
                covers: HashMap::new(),
            });
            a.n += 1;
            if a.year.is_none() {
                a.year = year;
            }
            if let Some(cv) = cover {
                *a.covers.entry(cv).or_default() += 1;
            }
        }
        Ok(())
    })?;
    let mut v: Vec<AlbumSummary> = m
        .into_values()
        .map(|a| AlbumSummary {
            cover_path: most_common(&a.covers),
            name: a.name,
            artist: a.artist,
            year: a.year,
            track_count: a.n,
        })
        .collect();
    v.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then(a.year.cmp(&b.year))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(v)
}

// ───────────────────────── covers / missing ─────────────────────────

/// Decode any image, center-crop to a square, cap at 1000px, encode JPEG q90.
pub fn make_square_jpeg(bytes: &[u8]) -> AppResult<Vec<u8>> {
    use image::imageops::FilterType;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| AppError::Invalid("bad image".into()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| AppError::Invalid(format!("bad image: {e}")))?;
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let cropped = img.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    let cropped = if side > 1000 { cropped.resize_exact(1000, 1000, FilterType::Lanczos3) } else { cropped };
    let rgb = cropped.to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&rgb)
        .map_err(|e| AppError::Other(format!("jpeg encode: {e}")))?;
    Ok(out)
}

/// Minimal standard-alphabet base64 decoder (whitespace and padding tolerant).
pub fn decode_base64(s: &str) -> AppResult<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\r' | b'\n' | b'\t' => continue,
            _ => return Err(AppError::Invalid("bad base64 image data".into())),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    if out.is_empty() {
        return Err(AppError::Invalid("empty image data".into()));
    }
    Ok(out)
}

/// Short stable hex hash of some bytes (FNV-1a 64), used in cover file names.
pub fn short_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (h >> 16) as u32 ^ h as u32)
}

/// Load image bytes from a local path, http(s) URL or data:image URL.
pub async fn load_image_source(source: &str) -> AppResult<Vec<u8>> {
    use crate::download::{is_public_http_url, read_limited, MAX_IMAGE_BYTES};
    if let Some(rest) = source.strip_prefix("data:") {
        let (meta, data) = rest.split_once(',').ok_or_else(|| AppError::Invalid("bad data URL".into()))?;
        if !meta.starts_with("image/") || !meta.contains("base64") || data.len() > MAX_IMAGE_BYTES * 4 / 3 + 16 {
            return Err(AppError::Invalid("data URL is not a base64 image".into()));
        }
        return decode_base64(data);
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        if !is_public_http_url(source) {
            return Err(AppError::Invalid("that address is not allowed".into()));
        }
        let client = reqwest::Client::builder()
            .user_agent("Foxtrot/0.1 (local music player)")
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::custom(|a| {
                if a.previous().len() < 5 && is_public_http_url(a.url().as_str()) {
                    a.follow()
                } else {
                    a.stop()
                }
            }))
            .build()?;
        let resp = client.get(source).send().await?.error_for_status()?;
        read_limited(resp, MAX_IMAGE_BYTES).await
    } else {
        let p = source.strip_prefix("file://").unwrap_or(source).to_string();
        tokio::task::spawn_blocking(move || {
            use std::io::Read;
            let f = std::fs::File::open(&p).map_err(|_| AppError::Invalid("could not read that image file".into()))?;
            let mut buf = Vec::new();
            f.take(MAX_IMAGE_BYTES as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|_| AppError::Invalid("could not read that image file".into()))?;
            if buf.len() > MAX_IMAGE_BYTES {
                return Err(AppError::Invalid("image file too large".into()));
            }
            Ok(buf)
        })
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
    }
}

/// Process + store a cover for `id` (blocking part): writes the JPEG into covers_dir,
/// embeds in the file (best effort), updates the DB, and removes the old cover if unused.
pub fn apply_cover(db: &Db, covers_dir: &Path, id: TrackId, raw: &[u8]) -> AppResult<Track> {
    let jpeg = make_square_jpeg(raw)?;
    let old = get(db, id)?;
    std::fs::create_dir_all(covers_dir)?;
    let path: PathBuf = covers_dir.join(format!("t{id}-{}.jpg", now_ms()));
    std::fs::write(&path, &jpeg)?;
    let path_s = path.to_string_lossy().into_owned();
    db.with(|c| {
        c.execute("UPDATE tracks SET cover_path = ?1 WHERE id = ?2", params![path_s, id])?;
        Ok(())
    })?;
    // Files found by the folder scan are never modified: their cover lives in the app only.
    if !is_local(&old) {
        if let Err(e) = embed_cover(Path::new(&old.path), &jpeg) {
            log::warn!("embed cover failed for {}: {e}", old.path);
        }
    }
    if let Some(oc) = &old.cover_path {
        if oc != &path_s {
            cleanup_cover(db, oc, covers_dir);
        }
    }
    get(db, id)
}

/// Store (or clear, with None) the remote cover URL. Only https URLs are kept.
pub fn set_cover_url(db: &Db, id: TrackId, url: Option<&str>) -> AppResult<Track> {
    let url = url.filter(|u| u.starts_with("https://"));
    db.with(|c| {
        c.execute("UPDATE tracks SET cover_url = ?1 WHERE id = ?2", params![url, id])?;
        Ok(())
    })?;
    get(db, id)
}

const UA: &str = "Foxtrot/0.1 (local music player)";

/// YouTube thumbnail URL for a watch / youtu.be / music.youtube.com / shorts link.
pub fn youtube_thumbnail(source_url: &str) -> Option<String> {
    let u = url::Url::parse(source_url.trim()).ok()?;
    let host = u.host_str()?.to_ascii_lowercase();
    let id = if host == "youtu.be" {
        u.path_segments()?.next().map(str::to_string)
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        let v = u.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.into_owned());
        v.or_else(|| {
            let mut seg = u.path_segments()?;
            match seg.next()? {
                "shorts" | "embed" | "live" => seg.next().map(str::to_string),
                _ => None,
            }
        })
    } else {
        None
    }?;
    let ok = !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

fn strip_noise(s: &str) -> String {
    FEAT.replace(&BRACKETS.replace_all(s, ""), "").trim().to_string()
}

/// Pick the best Deezer search hit (pure). Returns its https `cover_xl` URL.
pub fn pick_deezer_cover(json: &serde_json::Value, title: &str, artist: &str, duration_ms: u64) -> Option<String> {
    let want_t = normalize_text(&strip_noise(title));
    let want_a = normalize_text(artist);
    let mut best: Option<(f64, String)> = None;
    for it in json.get("data")?.as_array()? {
        let cover = it
            .pointer("/album/cover_xl")
            .or_else(|| it.pointer("/album/cover_big"))
            .and_then(|v| v.as_str())
            .filter(|c| c.starts_with("https://"));
        let Some(cover) = cover else { continue };
        let t = normalize_text(&strip_noise(it.get("title").and_then(|v| v.as_str()).unwrap_or("")));
        let a = normalize_text(it.pointer("/artist/name").and_then(|v| v.as_str()).unwrap_or(""));
        let ts = strsim::jaro_winkler(&want_t, &t);
        let as_ = if !a.is_empty() && (a.contains(&want_a) || want_a.contains(&a)) {
            1.0
        } else {
            strsim::jaro_winkler(&want_a, &a)
        };
        if ts < 0.88 || as_ < 0.8 {
            continue;
        }
        if duration_ms > 0 {
            let d = it.get("duration").and_then(|v| v.as_i64()).unwrap_or(0) * 1000;
            if d > 0 && (d - duration_ms as i64).abs() > 5000 {
                continue;
            }
        }
        let score = ts + as_;
        if best.as_ref().map_or(true, |(b, _)| score > *b) {
            best = Some((score, cover.to_string()));
        }
    }
    best.map(|(_, c)| c)
}

async fn deezer_cover(t: &Track) -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;
    let clean_t = strip_noise(&t.title);
    let first_artist = t.artist.split([',', ';', '&']).next().unwrap_or(&t.artist).trim().to_string();
    let queries = [
        format!("artist:\"{first_artist}\" track:\"{clean_t}\""),
        format!("{first_artist} {clean_t}"),
    ];
    for q in queries {
        let resp = client
            .get("https://api.deezer.com/search")
            .query(&[("q", q.as_str()), ("limit", "10")])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let v: serde_json::Value = resp.json().await.ok()?;
        if let Some(c) = pick_deezer_cover(&v, &t.title, &first_artist, t.duration_ms) {
            return Some(c);
        }
    }
    None
}

/// SHARED (presence): remote https cover for a track, looked up lazily and cached in the DB.
/// Empty string in the DB means "looked up, nothing found". Network errors are not cached.
pub async fn ensure_cover_url(db: &Db, t: &Track) -> Option<String> {
    // Re-read: the snapshot may be stale.
    let cur = get(db, t.id).ok().and_then(|c| c.cover_url).or_else(|| t.cover_url.clone());
    match cur {
        Some(u) if u.is_empty() => return None,
        Some(u) => return Some(u),
        None => {}
    }
    let found = match deezer_cover(t).await {
        Some(c) => Some(c),
        None => t.source_url.as_deref().and_then(youtube_thumbnail),
    };
    let store = found.clone().unwrap_or_default();
    let id = t.id;
    let _ = db.with(|c| {
        c.execute("UPDATE tracks SET cover_url = ?1 WHERE id = ?2 AND cover_url IS NULL", params![store, id])?;
        Ok(())
    });
    found
}

pub fn embed_cover(file: &Path, jpeg: &[u8]) -> AppResult<()> {
    use lofty::picture::{MimeType, Picture, PictureType};
    let pic = Picture::unchecked(jpeg.to_vec())
        .pic_type(PictureType::CoverFront)
        .mime_type(MimeType::Jpeg)
        .build();
    with_tag(file, |tag| {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(pic);
    })
}

/// Tracks whose files are ALL gone from disk. A track that only lost its primary file keeps
/// playing from an alternate copy (promoted here).
pub fn find_missing(db: &Db) -> AppResult<Vec<TrackId>> {
    crate::library::scan::group::find_missing(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nt(title: &str, artist: &str, path: &str, isrc: Option<&str>) -> NewTrack {
        NewTrack {
            title: title.into(),
            artist: artist.into(),
            path: path.into(),
            isrc: isrc.map(Into::into),
            format: "opus".into(),
            ..Default::default()
        }
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize_title("Song (Remastered 2011)"), "song");
        assert_eq!(normalize_title("Song - 2011 Remaster"), "song");
        assert_eq!(normalize_title("Song feat. Someone"), "song");
        assert_eq!(normalize_title("Sóng!"), "song");
        assert_eq!(normalize_title("Song (Live)"), "song live");
        assert_eq!(primary_artist("Artist feat. Other"), "artist");
        assert_eq!(primary_artist("A & B"), "a");
    }

    #[test]
    fn duplicates() {
        let db = Db::open_in_memory().unwrap();
        let id = insert(&db, &nt("Hello (Remastered 2011)", "Adele ft. X", "a.opus", Some("GB123"))).unwrap();
        assert_eq!(find_duplicate(&db, "hello", "ADELE", None).unwrap(), Some(id));
        assert_eq!(find_duplicate(&db, "Other", "Adele", Some("gb123")).unwrap(), Some(id));
        assert_eq!(find_duplicate(&db, "Hello (Live)", "Adele", None).unwrap(), None);
        assert_eq!(find_duplicate(&db, "Hello", "Someone", None).unwrap(), None);
    }

    #[test]
    fn search_and_order() {
        let db = Db::open_in_memory().unwrap();
        let a = insert(&db, &nt("Alpha", "Foo", "1", None)).unwrap();
        let b = insert(&db, &nt("Beta", "Bar", "2", None)).unwrap();
        let q = TrackQuery { search: Some("foo alp".into()), ..Default::default() };
        assert_eq!(list(&db, &q).unwrap().len(), 1);
        let got = get_many(&db, &[b, 999, a]).unwrap();
        assert_eq!(got.iter().map(|t| t.id).collect::<Vec<_>>(), vec![b, a]);
    }

    #[test]
    fn youtube_ids_to_thumbnail() {
        let want = Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg".to_string());
        assert_eq!(youtube_thumbnail("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=5s"), want);
        assert_eq!(youtube_thumbnail("https://youtu.be/dQw4w9WgXcQ?si=x"), want);
        assert_eq!(youtube_thumbnail("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RD"), want);
        assert_eq!(youtube_thumbnail("https://soundcloud.com/a/b"), None);
        assert_eq!(youtube_thumbnail("not a url"), None);
    }

    #[test]
    fn deezer_best_match() {
        let j = serde_json::json!({"data": [
            {"title": "Get Lucky (Radio Edit)", "duration": 248, "artist": {"name": "Daft Punk"}, "album": {"cover_xl": "https://x/radio.jpg"}},
            {"title": "Get Lucky", "duration": 369, "artist": {"name": "Daft Punk"}, "album": {"cover_xl": "https://x/album.jpg"}},
            {"title": "Get Lucky", "duration": 369, "artist": {"name": "Someone Else"}, "album": {"cover_xl": "https://x/other.jpg"}},
        ]});
        assert_eq!(pick_deezer_cover(&j, "Get Lucky", "Daft Punk", 370_000).as_deref(), Some("https://x/album.jpg"));
        assert_eq!(pick_deezer_cover(&j, "Get Lucky", "Daft Punk", 100_000), None);
        assert_eq!(pick_deezer_cover(&j, "Nothing Alike", "Daft Punk", 0), None);
    }

    #[test]
    fn cover_url_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        let id = insert(&db, &NewTrack { title: "T".into(), artist: "A".into(), path: "p".into(), format: "mp3".into(), cover_url: Some("https://c/1.jpg".into()), ..Default::default() }).unwrap();
        assert_eq!(get(&db, id).unwrap().cover_url.as_deref(), Some("https://c/1.jpg"));
        assert_eq!(set_cover_url(&db, id, Some("http://insecure/x.jpg")).unwrap().cover_url, None);
    }

    fn tiny_wav() -> Vec<u8> {
        let data = vec![128u8; 8000];
        let mut v = b"RIFF".to_vec();
        v.extend((36 + data.len() as u32).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend([1, 0, 1, 0]); // PCM, mono
        v.extend(8000u32.to_le_bytes());
        v.extend(8000u32.to_le_bytes());
        v.extend([1, 0, 8, 0]);
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    #[test]
    fn local_tracks_are_never_written_to() {
        let dir = std::env::temp_dir().join(format!("foxtrot-ro-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let covers = dir.join("covers");
        let png = {
            let img = image::RgbImage::from_pixel(8, 8, image::Rgb([200, 30, 30]));
            let mut out = Vec::new();
            img.write_with_encoder(image::codecs::png::PngEncoder::new(&mut out)).unwrap();
            out
        };
        let db = Db::open_in_memory().unwrap();
        let mk = |name: &str, source: &str| {
            let p = dir.join(name);
            std::fs::write(&p, tiny_wav()).unwrap();
            let id = insert(&db, &NewTrack { title: "T".into(), artist: "A".into(), path: p.to_string_lossy().into_owned(), source: Some(source.into()), format: "wav".into(), ..Default::default() }).unwrap();
            (id, p)
        };
        let (local, lp) = mk("local.wav", "local");
        let before = std::fs::read(&lp).unwrap();
        let patch = TrackPatch { title: Some("New".into()), album: Some("Alb".into()), ..Default::default() };
        let t = update_user(&db, local, &patch).unwrap();
        assert_eq!(t.title, "New");
        assert!(db.with(|c| Ok(c.query_row("SELECT user_edited FROM tracks WHERE id = ?1", [local], |r| r.get::<_, i64>(0))?)).unwrap() == 1);
        let t = apply_cover(&db, &covers, local, &png).unwrap();
        assert!(t.cover_path.is_some());
        assert_eq!(std::fs::read(&lp).unwrap(), before, "a scanned file must stay byte-identical");
        // sanity: the same cover call does change a downloaded track's file
        let (dl, dp) = mk("dl.wav", "youtube");
        let dl_before = std::fs::read(&dp).unwrap();
        apply_cover(&db, &covers, dl, &png).unwrap();
        assert_ne!(std::fs::read(&dp).unwrap(), dl_before);
        // deleting with files removes every copy, but only when asked
        let (t2, p2) = mk("two.wav", "local");
        let extra = dir.join("two-copy.flac");
        std::fs::write(&extra, b"x").unwrap();
        db.with(|c| {
            c.execute("INSERT INTO track_files (track_id, path, format, added_at) VALUES (?1, ?2, 'flac', 1)", params![t2, extra.to_string_lossy()])?;
            Ok(())
        })
        .unwrap();
        delete(&db, &[t2], false, &covers).unwrap();
        assert!(p2.exists() && extra.exists());
        let (t3, p3) = mk("three.wav", "local");
        let extra3 = dir.join("three-copy.flac");
        std::fs::write(&extra3, b"x").unwrap();
        db.with(|c| {
            c.execute("INSERT INTO track_files (track_id, path, format, added_at) VALUES (?1, ?2, 'flac', 1)", params![t3, extra3.to_string_lossy()])?;
            Ok(())
        })
        .unwrap();
        let (gone, failed) = delete(&db, &[t3], true, &covers).unwrap();
        assert_eq!((gone.len(), failed.len()), (1, 0));
        assert!(!p3.exists() && !extra3.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
