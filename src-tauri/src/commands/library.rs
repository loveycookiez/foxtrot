//! OWNER: library agent. Track library commands.
use serde_json::json;
use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::library::{removal, tracks};
use crate::models::{AlbumSummary, ArtistSummary, Track, TrackId, TrackPatch, TrackQuery};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

fn joined<T>(r: Result<AppResult<T>, tokio::task::JoinError>) -> AppResult<T> {
    r.map_err(|e| AppError::Other(e.to_string()))?
}

fn emit_changed(app: &AppHandle, ids: &[TrackId]) {
    let _ = app.emit("library:changed", json!({ "trackIds": ids }));
}

#[tauri::command(async)]
pub fn library_list_tracks(state: S<'_>, query: TrackQuery) -> AppResult<Vec<Track>> {
    tracks::list(&state.db, &query)
}

#[tauri::command(async)]
pub fn library_get_track(state: S<'_>, id: TrackId) -> AppResult<Track> {
    tracks::get(&state.db, id)
}

/// Updates the DB. Downloaded tracks also get their file tags rewritten (failure is logged); tracks
/// found by the folder scan are database-only: their files are never modified.
#[tauri::command]
pub async fn library_update_track(app: AppHandle, state: S<'_>, id: TrackId, patch: TrackPatch) -> AppResult<Track> {
    let db = state.db.clone();
    let t = joined(
        tokio::task::spawn_blocking(move || {
            let t = tracks::update_user(&db, id, &patch)?;
            if tracks::is_local(&t) {
                return tracks::get(&db, id);
            }
            match tracks::write_tags(&t) {
                Ok(()) => {
                    if let Ok(md) = std::fs::metadata(&t.path) {
                        let _ = db.with(|c| {
                            c.execute("UPDATE tracks SET file_size = ?1 WHERE id = ?2", rusqlite::params![md.len() as i64, id])?;
                            c.execute(
                                "UPDATE track_files SET file_size = ?1, mtime_ms = ?2 WHERE path = ?3",
                                rusqlite::params![md.len() as i64, crate::library::scan::walk::mtime_ms(&md), t.path],
                            )?;
                            Ok(())
                        });
                    }
                }
                Err(e) => log::warn!("could not write tags for {}: {e}", t.path),
            }
            tracks::get(&db, id)
        })
        .await,
    )?;
    emit_changed(&app, &[id]);
    Ok(t)
}

#[tauri::command]
pub async fn library_delete_tracks(app: AppHandle, ids: Vec<TrackId>, delete_files: bool) -> AppResult<()> {
    let r = joined(tokio::task::spawn_blocking(move || removal::remove_tracks(&app, &ids, delete_files)).await)?;
    if !r.failed.is_empty() {
        return Err(AppError::Other(format!(
            "Removed from library, but {} file(s) could not be deleted (in use by another program?): {}",
            r.failed.len(),
            r.failed.join(", ")
        )));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn library_set_favorite(app: AppHandle, state: S<'_>, id: TrackId, favorite: bool) -> AppResult<()> {
    tracks::set_favorite(&state.db, id, favorite)?;
    emit_changed(&app, &[id]);
    Ok(())
}

#[tauri::command(async)]
pub fn library_list_artists(state: S<'_>) -> AppResult<Vec<ArtistSummary>> {
    tracks::artists(&state.db)
}

#[tauri::command(async)]
pub fn library_list_albums(state: S<'_>, artist: Option<String>) -> AppResult<Vec<AlbumSummary>> {
    tracks::albums(&state.db, artist.as_deref())
}

/// `source` = local image path or http(s) URL. Saves into the covers dir; embeds into the file only for downloaded tracks (never for scanned ones).
#[tauri::command]
pub async fn library_set_cover(app: AppHandle, state: S<'_>, id: TrackId, source: String) -> AppResult<Track> {
    let raw = tracks::load_image_source(&source).await?;
    let db = state.db.clone();
    let covers = state.paths.covers_dir.clone();
    let t = joined(tokio::task::spawn_blocking(move || tracks::apply_cover(&db, &covers, id, &raw)).await)?;
    // Remote https source: remember it for Discord presence; local file: clear it.
    let remote = source.starts_with("https://").then_some(source.as_str());
    let t = tracks::set_cover_url(&state.db, id, remote).unwrap_or(t);
    emit_changed(&app, &[id]);
    Ok(t)
}

/// Returns ids of tracks whose files no longer exist.
#[tauri::command(async)]
pub fn library_find_missing(state: S<'_>) -> AppResult<Vec<TrackId>> {
    tracks::find_missing(&state.db)
}
