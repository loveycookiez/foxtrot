//! OWNER: library agent. Radio commands.
use tauri::State;

use crate::error::AppResult;
use crate::library::radio;
use crate::models::{SuggestedTrack, Track, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Local "radio": library tracks similar to the seed (same artist, genre, year range,
/// co-listened in history), shuffled with weighting. Seed track first.
#[tauri::command(async)]
pub fn radio_from_track(state: S<'_>, track_id: TrackId, limit: u32) -> AppResult<Vec<Track>> {
    radio::from_track(&state.db, track_id, limit)
}
/// Online suggestions not necessarily in the library (Deezer related artists / top tracks,
/// no API key). Marks ones already in library via `library_track_id`.
#[tauri::command]
pub async fn radio_suggestions(state: S<'_>, track_id: TrackId, limit: u32) -> AppResult<Vec<SuggestedTrack>> {
    let db = state.db.clone();
    radio::suggestions(&db, track_id, limit).await
}
