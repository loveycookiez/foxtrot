//! Playlists: CRUD, ordering, smart playlists, M3U import/export, default seeding.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, Transaction};

use super::{smart, tracks};
use crate::db::{kv_get, kv_set, Db};
use crate::error::{now_ms, AppError, AppResult};
use crate::models::*;

const PL_COLS: &str = "id, name, description, cover_path, smart_rules, pinned, position, created_at, updated_at";

struct RawPlaylist {
    id: PlaylistId,
    name: String,
    description: Option<String>,
    cover_path: Option<String>,
    rules: Option<SmartRules>,
    pinned: bool,
    position: i64,
    created_at: i64,
    updated_at: i64,
}

fn raw_row(r: &rusqlite::Row) -> rusqlite::Result<RawPlaylist> {
    let rules: Option<String> = r.get(4)?;
    Ok(RawPlaylist {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        cover_path: r.get(3)?,
        rules: rules.and_then(|s| serde_json::from_str(&s).ok()),
        pinned: r.get::<_, i64>(5)? != 0,
        position: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

fn finish(db: &Db, raw: RawPlaylist) -> AppResult<Playlist> {
    let (track_count, duration_ms) = match &raw.rules {
        Some(rules) => {
            let ts = smart::evaluate(db, rules).unwrap_or_default();
            (ts.len() as u32, ts.iter().map(|t| t.duration_ms).sum())
        }
        None => db.with(|c| {
            let (n, d): (i64, i64) = c.query_row(
                "SELECT COUNT(*), COALESCE(SUM(t.duration_ms), 0) FROM playlist_tracks pt
                 JOIN tracks t ON t.id = pt.track_id WHERE pt.playlist_id = ?1",
                [raw.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok((n as u32, d as u64))
        })?,
    };
    Ok(Playlist {
        id: raw.id,
        name: raw.name,
        description: raw.description,
        cover_path: raw.cover_path,
        smart_rules: raw.rules,
        track_count,
        duration_ms,
        pinned: raw.pinned,
        position: raw.position,
        created_at: raw.created_at,
        updated_at: raw.updated_at,
    })
}

fn get_raw(c: &Connection, id: PlaylistId) -> AppResult<RawPlaylist> {
    c.query_row(&format!("SELECT {PL_COLS} FROM playlists WHERE id = ?1"), [id], raw_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("playlist {id}")),
            e => e.into(),
        })
}

pub fn get_playlist(db: &Db, id: PlaylistId) -> AppResult<Playlist> {
    let raw = db.with(|c| get_raw(c, id))?;
    finish(db, raw)
}

/// Seed the default smart playlists once (kv `seeded`).
pub fn seed_defaults(db: &Db) -> AppResult<()> {
    if kv_get::<bool>(db, "seeded")?.unwrap_or(false) {
        return Ok(());
    }
    let r = |field: &str, op: &str, v: serde_json::Value| SmartRule { field: field.into(), op: op.into(), value: v };
    let defs: Vec<(&str, SmartRules)> = vec![
        (
            "Most Played",
            SmartRules {
                match_all: true,
                rules: vec![r("playCount", "gt", 0.into())],
                sort: TrackSort::PlayCount,
                limit: Some(50),
            },
        ),
        (
            "Recently Added",
            SmartRules {
                match_all: true,
                rules: vec![r("addedDaysAgo", "lt", 30.into())],
                sort: TrackSort::AddedDesc,
                limit: None,
            },
        ),
        (
            "Favorites",
            SmartRules {
                match_all: true,
                rules: vec![r("favorite", "is", true.into())],
                sort: TrackSort::AddedDesc,
                limit: None,
            },
        ),
        (
            "Never Played",
            SmartRules {
                match_all: true,
                rules: vec![r("playCount", "is", 0.into())],
                sort: TrackSort::AddedDesc,
                limit: None,
            },
        ),
    ];
    for (name, rules) in defs {
        create(db, name, None, Some(&rules))?;
    }
    kv_set(db, "seeded", &true)
}

/// Ordered by pinned desc, position asc. Seeds defaults on first call.
pub fn list(db: &Db) -> AppResult<Vec<Playlist>> {
    seed_defaults(db)?;
    let raws: Vec<RawPlaylist> = db.with(|c| {
        let mut st = c.prepare(&format!("SELECT {PL_COLS} FROM playlists ORDER BY pinned DESC, position ASC, id ASC"))?;
        let rows = st.query_map([], raw_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })?;
    raws.into_iter().map(|r| finish(db, r)).collect()
}

pub fn tracks_of(db: &Db, id: PlaylistId) -> AppResult<Vec<Track>> {
    let raw = db.with(|c| get_raw(c, id))?;
    if let Some(rules) = &raw.rules {
        return smart::evaluate(db, rules);
    }
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT {} FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1 ORDER BY pt.position ASC",
            tracks::COLS
        ))?;
        let rows = st.query_map([id], tracks::row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

pub fn get(db: &Db, id: PlaylistId) -> AppResult<PlaylistDetail> {
    let playlist = get_playlist(db, id)?;
    let tracks = tracks_of(db, id)?;
    Ok(PlaylistDetail { playlist, tracks })
}

pub fn create(db: &Db, name: &str, description: Option<&str>, rules: Option<&SmartRules>) -> AppResult<Playlist> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Invalid("playlist name is empty".into()));
    }
    let rules_json = match rules {
        Some(r) => {
            smart::build_sql(r, 0)?; // validate fields/ops early
            Some(serde_json::to_string(r)?)
        }
        None => None,
    };
    let now = now_ms();
    let id = db.with(|c| {
        let pos: i64 = c.query_row("SELECT COALESCE(MAX(position), -1) + 1 FROM playlists", [], |r| r.get(0))?;
        c.execute(
            "INSERT INTO playlists (name, description, smart_rules, pinned, position, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?5)",
            params![name, description, rules_json, pos, now],
        )?;
        Ok(c.last_insert_rowid())
    })?;
    get_playlist(db, id)
}

pub fn update(db: &Db, id: PlaylistId, p: &PlaylistPatch) -> AppResult<Playlist> {
    db.with(|c| {
        get_raw(c, id)?;
        let now = now_ms();
        if let Some(n) = &p.name {
            if !n.trim().is_empty() {
                c.execute("UPDATE playlists SET name = ?1 WHERE id = ?2", params![n.trim(), id])?;
            }
        }
        if let Some(d) = &p.description {
            let d = if d.trim().is_empty() { None } else { Some(d.as_str()) };
            c.execute("UPDATE playlists SET description = ?1 WHERE id = ?2", params![d, id])?;
        }
        if let Some(cv) = &p.cover_path {
            let cv = if cv.trim().is_empty() { None } else { Some(cv.as_str()) };
            c.execute("UPDATE playlists SET cover_path = ?1 WHERE id = ?2", params![cv, id])?;
        }
        if let Some(r) = &p.smart_rules {
            smart::build_sql(r, 0)?;
            c.execute(
                "UPDATE playlists SET smart_rules = ?1 WHERE id = ?2",
                params![serde_json::to_string(r)?, id],
            )?;
        }
        if let Some(pin) = p.pinned {
            c.execute("UPDATE playlists SET pinned = ?1 WHERE id = ?2", params![pin as i64, id])?;
        }
        c.execute("UPDATE playlists SET updated_at = ?1 WHERE id = ?2", params![now, id])?;
        Ok(())
    })?;
    get_playlist(db, id)
}

pub fn delete(db: &Db, id: PlaylistId) -> AppResult<()> {
    db.with(|c| {
        c.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn duplicate(db: &Db, id: PlaylistId) -> AppResult<Playlist> {
    let src = get_playlist(db, id)?;
    let copy = create(db, &format!("{} (copy)", src.name), src.description.as_deref(), src.smart_rules.as_ref())?;
    if src.smart_rules.is_none() {
        let ids: Vec<TrackId> = db.with(|c| {
            let mut st = c.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
            let rows = st.query_map([id], |r| r.get(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })?;
        add_tracks(db, copy.id, &ids)?;
    }
    if src.cover_path.is_some() {
        db.with(|c| {
            c.execute("UPDATE playlists SET cover_path = ?1 WHERE id = ?2", params![src.cover_path, copy.id])?;
            Ok(())
        })?;
    }
    get_playlist(db, copy.id)
}

fn load_entries(tx: &Transaction, pid: PlaylistId) -> AppResult<Vec<(TrackId, i64)>> {
    let mut st = tx.prepare("SELECT track_id, added_at FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
    let rows = st.query_map([pid], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Replace the playlist's entries with `entries`, positions 0..n contiguous.
fn rewrite(tx: &Transaction, pid: PlaylistId, entries: &[(TrackId, i64)]) -> AppResult<()> {
    tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [pid])?;
    let mut st = tx.prepare(
        "INSERT INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (i, (tid, at)) in entries.iter().enumerate() {
        st.execute(params![pid, tid, i as i64, at])?;
    }
    tx.execute("UPDATE playlists SET updated_at = ?1 WHERE id = ?2", params![now_ms(), pid])?;
    Ok(())
}

fn ensure_manual(tx: &Transaction, pid: PlaylistId) -> AppResult<()> {
    let rules: Option<Option<String>> = tx
        .query_row("SELECT smart_rules FROM playlists WHERE id = ?1", [pid], |r| r.get(0))
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })?;
    match rules {
        None => Err(AppError::NotFound(format!("playlist {pid}"))),
        Some(Some(_)) => Err(AppError::Invalid("cannot edit tracks of a smart playlist".into())),
        Some(None) => Ok(()),
    }
}

/// SHARED (download): append tracks to the end of a manual playlist.
pub fn add_tracks(db: &Db, playlist: PlaylistId, ids: &[TrackId]) -> AppResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    db.tx(|tx| {
        ensure_manual(tx, playlist)?;
        let mut pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            [playlist],
            |r| r.get(0),
        )?;
        let now = now_ms();
        for tid in ids {
            // skip ids that no longer exist
            let exists: i64 = tx.query_row("SELECT COUNT(*) FROM tracks WHERE id = ?1", [tid], |r| r.get(0))?;
            if exists == 0 {
                continue;
            }
            tx.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES (?1, ?2, ?3, ?4)",
                params![playlist, tid, pos, now],
            )?;
            pos += 1;
        }
        tx.execute("UPDATE playlists SET updated_at = ?1 WHERE id = ?2", params![now, playlist])?;
        Ok(())
    })
}

pub fn remove_tracks(db: &Db, playlist: PlaylistId, positions: &[usize]) -> AppResult<()> {
    db.tx(|tx| {
        ensure_manual(tx, playlist)?;
        let drop: HashSet<usize> = positions.iter().copied().collect();
        let kept: Vec<_> = load_entries(tx, playlist)?
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !drop.contains(i))
            .map(|(_, e)| e)
            .collect();
        rewrite(tx, playlist, &kept)
    })
}

pub fn move_track(db: &Db, playlist: PlaylistId, from: usize, to: usize) -> AppResult<()> {
    db.tx(|tx| {
        ensure_manual(tx, playlist)?;
        let mut entries = load_entries(tx, playlist)?;
        if from >= entries.len() {
            return Err(AppError::Invalid("position out of range".into()));
        }
        let e = entries.remove(from);
        let to = to.min(entries.len());
        entries.insert(to, e);
        rewrite(tx, playlist, &entries)
    })
}

pub fn reorder(db: &Db, ids: &[PlaylistId]) -> AppResult<()> {
    db.tx(|tx| {
        for (i, id) in ids.iter().enumerate() {
            tx.execute("UPDATE playlists SET position = ?1 WHERE id = ?2", params![i as i64, id])?;
        }
        Ok(())
    })
}

// ───────────────────────── M3U ─────────────────────────

pub fn export_m3u(db: &Db, id: PlaylistId, path: &str) -> AppResult<()> {
    let ts = tracks_of(db, id)?;
    let mut out = String::from("#EXTM3U\n");
    for t in &ts {
        let secs = (t.duration_ms / 1000) as i64;
        let line = format!("{} - {}", t.artist, t.title).replace(['\r', '\n'], " ");
        out.push_str(&format!("#EXTINF:{secs},{line}\n{}\n", t.path));
    }
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "m3u" | "m3u8") {
        return Err(crate::error::AppError::Invalid("playlist export must be an .m3u or .m3u8 file".into()));
    }
    std::fs::write(path, out)?;
    Ok(())
}

struct M3uEntry {
    path: String,
    artist: Option<String>,
    title: Option<String>,
}

fn parse_m3u(text: &str) -> Vec<M3uEntry> {
    let mut out = Vec::new();
    let mut pending: Option<(Option<String>, Option<String>)> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let name = rest.split_once(',').map(|x| x.1).unwrap_or("").trim();
            pending = Some(match name.split_once(" - ") {
                Some((a, t)) => (Some(a.trim().to_string()), Some(t.trim().to_string())),
                None if !name.is_empty() => (None, Some(name.to_string())),
                None => (None, None),
            });
        } else if line.starts_with('#') {
            continue;
        } else {
            let (artist, title) = pending.take().unwrap_or((None, None));
            out.push(M3uEntry { path: line.to_string(), artist, title });
        }
    }
    out
}

fn norm_path(p: &str) -> String {
    p.replace('/', "\\").to_lowercase()
}

pub fn import_m3u(db: &Db, path: &str) -> AppResult<Playlist> {
    if std::fs::metadata(path)?.len() > 10 * 1024 * 1024 {
        return Err(crate::error::AppError::Invalid("playlist file is too large".into()));
    }
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let entries = parse_m3u(&text);
    let base: PathBuf = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();

    // snapshot of library for matching (no lock held while matching)
    let lib: Vec<(TrackId, String, String, String)> = db.with(|c| {
        let mut st = c.prepare("SELECT id, path, title, artist FROM tracks")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })?;
    let by_path: std::collections::HashMap<String, TrackId> =
        lib.iter().map(|(id, p, _, _)| (norm_path(p), *id)).collect();
    let by_name: std::collections::HashMap<(String, String), TrackId> = lib
        .iter()
        .map(|(id, _, t, a)| ((tracks::normalize_title(t), tracks::primary_artist(a)), *id))
        .collect();

    let mut ids = Vec::new();
    for e in &entries {
        let p = Path::new(&e.path);
        let abs = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
        let mut found = by_path
            .get(&norm_path(&abs.to_string_lossy()))
            .or_else(|| by_path.get(&norm_path(&e.path)))
            .copied();
        if found.is_none() {
            let (a, t) = match (&e.artist, &e.title) {
                (Some(a), Some(t)) => (a.clone(), t.clone()),
                _ => {
                    // fall back to "Artist - Title" from the file stem
                    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    match stem.split_once(" - ") {
                        Some((a, t)) => (a.to_string(), t.to_string()),
                        None => (String::new(), stem),
                    }
                }
            };
            let nt = tracks::normalize_title(&t);
            found = by_name.get(&(nt.clone(), tracks::primary_artist(&a))).copied();
            if found.is_none() && a.is_empty() {
                // title-only match
                let hits: Vec<_> = by_name.iter().filter(|((t, _), _)| *t == nt).collect();
                if hits.len() == 1 {
                    found = Some(*hits[0].1);
                }
            }
        }
        if let Some(id) = found {
            ids.push(id);
        }
    }
    let name = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Imported playlist".into());
    let pl = create(db, &name, None, None)?;
    add_tracks(db, pl.id, &ids)?;
    get_playlist(db, pl.id)
}

/// Whether `cover` is a playlist cover file we created in `covers_dir`.
fn is_our_cover(cover: &str, covers_dir: &Path) -> bool {
    let p = Path::new(cover);
    p.parent() == Some(covers_dir)
        && p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("playlist-")).unwrap_or(false)
}

/// Store a cover for the playlist from raw image bytes, or clear it with None.
/// The previous cover file is deleted when it was one of ours and is no longer used.
pub fn set_cover(db: &Db, covers_dir: &Path, id: PlaylistId, raw: Option<&[u8]>) -> AppResult<Playlist> {
    let old = get_playlist(db, id)?.cover_path;
    let new_path = match raw {
        Some(raw) => {
            let jpeg = tracks::make_square_jpeg(raw)?;
            std::fs::create_dir_all(covers_dir)?;
            let p = covers_dir.join(format!("playlist-{id}-{}.jpg", tracks::short_hash(&jpeg)));
            std::fs::write(&p, &jpeg)?;
            Some(p.to_string_lossy().into_owned())
        }
        None => None,
    };
    db.with(|c| {
        c.execute("UPDATE playlists SET cover_path = ?1, updated_at = ?2 WHERE id = ?3", params![new_path, now_ms(), id])?;
        Ok(())
    })?;
    if let Some(oc) = old {
        if new_path.as_deref() != Some(oc.as_str()) && is_our_cover(&oc, covers_dir) {
            tracks::cleanup_cover(db, &oc, covers_dir);
        }
    }
    get_playlist(db, id)
}

#[cfg(test)]
mod tests {
    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 40, 40]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn b64(data: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for ch in data.chunks(3) {
            let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= ch.len() {
                    s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    #[test]
    fn data_url_decodes() {
        let p = png(5, 3);
        let url = format!("data:image/png;base64,{}", b64(&p));
        assert_eq!(tracks::decode_base64(url.split_once(',').unwrap().1).unwrap(), p);
        assert!(tracks::decode_base64("@@@").is_err());
        assert!(tracks::decode_base64("").is_err());
    }

    #[test]
    fn cover_is_square_and_clear_deletes_only_ours() {
        let dir = std::env::temp_dir().join(format!("fx-plcover-{}", now_ms()));
        let (db, pid, _) = setup(1);
        let p = set_cover(&db, &dir, pid, Some(&png(300, 100))).unwrap();
        let path = p.cover_path.clone().unwrap();
        assert!(path.contains(&format!("playlist-{pid}-")));
        let img = image::open(&path).unwrap();
        assert_eq!((img.width(), img.height()), (100, 100));
        let p2 = set_cover(&db, &dir, pid, Some(&png(50, 80))).unwrap();
        assert_ne!(p2.cover_path.as_deref(), Some(path.as_str()));
        assert!(!Path::new(&path).exists());
        let cur = p2.cover_path.clone().unwrap();
        assert!(set_cover(&db, &dir, pid, None).unwrap().cover_path.is_none());
        assert!(!Path::new(&cur).exists());
        std::fs::create_dir_all(&dir).unwrap();
        let tc = dir.join("t1-123.jpg");
        std::fs::write(&tc, b"x").unwrap();
        let tcs = tc.to_string_lossy().into_owned();
        db.with(|c| { c.execute("UPDATE playlists SET cover_path=?1 WHERE id=?2", params![tcs, pid])?; Ok(()) }).unwrap();
        set_cover(&db, &dir, pid, None).unwrap();
        assert!(tc.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;
    use crate::models::NewTrack;

    fn setup(n: usize) -> (Db, PlaylistId, Vec<TrackId>) {
        let db = Db::open_in_memory().unwrap();
        let ids: Vec<TrackId> = (0..n)
            .map(|i| {
                tracks::insert(
                    &db,
                    &NewTrack { title: format!("T{i}"), artist: "A".into(), path: format!("p{i}"), duration_ms: 1000, format: "mp3".into(), ..Default::default() },
                )
                .unwrap()
            })
            .collect();
        let pl = create(&db, "P", None, None).unwrap();
        add_tracks(&db, pl.id, &ids).unwrap();
        (db, pl.id, ids)
    }

    fn order(db: &Db, pid: PlaylistId) -> Vec<TrackId> {
        db.with(|c| {
            let mut st = c.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id=?1 ORDER BY position")?;
            let r = st.query_map([pid], |r| r.get(0))?;
            Ok(r.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap()
    }

    fn positions(db: &Db, pid: PlaylistId) -> Vec<i64> {
        db.with(|c| {
            let mut st = c.prepare("SELECT position FROM playlist_tracks WHERE playlist_id=?1 ORDER BY position")?;
            let r = st.query_map([pid], |r| r.get(0))?;
            Ok(r.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap()
    }

    #[test]
    fn move_and_remove_keep_positions_contiguous() {
        let (db, pid, ids) = setup(5);
        move_track(&db, pid, 0, 3).unwrap();
        assert_eq!(order(&db, pid), vec![ids[1], ids[2], ids[3], ids[0], ids[4]]);
        move_track(&db, pid, 4, 0).unwrap();
        assert_eq!(order(&db, pid), vec![ids[4], ids[1], ids[2], ids[3], ids[0]]);
        remove_tracks(&db, pid, &[0, 2]).unwrap();
        assert_eq!(order(&db, pid), vec![ids[1], ids[3], ids[0]]);
        assert_eq!(positions(&db, pid), vec![0, 1, 2]);
        add_tracks(&db, pid, &[ids[2]]).unwrap();
        assert_eq!(positions(&db, pid), vec![0, 1, 2, 3]);
        let p = get_playlist(&db, pid).unwrap();
        assert_eq!((p.track_count, p.duration_ms), (4, 4000));
    }

    #[test]
    fn seeding_and_smart() {
        let (db, _pid, _ids) = setup(2);
        let l = list(&db).unwrap();
        let names: Vec<_> = l.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"Most Played") && names.contains(&"Never Played"));
        let never = l.iter().find(|p| p.name == "Never Played").unwrap();
        assert_eq!(never.track_count, 2);
        assert_eq!(list(&db).unwrap().len(), l.len()); // seeded once
        assert!(add_tracks(&db, never.id, &[1]).is_err());
    }

    #[test]
    fn m3u_roundtrip() {
        let (db, pid, ids) = setup(3);
        let dir = std::env::temp_dir().join(format!("foxtrot-m3u-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.m3u8");
        export_m3u(&db, pid, f.to_str().unwrap()).unwrap();
        let imp = import_m3u(&db, f.to_str().unwrap()).unwrap();
        assert_eq!(order(&db, imp.id), ids);
        std::fs::remove_dir_all(&dir).ok();
    }
}
