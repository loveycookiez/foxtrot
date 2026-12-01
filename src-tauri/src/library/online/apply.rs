//! Writing a match into the DB: fill only EMPTY fields, remember what was filled (so it can be
//! undone exactly), never touch title, artist or any file.

use std::path::Path;

use rusqlite::{params, Connection};

use crate::db::Db;
use crate::error::AppResult;
use crate::library::tracks;
use crate::models::{OnlineMatch, TrackId};

/// The only track columns a match may fill.
pub const FILLABLE: [&str; 8] = ["album", "album_artist", "genre", "year", "track_no", "isrc", "cover_url", "cover_path"];

/// File name prefix of covers downloaded for a match (so they can be recognised later).
pub const COVER_PREFIX: &str = "match-";

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Current values of the fillable columns as text (numbers cast).
fn current(c: &Connection, id: TrackId) -> AppResult<Vec<Option<String>>> {
    let sql = format!(
        "SELECT {} FROM tracks WHERE id = ?1",
        FILLABLE.iter().map(|c| format!("CAST({c} AS TEXT)")).collect::<Vec<_>>().join(", ")
    );
    let row = c.query_row(&sql, [id], |r| (0..FILLABLE.len()).map(|i| r.get::<_, Option<String>>(i)).collect::<Result<Vec<_>, _>>())?;
    Ok(row)
}

fn is_empty(col: &str, v: &Option<String>) -> bool {
    match v {
        None => true,
        Some(s) => {
            let t = s.trim();
            t.is_empty() || (matches!(col, "year" | "track_no") && t == "0")
        }
    }
}

/// The value a candidate offers for a column, as text.
fn offered(col: &str, m: &OnlineMatch, new_cover: Option<&str>) -> Option<String> {
    let text = |o: &Option<String>| o.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    match col {
        "album" => text(&m.album),
        "album_artist" => text(&m.album_artist),
        "genre" => text(&m.genre),
        "year" => m.year.filter(|y| *y > 0).map(|y| y.to_string()),
        "track_no" => m.track_no.filter(|n| *n > 0).map(|n| n.to_string()),
        "isrc" => text(&m.isrc),
        "cover_url" => text(&m.cover_url).filter(|u| u.starts_with("https://")),
        "cover_path" => new_cover.map(String::from),
        _ => None,
    }
}

fn set_col(c: &Connection, id: TrackId, col: &str, v: Option<&str>) -> AppResult<()> {
    let int = |s: Option<&str>| s.and_then(|x| x.parse::<i64>().ok());
    match col {
        "album" => c.execute("UPDATE tracks SET album = ?1 WHERE id = ?2", params![v, id])?,
        "album_artist" => c.execute("UPDATE tracks SET album_artist = ?1 WHERE id = ?2", params![v, id])?,
        "genre" => c.execute("UPDATE tracks SET genre = ?1 WHERE id = ?2", params![v, id])?,
        "year" => c.execute("UPDATE tracks SET year = ?1 WHERE id = ?2", params![int(v), id])?,
        "track_no" => c.execute("UPDATE tracks SET track_no = ?1 WHERE id = ?2", params![int(v), id])?,
        "isrc" => c.execute("UPDATE tracks SET isrc = ?1 WHERE id = ?2", params![v, id])?,
        "cover_url" => c.execute("UPDATE tracks SET cover_url = ?1 WHERE id = ?2", params![v, id])?,
        "cover_path" => c.execute("UPDATE tracks SET cover_path = ?1 WHERE id = ?2", params![v, id])?,
        _ => 0,
    };
    Ok(())
}

fn upsert_row(c: &Connection, id: TrackId, m: Option<&OnlineMatch>, filled: &[&str]) -> AppResult<()> {
    let data = m.map(serde_json::to_string).transpose()?;
    c.execute(
        "INSERT INTO track_matches(track_id, provider_id, score, data, filled, matched_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(track_id) DO UPDATE SET provider_id = excluded.provider_id, score = excluded.score,
            data = excluded.data, filled = excluded.filled, matched_at = excluded.matched_at",
        params![id, m.map(|m| m.id.as_str()), m.map(|m| m.score as f64), data, serde_json::to_string(filled)?, now_ms()],
    )?;
    Ok(())
}

/// Fill the empty fields of track `id` from `m` and set `match_status` to `status`.
/// `new_cover` is a freshly written cover file, used only when `cover_path` is empty.
/// With `only_if_pending`, nothing happens (returns `None`) unless the track is still 'pending'
/// (the user may have changed it while the lookup was running).
/// Returns the filled column names.
pub fn apply(
    db: &Db,
    id: TrackId,
    m: &OnlineMatch,
    new_cover: Option<&str>,
    status: &str,
    only_if_pending: bool,
) -> AppResult<Option<Vec<&'static str>>> {
    let filled = db.tx(|tx| {
        let changed = if only_if_pending {
            tx.execute("UPDATE tracks SET match_status = ?1 WHERE id = ?2 AND match_status = 'pending'", params![status, id])?
        } else {
            tx.execute("UPDATE tracks SET match_status = ?1 WHERE id = ?2", params![status, id])?
        };
        if changed == 0 {
            return Ok(None);
        }
        let cur = current(tx, id)?;
        let mut filled = Vec::new();
        for (col, val) in FILLABLE.iter().zip(&cur) {
            if !is_empty(col, val) {
                continue;
            }
            if let Some(v) = offered(col, m, new_cover) {
                set_col(tx, id, col, Some(&v))?;
                filled.push(*col);
            }
        }
        upsert_row(tx, id, Some(m), &filled)?;
        Ok(Some(filled))
    })?;
    // A cover file we wrote but did not use (the track got a cover meanwhile) is removed again.
    if let (Some(path), Some(f)) = (new_cover, &filled) {
        if !f.contains(&"cover_path") {
            remove_cover_if_unused(db, path);
        }
    }
    Ok(filled)
}

fn remove_cover_if_unused(db: &Db, path: &str) {
    if let Some(dir) = Path::new(path).parent() {
        tracks::cleanup_cover(db, path, dir);
    }
}

/// Record "looked up, nothing confident": status 'none' (only if still pending), no data applied.
pub fn record_none(db: &Db, id: TrackId) -> AppResult<()> {
    db.tx(|tx| {
        let changed = tx.execute("UPDATE tracks SET match_status = 'none' WHERE id = ?1 AND match_status = 'pending'", [id])?;
        if changed > 0 {
            upsert_row(tx, id, None, &[])?;
        }
        Ok(())
    })
}

/// Undo what a previous match filled: every recorded column goes back to NULL, but only while it
/// still holds the value we wrote (a later edit by the user is kept). Deletes a cover file that
/// was downloaded for the match when nothing references it any more. Does not change
/// `match_status`; the `track_matches` row keeps the candidate but with an empty `filled` list.
pub fn clear(db: &Db, id: TrackId) -> AppResult<()> {
    let removed_cover = db.tx(|tx| {
        let row: Option<(Option<String>, Option<String>)> = tx
            .query_row("SELECT data, filled FROM track_matches WHERE track_id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(Some)
            .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(None) } else { Err(e) })?;
        let Some((data, filled)) = row else { return Ok(None) };
        let filled: Vec<String> = filled.and_then(|f| serde_json::from_str(&f).ok()).unwrap_or_default();
        let cand: Option<OnlineMatch> = data.and_then(|d| serde_json::from_str(&d).ok());
        if filled.is_empty() {
            return Ok(None);
        }
        let cur = current(tx, id)?;
        let mut removed = None;
        for col in &filled {
            let Some(i) = FILLABLE.iter().position(|c| c == col) else { continue };
            let Some(val) = &cur[i] else { continue };
            let ours = if col == "cover_path" {
                Path::new(val).file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(COVER_PREFIX))
            } else {
                match cand.as_ref().and_then(|m| offered(col, m, None)) {
                    Some(expected) => &expected == val,
                    None => true,
                }
            };
            if ours {
                set_col(tx, id, col, None)?;
                if col == "cover_path" {
                    removed = Some(val.clone());
                }
            }
        }
        tx.execute("UPDATE track_matches SET filled = '[]' WHERE track_id = ?1", [id])?;
        Ok(removed)
    })?;
    if let Some(p) = removed_cover {
        remove_cover_if_unused(db, &p);
    }
    Ok(())
}

/// The user cleared the match: status 'manual', a row with no provider.
pub fn mark_cleared(db: &Db, id: TrackId) -> AppResult<()> {
    db.tx(|tx| {
        tx.execute("UPDATE tracks SET match_status = 'manual' WHERE id = ?1", [id])?;
        upsert_row(tx, id, None, &[])?;
        Ok(())
    })
}

/// Make tracks 'pending' again (local tracks only). Returns how many changed.
pub fn mark_pending(db: &Db, ids: &[TrackId]) -> AppResult<Vec<TrackId>> {
    db.tx(|tx| {
        let mut out = Vec::new();
        for id in ids {
            let n = tx.execute(
                "UPDATE tracks SET match_status = 'pending' WHERE id = ?1 AND (source = 'local' OR match_status <> '')",
                [id],
            )?;
            if n > 0 {
                out.push(*id);
            }
        }
        Ok(out)
    })
}

/// Pending track ids, oldest first.
pub fn pending_ids(db: &Db, limit: usize) -> AppResult<Vec<TrackId>> {
    db.with(|c| {
        let mut st = c.prepare_cached("SELECT id FROM tracks WHERE match_status = 'pending' ORDER BY added_at, id LIMIT ?1")?;
        let rows = st.query_map([limit as i64], |r| r.get::<_, TrackId>(0))?;
        Ok(rows.filter_map(Result::ok).collect())
    })
}

pub fn pending_count(db: &Db) -> AppResult<usize> {
    db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM tracks WHERE match_status = 'pending'", [], |r| r.get::<_, i64>(0))? as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_with_track(_unused: &str) -> (Db, TrackId) {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO tracks(title, artist, path, added_at, source, match_status) VALUES('My Song', 'My Artist', 'C:/m/a.mp3', 1, 'local', 'pending')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        let id = db.with(|c| Ok(c.query_row("SELECT id FROM tracks", [], |r| r.get::<_, TrackId>(0))?)).unwrap();
        (db, id)
    }

    fn cand() -> OnlineMatch {
        OnlineMatch {
            id: "deezer:1".into(),
            title: "Different Title".into(),
            artist: "Different Artist".into(),
            album: Some("The Album".into()),
            album_artist: Some("Album Artist".into()),
            genre: Some("Pop".into()),
            year: Some(2013),
            track_no: Some(8),
            duration_ms: Some(200_000),
            isrc: Some("USQX91300108".into()),
            cover_url: Some("https://example.com/c.jpg".into()),
            score: 0.97,
        }
    }

    fn row(db: &Db, id: TrackId) -> (String, String, Vec<Option<String>>, String) {
        db.with(|c| {
            let (t, a, st) = c.query_row("SELECT title, artist, match_status FROM tracks WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok((t, a, current(c, id)?, st))
        })
        .unwrap()
    }

    #[test]
    fn fills_only_empty_fields_and_never_title_or_artist() {
        let (db, id) = db_with_track("");
        db.with(|c| {
            c.execute("UPDATE tracks SET album = 'File Album', year = 1999, genre = '' WHERE id = ?1", [id])?;
            Ok(())
        })
        .unwrap();
        let filled = apply(&db, id, &cand(), None, "matched", true).unwrap().unwrap();
        assert_eq!(filled, vec!["album_artist", "genre", "track_no", "isrc", "cover_url"]);
        let (t, a, cur, st) = row(&db, id);
        assert_eq!((t.as_str(), a.as_str(), st.as_str()), ("My Song", "My Artist", "matched"));
        assert_eq!(cur[0].as_deref(), Some("File Album")); // album kept
        assert_eq!(cur[3].as_deref(), Some("1999")); // year kept
        assert_eq!(cur[2].as_deref(), Some("Pop")); // empty string replaced
        assert_eq!(cur[4].as_deref(), Some("8"));
        assert_eq!(cur[5].as_deref(), Some("USQX91300108"));
        assert_eq!(cur[7], None);
        let (prov, f): (Option<String>, String) = db
            .with(|c| Ok(c.query_row("SELECT provider_id, filled FROM track_matches WHERE track_id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?))
            .unwrap();
        assert_eq!(prov.as_deref(), Some("deezer:1"));
        assert!(f.contains("genre") && !f.contains("\"album\"") && !f.contains("year"));
    }

    #[test]
    fn existing_cover_path_is_never_replaced() {
        let (db, id) = db_with_track("");
        db.with(|c| Ok(c.execute("UPDATE tracks SET cover_path = 'C:/covers/own.jpg' WHERE id=?1", [id])?)).unwrap();
        let dir = std::env::temp_dir().join("foxtrot-match-test-nocover");
        let _ = std::fs::create_dir_all(&dir);
        let new = dir.join("match-aaaa.jpg");
        std::fs::write(&new, b"x").unwrap();
        let filled = apply(&db, id, &cand(), new.to_str(), "matched", true).unwrap().unwrap();
        assert!(!filled.contains(&"cover_path"));
        assert_eq!(row(&db, id).2[7].as_deref(), Some("C:/covers/own.jpg"));
        assert!(!new.exists(), "unused downloaded cover is removed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_restores_nulls_and_keeps_user_edits() {
        let (db, id) = db_with_track("");
        let dir = std::env::temp_dir().join("foxtrot-match-test-clear");
        let _ = std::fs::create_dir_all(&dir);
        let cover = dir.join("match-bbbb.jpg");
        std::fs::write(&cover, b"x").unwrap();
        apply(&db, id, &cand(), cover.to_str(), "matched", true).unwrap().unwrap();
        assert_eq!(row(&db, id).2[7].as_deref(), cover.to_str());
        // the user edits the genre afterwards
        db.with(|c| Ok(c.execute("UPDATE tracks SET genre = 'Jazz' WHERE id=?1", [id])?)).unwrap();
        clear(&db, id).unwrap();
        mark_cleared(&db, id).unwrap();
        let (t, a, cur, st) = row(&db, id);
        assert_eq!((t.as_str(), a.as_str(), st.as_str()), ("My Song", "My Artist", "manual"));
        assert_eq!(cur[2].as_deref(), Some("Jazz"), "user edit survives");
        for i in [0, 1, 3, 4, 5, 6, 7] {
            assert_eq!(cur[i], None, "column {} restored", FILLABLE[i]);
        }
        assert!(!cover.exists(), "match cover file deleted");
        let prov: Option<String> = db.with(|c| Ok(c.query_row("SELECT provider_id FROM track_matches WHERE track_id=?1", [id], |r| r.get(0))?)).unwrap();
        assert_eq!(prov, None);
        // clearing twice is harmless
        clear(&db, id).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn manual_replace_is_clear_then_apply() {
        let (db, id) = db_with_track("");
        apply(&db, id, &cand(), None, "matched", true).unwrap().unwrap();
        let mut other = cand();
        other.id = "itunes:9".into();
        other.album = Some("Other Album".into());
        other.genre = None;
        clear(&db, id).unwrap();
        apply(&db, id, &other, None, "manual", false).unwrap().unwrap();
        let (_, _, cur, st) = row(&db, id);
        assert_eq!(st, "manual");
        assert_eq!(cur[0].as_deref(), Some("Other Album"));
        assert_eq!(cur[2], None);
    }

    #[test]
    fn auto_apply_skipped_when_no_longer_pending() {
        let (db, id) = db_with_track("");
        db.with(|c| Ok(c.execute("UPDATE tracks SET match_status = 'manual' WHERE id=?1", [id])?)).unwrap();
        assert!(apply(&db, id, &cand(), None, "matched", true).unwrap().is_none());
        record_none(&db, id).unwrap();
        let (_, _, cur, st) = row(&db, id);
        assert_eq!(st, "manual");
        assert!(cur.iter().all(|c| c.is_none()));
    }

    #[test]
    fn none_records_a_row_without_provider() {
        let (db, id) = db_with_track("");
        record_none(&db, id).unwrap();
        let (_, _, cur, st) = row(&db, id);
        assert_eq!(st, "none");
        assert!(cur.iter().all(|c| c.is_none()));
        let (prov, f): (Option<String>, String) = db
            .with(|c| Ok(c.query_row("SELECT provider_id, filled FROM track_matches WHERE track_id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?))
            .unwrap();
        assert_eq!((prov, f.as_str()), (None, "[]"));
    }

    #[test]
    fn pending_helpers() {
        let (db, id) = db_with_track("");
        assert_eq!(pending_ids(&db, 10).unwrap(), vec![id]);
        record_none(&db, id).unwrap();
        assert_eq!(pending_count(&db).unwrap(), 0);
        assert_eq!(mark_pending(&db, &[id, 999]).unwrap(), vec![id]);
        assert_eq!(pending_count(&db).unwrap(), 1);
    }
}
