//! OWNER: download agent. Thin command layer over `state.downloads`.
use tauri::State;

use crate::download::sources;
use crate::error::AppResult;
use crate::models::{DownloadJob, DownloadRequest, ResolvedInput, SearchResult, SearchSource, ToolsStatus};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// `input` = YouTube / YT Music / SoundCloud / Spotify URL (track, playlist, album) or
/// free text like "Daft Punk - One More Time". Returns normalized metadata; does not download.
#[tauri::command]
pub async fn download_resolve(state: S<'_>, input: String) -> AppResult<ResolvedInput> {
    let ctx = state.downloads.ctx();
    sources::resolve(&ctx, &input).await
}

#[tauri::command]
pub async fn download_search(state: S<'_>, query: String, source: SearchSource, limit: Option<u32>) -> AppResult<Vec<SearchResult>> {
    let ctx = state.downloads.ctx();
    sources::search(&ctx, query.trim(), source, limit.unwrap_or(10)).await
}

/// Returns job ids.
#[tauri::command]
pub async fn download_enqueue(state: S<'_>, requests: Vec<DownloadRequest>) -> AppResult<Vec<String>> {
    state.downloads.enqueue(requests)
}

#[tauri::command]
pub async fn download_list_jobs(state: S<'_>) -> AppResult<Vec<DownloadJob>> {
    Ok(state.downloads.list())
}

#[tauri::command]
pub async fn download_cancel(state: S<'_>, job_id: String) -> AppResult<()> {
    state.downloads.cancel(&job_id)
}

#[tauri::command]
pub async fn download_retry(state: S<'_>, job_id: String) -> AppResult<()> {
    state.downloads.retry(&job_id)
}

/// Resolve a NeedsReview job by choosing one of its candidates (or any URL).
#[tauri::command]
pub async fn download_pick_candidate(state: S<'_>, job_id: String, url: String) -> AppResult<()> {
    state.downloads.pick_candidate(&job_id, &url)
}

/// Removes Done / Failed / Cancelled / Skipped jobs.
#[tauri::command]
pub async fn download_clear_finished(state: S<'_>) -> AppResult<()> {
    state.downloads.clear_finished()
}

#[tauri::command]
pub async fn tools_status(state: S<'_>) -> AppResult<ToolsStatus> {
    Ok(state.downloads.tools_status().await)
}

/// Install or update yt-dlp and ffmpeg into tools_dir. Emits `tools:progress`.
#[tauri::command]
pub async fn tools_install(state: S<'_>) -> AppResult<ToolsStatus> {
    state.downloads.tools_install().await
}
