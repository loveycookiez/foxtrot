//! Several files per track (OWNER: scan agent). Every track has ≥1 row in `track_files`;
//! `tracks.path` (and format/bitrate/file_size/duration) mirror the primary file.
//! Nothing here modifies an audio file.

use std::path::Path;

use rusqlite::{params, Connection};

use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::library::scan::group::{self, FileRec};
use crate::library::scan::{filename, tags};
use crate::library::tracks;
use crate::models::{Track, TrackFile, TrackId};

fn to_model(f: &FileRec, primary_path: &str) -> TrackFile {
    TrackFile {
        id: f.id,
        track_id: f.track_id,
        path: f.path.clone(),
        format: f.format.clone(),
        bitrate_kbps: f.bitrate_kbps,
        sample_rate: f.sample_rate,
        bit_depth: f.bit_depth,
        duration_ms: f.duration_ms,
        file_size: f.file_size,
        mtime_ms: f.mtime_ms,
        primary: crate::library::scan::walk::key(&f.path) == crate::library::scan::walk::key(primary_path),
        available: Path::new(&f.path).exists(),
    }
}

/// All files of a track, primary first.
pub fn list(db: &Db, track_id: TrackId) -> AppResult<Vec<TrackFile>> {
    let (primary, files) = db.with(|c| {
        let primary: String = c
            .query_row("SELECT path FROM tracks WHERE id = ?1", [track_id], |r| r.get(0))
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("track {track_id}")),
                e => e.into(),
            })?;
        Ok((primary, group::files_of(c, track_id)?))
    })?;
    let mut out: Vec<TrackFile> = files.iter().map(|f| to_model(f, &primary)).collect();
    out.sort_by_key(|f| !f.primary);
    Ok(out)
}

/// Make `file_id` the primary file of `track_id` and pin that choice.
pub fn set_primary(db: &Db, track_id: TrackId, file_id: i64) -> AppResult<Track> {
    db.tx(|tx| {
        let files = group::files_of(tx, track_id)?;
        let f = files
            .iter()
            .find(|f| f.id == file_id)
            .ok_or_else(|| AppError::NotFound(format!("file {file_id} of track {track_id}")))?;
        group::mirror(tx, track_id, f)?;
        tx.execute("UPDATE tracks SET primary_pinned = 1 WHERE id = ?1", [track_id])?;
        Ok(())
    })?;
    tracks::get(db, track_id)
}

/// Move one file out of its track into a new track of its own (undo a wrong grouping).
/// Returns the new track.
pub fn split(db: &Db, file_id: i64) -> AppResult<Track> {
    let (file, old) = db.with(|c| {
        let tid: TrackId = c
            .query_row("SELECT track_id FROM track_files WHERE id = ?1", [file_id], |r| r.get(0))
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("file {file_id}")),
                e => e.into(),
            })?;
        let files = group::files_of(c, tid)?;
        if files.len() < 2 {
            return Err(AppError::Invalid("this is the only file of the track".into()));
        }
        let f = files.into_iter().find(|f| f.id == file_id).ok_or_else(|| AppError::NotFound(format!("file {file_id}")))?;
        Ok((f, tracks::get_conn(c, tid)?))
    })?;

    // The file's own tags (read-only); fall back to the old track's values when unreadable.
    let p = Path::new(&file.path);
    let raw = tags::read_raw(p, file.file_size).ok();
    let derived = filename::derive(p, None);
    let (m, _cover) = match raw {
        Some(r) => tags::resolve(r, &derived),
        None => (
            tags::Meta { title: old.title.clone(), artist: old.artist.clone(), album: old.album.clone(), ..Default::default() },
            None,
        ),
    };
    let new_id = db.tx(|tx| {
        let id: TrackId = tx.query_row(
            "INSERT INTO tracks (title, artist, album, album_artist, genre, year, track_no, duration_ms, path, cover_path,
                source, isrc, loudness_lufs, added_at, file_size, format, bitrate_kbps, match_status)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'local',?11,?12,?13,?14,?15,?16,'pending') RETURNING id",
            params![
                m.title, m.artist, m.album, m.album_artist, m.genre, m.year, m.track_no, file.duration_ms as i64,
                // temporary unique path; replaced by the mirror below
                format!("{}#split{}", file.path, now_ms()),
                old.cover_path, m.isrc, m.loudness_lufs.or(old.loudness_lufs), old.added_at,
                file.file_size as i64, file.format, file.bitrate_kbps
            ],
            |r| r.get(0),
        )?;
        tx.execute("UPDATE track_files SET track_id = ?1 WHERE id = ?2", params![id, file_id])?;
        group::choose_primary(tx, id)?;
        // the old track keeps its remaining files; re-pick its primary when the split one led it
        let was_primary = crate::library::scan::walk::key(&old.path) == crate::library::scan::walk::key(&file.path);
        if was_primary {
            tx.execute("UPDATE tracks SET primary_pinned = 0 WHERE id = ?1", [old.id])?;
        }
        group::choose_primary(tx, old.id)?;
        Ok(id)
    })?;
    tracks::get(db, new_id)
}

fn move_all(tx: &Connection, from: TrackId, to: TrackId) -> AppResult<()> {
    tx.execute("UPDATE track_files SET track_id = ?1 WHERE track_id = ?2", params![to, from])?;
    tx.execute("UPDATE plays SET track_id = ?1 WHERE track_id = ?2", params![to, from])?;
    tx.execute("UPDATE playlist_tracks SET track_id = ?1 WHERE track_id = ?2", params![to, from])?;
    Ok(())
}

/// Merge `others` into `target`: their files, plays and playlist entries move to `target`,
/// then the other tracks are deleted. Returns the merged track.
pub fn merge(db: &Db, target: TrackId, others: &[TrackId]) -> AppResult<Track> {
    let others: Vec<TrackId> = {
        let mut v: Vec<TrackId> = others.iter().copied().filter(|o| *o != target).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    if others.is_empty() {
        return Err(AppError::Invalid("nothing to merge".into()));
    }
    db.tx(|tx| {
        tracks::get_conn(tx, target)?;
        for o in &others {
            let t = tracks::get_conn(tx, *o)?;
            move_all(tx, *o, target)?;
            tx.execute(
                "UPDATE tracks SET
                    favorite = MAX(favorite, ?1),
                    play_count = play_count + ?2, skip_count = skip_count + ?3,
                    last_played = CASE WHEN ?4 IS NOT NULL AND (last_played IS NULL OR ?4 > last_played) THEN ?4 ELSE last_played END,
                    added_at = MIN(added_at, ?5),
                    album = COALESCE(album, ?6), album_artist = COALESCE(album_artist, ?7), genre = COALESCE(genre, ?8),
                    year = COALESCE(year, ?9), track_no = COALESCE(track_no, ?10), isrc = COALESCE(isrc, ?11),
                    cover_path = COALESCE(cover_path, ?12), loudness_lufs = COALESCE(loudness_lufs, ?13)
                 WHERE id = ?14",
                params![
                    t.favorite as i64, t.play_count as i64, t.skip_count as i64, t.last_played, t.added_at, t.album,
                    t.album_artist, t.genre, t.year, t.track_no, t.isrc, t.cover_path, t.loudness_lufs, target
                ],
            )?;
            // The other row no longer owns files, so its (unique) path can go with it.
            tx.execute("DELETE FROM tracks WHERE id = ?1", [*o])?;
        }
        group::choose_primary(tx, target)?;
        Ok(())
    })?;
    tracks::get(db, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::scan::tags::Meta;
    use group::{apply, Grouper, Incoming, Outcome};

    fn add(db: &Db, g: &mut Grouper, path: &str, title: &str, fmt: &str, br: u32) -> Outcome {
        let m = Meta {
            title: title.into(),
            artist: "Artist".into(),
            duration_ms: 100_000,
            bitrate_kbps: Some(br),
            format: fmt.into(),
            file_size: 10,
            ..Default::default()
        };
        db.with(|c| apply(c, g, true, &Incoming { path: path.into(), meta: m })).unwrap()
    }

    #[test]
    fn list_set_primary_and_split() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(t) = add(&db, &mut g, "C:\\a\\s.mp3", "Song", "mp3", 192) else { panic!() };
        assert_eq!(add(&db, &mut g, "C:\\b\\s.flac", "Song", "flac", 900), Outcome::Grouped(t));
        let l = list(&db, t).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].primary && l[0].format == "flac" && !l[0].available);
        let mp3 = l.iter().find(|f| f.format == "mp3").unwrap().id;
        let tr = set_primary(&db, t, mp3).unwrap();
        assert_eq!((tr.path.as_str(), tr.format.as_str()), ("C:\\a\\s.mp3", "mp3"));
        assert!(list(&db, t).unwrap()[0].format == "mp3");
        // split the flac back out
        let flac = list(&db, t).unwrap().into_iter().find(|f| f.format == "flac").unwrap().id;
        let nt = split(&db, flac).unwrap();
        assert_ne!(nt.id, t);
        assert_eq!((nt.path.as_str(), nt.match_status.as_str(), nt.file_count), ("C:\\b\\s.flac", "pending", 1));
        let old = tracks::get(&db, t).unwrap();
        assert_eq!((old.file_count, old.path.as_str()), (1, "C:\\a\\s.mp3"));
        // the last file of a track cannot be split away
        assert!(split(&db, mp3).is_err());
    }

    #[test]
    fn merge_moves_files_plays_and_playlists() {
        let db = Db::open_in_memory().unwrap();
        let mut g = Grouper::default();
        let Outcome::Added(a) = add(&db, &mut g, "C:\\a.mp3", "One", "mp3", 128) else { panic!() };
        let Outcome::Added(b) = add(&db, &mut g, "C:\\b.flac", "Other Name", "flac", 900) else { panic!() };
        db.with(|c| {
            c.execute("UPDATE tracks SET favorite = 1, play_count = 3 WHERE id = ?1", [b])?;
            c.execute("INSERT INTO plays (track_id, started_at, listened_ms, completed, skipped) VALUES (?1, 1, 1, 1, 0)", [b])?;
            c.execute("INSERT INTO playlists (name, created_at, updated_at) VALUES ('p', 1, 1)", [])?;
            c.execute("INSERT INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES (1, ?1, 0, 1)", [b])?;
            Ok(())
        })
        .unwrap();
        let m = merge(&db, a, &[b, a]).unwrap();
        assert_eq!((m.id, m.file_count, m.favorite, m.play_count), (a, 2, true, 3));
        assert_eq!(m.path, "C:\\b.flac");
        assert!(tracks::get(&db, b).is_err());
        db.with(|c| {
            let n: i64 = c.query_row("SELECT COUNT(*) FROM plays WHERE track_id = ?1", [a], |r| r.get(0))?;
            let p: i64 = c.query_row("SELECT COUNT(*) FROM playlist_tracks WHERE track_id = ?1", [a], |r| r.get(0))?;
            assert_eq!((n, p), (1, 1));
            Ok(())
        })
        .unwrap();
        assert!(merge(&db, a, &[]).is_err());
    }
}
