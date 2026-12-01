//! OWNER: scan agent. Folder scan and track-file commands. Signatures are the frontend contract.
use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::{ScanStatus, Track, TrackFile, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Start a scan of the library folders (no-op if one is running). Returns the status.
#[tauri::command]
pub fn library_scan(app: AppHandle, full: bool) -> AppResult<ScanStatus> {
    Ok(crate::library::scan::start(&app, full))
}

#[tauri::command]
pub fn library_scan_status() -> AppResult<ScanStatus> {
    Ok(crate::library::scan::status::get())
}

#[tauri::command(async)]
pub fn library_track_files(state: S<'_>, track_id: TrackId) -> AppResult<Vec<TrackFile>> {
    crate::library::files::list(&state.db, track_id)
}

fn emit_tracks(app: &AppHandle, ids: &[TrackId]) {
    let _ = app.emit("library:changed", serde_json::json!({ "trackIds": ids }));
}

#[tauri::command(async)]
pub fn library_set_primary_file(app: AppHandle, state: S<'_>, track_id: TrackId, file_id: i64) -> AppResult<Track> {
    let t = crate::library::files::set_primary(&state.db, track_id, file_id)?;
    emit_tracks(&app, &[track_id]);
    Ok(t)
}

/// Splits one file off into a track of its own and queues it for online matching.
#[tauri::command(async)]
pub fn library_split_file(app: AppHandle, state: S<'_>, file_id: i64) -> AppResult<Track> {
    let old: Option<TrackId> = state
        .db
        .with(|c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row("SELECT track_id FROM track_files WHERE id = ?1", [file_id], |r| r.get(0)).optional()?)
        })
        .unwrap_or(None);
    let t = crate::library::files::split(&state.db, file_id)?;
    let mut ids = vec![t.id];
    ids.extend(old);
    emit_tracks(&app, &ids);
    crate::library::online::spawn_worker(&app);
    Ok(t)
}

#[tauri::command(async)]
pub fn library_merge_tracks(app: AppHandle, state: S<'_>, target_id: TrackId, other_ids: Vec<TrackId>) -> AppResult<Track> {
    // The merged-away tracks disappear: take them out of the player first.
    let gone: Vec<TrackId> = other_ids.iter().copied().filter(|i| *i != target_id).collect();
    crate::library::removal::detach_from_player(&app, &gone);
    let t = crate::library::files::merge(&state.db, target_id, &other_ids)?;
    let mut ids = gone;
    ids.push(target_id);
    emit_tracks(&app, &ids);
    let _ = app.emit("playlists:changed", ());
    Ok(t)
}
