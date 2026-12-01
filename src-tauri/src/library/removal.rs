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

/// Takes tracks out of the player (stops them when current, drops them from the queue) so the
/// player releases their files. Windows locks open files.
pub fn detach_from_player(app: &AppHandle, ids: &[TrackId]) {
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
}

/// Takes the tracks out of the player first (so it releases their files; Windows locks open
/// files), deletes them from the DB (and optionally from disk), then emits `library:changed`
/// and `playlists:changed`. Blocking: call from a blocking context, never while holding the Db.
pub fn remove_tracks(app: &AppHandle, ids: &[TrackId], delete_files: bool) -> AppResult<Removed> {
    let state = app.state::<AppState>();
    detach_from_player(app, ids);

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

/// Can we tell whether `path` is really gone? True when the library folder holding it is
/// reachable (an unplugged drive or offline share must never cause removals). Paths outside
/// every library folder count as reachable while their drive exists.
pub fn path_reachable(roots: &[std::path::PathBuf], path: &str) -> bool {
    use crate::library::scan::walk;
    if let Some(i) = walk::root_of(roots, path) {
        return music_dir_ok(&roots[i].to_string_lossy());
    }
    let mut anchor = std::path::PathBuf::new();
    for c in std::path::Path::new(path).components() {
        match c {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => anchor.push(c.as_os_str()),
            _ => break,
        }
    }
    !anchor.as_os_str().is_empty() && anchor.exists()
}

/// Applies the guard to `missing` ids and either removes them (emitting
/// `library:removed-missing`) or emits `library:missing` for the UI to ask. Tracks whose
/// folder is unreachable are never removed. Returns how many tracks were removed.
/// `total_before`: size of the library before the current scan/import added anything. The
/// mass-missing guard compares against it, so freshly added copies of moved files cannot
/// dilute the share of missing tracks. `None` uses the current track count.
pub fn remove_or_ask(app: &AppHandle, missing: Vec<TrackId>, extra_pending: usize, total_before: Option<usize>) -> usize {
    if missing.is_empty() {
        return 0;
    }
    let state = app.state::<AppState>();
    let roots = {
        let s = state.settings.read();
        crate::library::scan::walk::effective_roots(&s.library_folders, &s.music_dir)
    };
    let current = state.db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get::<_, i64>(0))?)).unwrap_or(0) as usize;
    let total = total_before.map_or(current, |b| b.max(missing.len()));
    let paths: Vec<(TrackId, String)> = tracks::get_many(&state.db, &missing)
        .map(|v| v.into_iter().map(|t| (t.id, t.path)).collect())
        .unwrap_or_default();
    let (reachable, held): (Vec<_>, Vec<_>) = paths.into_iter().partition(|(_, p)| path_reachable(&roots, p));
    if !held.is_empty() {
        log::warn!("{} missing tracks held back (folder unavailable)", held.len());
        let _ = app.emit("library:missing", serde_json::json!({ "count": held.len(), "reason": "music-dir-unavailable" }));
    }
    let ids: Vec<TrackId> = reachable.into_iter().map(|(i, _)| i).collect();
    if ids.is_empty() {
        return 0;
    }
    match guard(true, total, ids.len() + extra_pending) {
        Guard::Hold(reason) => {
            log::warn!("{} missing tracks held back ({reason})", ids.len());
            let _ = app.emit("library:missing", serde_json::json!({ "count": ids.len(), "reason": reason }));
            0
        }
        Guard::Remove => match remove_tracks(app, &ids, false) {
            Ok(r) if !r.ids.is_empty() => {
                log::info!("removed {} tracks whose files are gone", r.ids.len());
                let first: Vec<&String> = r.titles.iter().take(3).collect();
                let _ = app.emit(
                    "library:removed-missing",
                    serde_json::json!({ "count": r.ids.len(), "titles": first }),
                );
                r.ids.len()
            }
            Ok(_) => 0,
            Err(e) => {
                log::warn!("removing missing tracks failed: {e}");
                0
            }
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
    fn reachability_is_per_root() {
        let tmp = std::env::temp_dir();
        let roots = vec![tmp.clone(), std::path::PathBuf::from("Z:/unplugged/Music")];
        assert!(path_reachable(&roots, &tmp.join("x/gone.mp3").to_string_lossy()));
        assert!(!path_reachable(&roots, "Z:/unplugged/Music/a/b.mp3"));
    }

    #[test]
    fn dir_check() {
        assert!(!music_dir_ok(""));
        assert!(!music_dir_ok("Z:/definitely/not/here"));
        assert!(music_dir_ok(&std::env::temp_dir().to_string_lossy()));
    }
}
