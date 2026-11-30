//! Shared "remove tracks from the library" logic, used by `library_delete_tracks` and the
//! folder watcher / startup reconciliation.
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppResult;
use crate::library::tracks;
use crate::models::TrackId;
use crate::state::AppState;

/// Result of removing tracks: ids removed, titles (in the same order) and files that could
/// not be deleted.
pub struct Removed {
    pub ids: Vec<TrackId>,
    pub titles: Vec<String>,
    pub failed: Vec<String>,
}

/// Takes the tracks out of the player first (so it releases their files; Windows locks open
/// files), deletes them from the DB (and optionally from disk), then emits `library:changed`
/// and `playlists:changed`. Blocking: call from a blocking context, never while holding the Db.
pub fn remove_tracks(app: &AppHandle, ids: &[TrackId], delete_files: bool) -> AppResult<Removed> {
    let state = app.state::<AppState>();
    let ps = state.player.state();
    let current_deleted = ps.current.as_ref().is_some_and(|t| ids.contains(&t.id));
    let mut positions: Vec<usize> =
        ps.queue.iter().enumerate().filter(|(_, t)| ids.contains(&t.id)).map(|(i, _)| i).collect();
    positions.sort_unstable_by(|a, b| b.cmp(a));
    if current_deleted {
        state.player.stop();
    }
    for i in positions {
        state.player.queue_remove(i);
    }
    state.player.forget_tracks(ids.to_vec());

    let titles: Vec<(TrackId, String)> =
        tracks::get_many(&state.db, ids)?.into_iter().map(|t| (t.id, t.title)).collect();
    let (removed, failed) = tracks::delete(&state.db, ids, delete_files, &state.paths.covers_dir)?;
    let titles = removed
        .iter()
        .filter_map(|id| titles.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone()))
        .collect();
    let _ = app.emit("library:changed", serde_json::json!({ "trackIds": removed }));
    let _ = app.emit("playlists:changed", ());
    Ok(Removed { ids: removed, titles, failed })
}

/// Outcome of the safety check before removing missing tracks automatically.
#[derive(Debug, PartialEq, Eq)]
pub enum Guard {
    Remove,
    /// Do nothing automatically; ask the user. The string is the reason code.
    Hold(&'static str),
}

/// Never auto-remove when the music folder is unreachable, or when a large share of the
/// library (more than 50%, library of at least 5 tracks) is missing at once.
pub fn guard(music_dir_ok: bool, total: usize, missing: usize) -> Guard {
    if !music_dir_ok {
        return Guard::Hold("music-dir-unavailable");
    }
    if total >= 5 && missing * 2 > total {
        return Guard::Hold("mass-missing");
    }
    Guard::Remove
}

pub fn music_dir_ok(dir: &str) -> bool {
    !dir.is_empty() && std::fs::read_dir(dir).is_ok()
}

/// Applies the guard to `missing` ids and either removes them (emitting
/// `library:removed-missing`) or emits `library:missing` for the UI to ask.
pub fn remove_or_ask(app: &AppHandle, missing: Vec<TrackId>, extra_pending: usize) {
    if missing.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let dir = state.settings.read().music_dir.clone();
    let total = state.db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get::<_, i64>(0))?)).unwrap_or(0) as usize;
    match guard(music_dir_ok(&dir), total, missing.len() + extra_pending) {
        Guard::Hold(reason) => {
            log::warn!("{} missing tracks held back ({reason})", missing.len());
            let _ = app.emit("library:missing", serde_json::json!({ "count": missing.len(), "reason": reason }));
        }
        Guard::Remove => match remove_tracks(app, &missing, false) {
            Ok(r) if !r.ids.is_empty() => {
                log::info!("removed {} tracks whose files are gone", r.ids.len());
                let first: Vec<&String> = r.titles.iter().take(3).collect();
                let _ = app.emit(
                    "library:removed-missing",
                    serde_json::json!({ "count": r.ids.len(), "titles": first }),
                );
            }
            Ok(_) => {}
            Err(e) => log::warn!("removing missing tracks failed: {e}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_rules() {
        assert_eq!(guard(false, 100, 1), Guard::Hold("music-dir-unavailable"));
        assert_eq!(guard(true, 100, 1), Guard::Remove);
        assert_eq!(guard(true, 100, 50), Guard::Remove);
        assert_eq!(guard(true, 100, 51), Guard::Hold("mass-missing"));
        // tiny libraries are exempt from the percentage rule
        assert_eq!(guard(true, 4, 4), Guard::Remove);
        assert_eq!(guard(true, 5, 3), Guard::Hold("mass-missing"));
        assert_eq!(guard(true, 5, 2), Guard::Remove);
    }

    #[test]
    fn dir_check() {
        assert!(!music_dir_ok(""));
        assert!(!music_dir_ok("Z:/definitely/not/here"));
        assert!(music_dir_ok(&std::env::temp_dir().to_string_lossy()));
    }
}
