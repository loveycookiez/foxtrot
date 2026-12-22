//! YouTube account feed commands (see youtube_account/ and ARCHITECTURE.md "YouTube feed").
//! Official YouTube Data API v3 only, scope youtube.readonly. Nothing is ever written to YouTube.
use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::{YtAccountStatus, YtChannel, YtFeed, YtVideo};
use crate::state::AppState;
use crate::youtube_account as yt;

type S<'a> = State<'a, AppState>;

/// Event emitted (payload `YtFeed`) when a background feed refresh finishes.
pub const UPDATED_EVENT: &str = "youtube:updated";
/// Event emitted (payload `YtAccountStatus`) when sign-in finishes, fails or is cancelled.
pub const STATUS_EVENT: &str = "youtube:status";

#[tauri::command]
pub async fn youtube_status(state: S<'_>) -> AppResult<YtAccountStatus> {
    yt::status(&state).await
}

/// Opens Google sign-in in the system browser and waits (up to 5 minutes) for the loopback
/// redirect. Returns the new status; errors if the user denied access or it timed out.
#[tauri::command]
pub async fn youtube_sign_in(app: AppHandle, state: S<'_>) -> AppResult<YtAccountStatus> {
    yt::sign_in(app, &state).await
}

#[tauri::command]
pub async fn youtube_sign_in_cancel() -> AppResult<()> {
    yt::sign_in_cancel();
    Ok(())
}

/// Revokes the token at Google (best effort), deletes it, and clears all cached YouTube data.
#[tauri::command]
pub async fn youtube_sign_out(state: S<'_>) -> AppResult<()> {
    yt::sign_out(&state).await
}

/// The feed, cached for 1 h. A stale cache is returned at once and refreshed in the background
/// (`youtube:updated`); `refresh = true` (or no cache) fetches before returning.
#[tauri::command]
pub async fn youtube_feed(app: AppHandle, state: S<'_>, refresh: bool) -> AppResult<YtFeed> {
    yt::feed(app, &state, refresh).await
}

/// All subscriptions with their included flag.
#[tauri::command]
pub async fn youtube_channels(state: S<'_>) -> AppResult<Vec<YtChannel>> {
    yt::channels(&state).await
}

#[tauri::command]
pub async fn youtube_set_channel_included(state: S<'_>, channel_id: String, included: bool) -> AppResult<()> {
    yt::set_channel_included(&state, &channel_id, included)
}

/// Items of one of the user's playlists (music filter not applied).
#[tauri::command]
pub async fn youtube_playlist_items(state: S<'_>, playlist_id: String) -> AppResult<Vec<YtVideo>> {
    yt::playlist_items(&state, &playlist_id).await
}
