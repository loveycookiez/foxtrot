//! OWNER: library agent. Playlist commands.
use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::library::{playlists as pl, smart};
use crate::models::{Playlist, PlaylistDetail, PlaylistId, PlaylistPatch, SmartRules, Track, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

fn changed(app: &AppHandle) {
    let _ = app.emit("playlists:changed", ());
}

/// Ordered by pinned desc, position asc. Seeds the default smart playlists on first call.
#[tauri::command(async)]
pub fn playlist_list(state: S<'_>) -> AppResult<Vec<Playlist>> {
    pl::list(&state.db)
}
/// Smart playlists are evaluated on each call.
#[tauri::command(async)]
pub fn playlist_get(state: S<'_>, id: PlaylistId) -> AppResult<PlaylistDetail> {
    pl::get(&state.db, id)
}
#[tauri::command(async)]
pub fn playlist_create(app: AppHandle, state: S<'_>, name: String, description: Option<String>, smart_rules: Option<SmartRules>) -> AppResult<Playlist> {
    let p = pl::create(&state.db, &name, description.as_deref(), smart_rules.as_ref())?;
    changed(&app);
    Ok(p)
}
#[tauri::command(async)]
pub fn playlist_update(app: AppHandle, state: S<'_>, id: PlaylistId, patch: PlaylistPatch) -> AppResult<Playlist> {
    let p = pl::update(&state.db, id, &patch)?;
    changed(&app);
    Ok(p)
}
/// `source` = local image path, http(s) URL or `data:image/..;base64,..`; None clears the cover.
#[tauri::command]
pub async fn playlist_set_cover(app: AppHandle, state: S<'_>, id: PlaylistId, source: Option<String>) -> AppResult<Playlist> {
    let raw = match &source {
        Some(s) => Some(crate::library::tracks::load_image_source(s).await?),
        None => None,
    };
    let db = state.db.clone();
    let covers = state.paths.covers_dir.clone();
    let p = tokio::task::spawn_blocking(move || pl::set_cover(&db, &covers, id, raw.as_deref()))
        .await
        .map_err(|e| crate::error::AppError::Other(e.to_string()))??;
    changed(&app);
    Ok(p)
}
#[tauri::command(async)]
pub fn playlist_delete(app: AppHandle, state: S<'_>, id: PlaylistId) -> AppResult<()> {
    pl::delete(&state.db, id)?;
    changed(&app);
    Ok(())
}
#[tauri::command(async)]
pub fn playlist_duplicate(app: AppHandle, state: S<'_>, id: PlaylistId) -> AppResult<Playlist> {
    let p = pl::duplicate(&state.db, id)?;
    changed(&app);
    Ok(p)
}
#[tauri::command(async)]
pub fn playlist_add_tracks(app: AppHandle, state: S<'_>, id: PlaylistId, track_ids: Vec<TrackId>) -> AppResult<()> {
    pl::add_tracks(&state.db, id, &track_ids)?;
    changed(&app);
    Ok(())
}
/// `positions` are 0-based indexes in the playlist.
#[tauri::command(async)]
pub fn playlist_remove_tracks(app: AppHandle, state: S<'_>, id: PlaylistId, positions: Vec<usize>) -> AppResult<()> {
    pl::remove_tracks(&state.db, id, &positions)?;
    changed(&app);
    Ok(())
}
#[tauri::command(async)]
pub fn playlist_move_track(app: AppHandle, state: S<'_>, id: PlaylistId, from: usize, to: usize) -> AppResult<()> {
    pl::move_track(&state.db, id, from, to)?;
    changed(&app);
    Ok(())
}
/// New sidebar order (all playlist ids).
#[tauri::command(async)]
pub fn playlist_reorder(app: AppHandle, state: S<'_>, ids: Vec<PlaylistId>) -> AppResult<()> {
    pl::reorder(&state.db, &ids)?;
    changed(&app);
    Ok(())
}
#[tauri::command(async)]
pub fn playlist_preview_smart(state: S<'_>, rules: SmartRules) -> AppResult<Vec<Track>> {
    smart::evaluate(&state.db, &rules)
}
#[tauri::command(async)]
pub fn playlist_export_m3u(state: S<'_>, id: PlaylistId, path: String) -> AppResult<()> {
    pl::export_m3u(&state.db, id, &path)
}
/// Imports an .m3u/.m3u8 — matches entries to library tracks by path, then by title/artist.
#[tauri::command(async)]
pub fn playlist_import_m3u(app: AppHandle, state: S<'_>, path: String) -> AppResult<Playlist> {
    let p = pl::import_m3u(&state.db, &path)?;
    changed(&app);
    Ok(p)
}
