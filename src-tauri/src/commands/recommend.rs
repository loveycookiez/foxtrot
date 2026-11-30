//! Recommendation commands (see library/recommend and ARCHITECTURE.md "Recommendations").
use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::library::recommend;
use crate::models::{RecommendationFeed, TasteProfile};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Event emitted (payload `RecommendationFeed`) when a background refresh finishes.
pub const UPDATED_EVENT: &str = "recommend:updated";

/// The recommendation feed, cached for 12 h in kv `rec_feed`. A stale cache is returned
/// immediately and refreshed in the background (`recommend:updated`); `refresh = true`
/// (or no cache yet) builds a new feed before returning.
#[tauri::command]
pub async fn recommend_feed(app: AppHandle, state: S<'_>, refresh: bool) -> AppResult<RecommendationFeed> {
    let db = state.db.clone();
    recommend::get_feed(db, refresh, move |feed| {
        let _ = app.emit(UPDATED_EVENT, feed);
    })
    .await
}

/// `action`: "notInterested" | "dislikeArtist" | "got" | "undo".
#[tauri::command(async)]
pub fn recommend_feedback(state: S<'_>, id: String, artist: String, action: String) -> AppResult<()> {
    recommend::feedback::record(&state.db, &id, &artist, &action)
}

/// Fresh preview URL for a recommendation id (cached feed URLs expire within minutes).
#[tauri::command]
pub async fn recommend_preview_url(id: String) -> AppResult<Option<String>> {
    recommend::fresh_preview_url(&id).await
}

#[tauri::command(async)]
pub fn recommend_profile(state: S<'_>) -> AppResult<TasteProfile> {
    recommend::profile(&state.db)
}
