//! OWNER: match agent. Online-match commands. Signatures are the frontend contract.
use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::library::{online, tracks};
use crate::models::{OnlineMatch, Track, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Candidates for a track (best first). `query` = optional manual search text.
#[tauri::command]
pub async fn library_match_candidates(
    app: AppHandle,
    state: S<'_>,
    track_id: TrackId,
    query: Option<String>,
) -> AppResult<Vec<OnlineMatch>> {
    let t = tracks::get(&state.db, track_id)?;
    online::candidates(&app, &t, query.as_deref()).await
}

/// Apply a picked candidate, or clear the match with `null`.
#[tauri::command]
pub async fn library_apply_match(app: AppHandle, track_id: TrackId, candidate: Option<OnlineMatch>) -> AppResult<Track> {
    online::apply_manual(&app, track_id, candidate).await
}

/// Queue tracks for automatic matching again.
#[tauri::command]
pub fn library_rematch(app: AppHandle, state: S<'_>, track_ids: Vec<TrackId>) -> AppResult<()> {
    online::rematch(&app, &state.db, &track_ids)
}
