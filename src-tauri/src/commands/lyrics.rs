//! OWNER: library agent. Lyrics commands.
use tauri::State;

use crate::error::AppResult;
use crate::library::{lyrics, tracks};
use crate::models::{Lyrics, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Cached/embedded lyrics are always returned; the network is used only when
/// `settings.lyrics_auto_fetch` is on or `force` is set.
#[tauri::command]
pub async fn lyrics_get(state: S<'_>, track_id: TrackId, force: bool) -> AppResult<Option<Lyrics>> {
    lyrics::set_tools_dir(state.paths.tools_dir.clone());
    let db = state.db.clone();
    let track = tracks::get(&db, track_id)?;
    let auto = state.settings.read().lyrics_auto_fetch;
    if auto || force {
        lyrics::get_or_fetch(&db, &track, force).await
    } else {
        lyrics::get_cached_or_embedded(&db, &track).await
    }
}
/// `text` may be LRC (with [mm:ss.xx] tags → synced) or plain text.
#[tauri::command(async)]
pub fn lyrics_save(state: S<'_>, track_id: TrackId, text: String) -> AppResult<Lyrics> {
    tracks::get(&state.db, track_id)?;
    lyrics::save_manual(&state.db, track_id, &text)
}
#[tauri::command(async)]
pub fn lyrics_set_offset(state: S<'_>, track_id: TrackId, offset_ms: i64) -> AppResult<()> {
    tracks::get(&state.db, track_id)?;
    lyrics::set_offset(&state.db, track_id, offset_ms)
}
/// Search all lyrics providers for a track. `query` overrides the "artist title" search
/// text. Results sorted by score (best first).
#[tauri::command]
pub async fn lyrics_search(state: S<'_>, track_id: TrackId, query: Option<String>) -> AppResult<Vec<crate::models::LyricsCandidate>> {
    lyrics::set_tools_dir(state.paths.tools_dir.clone());
    let db = state.db.clone();
    let track = tracks::get(&db, track_id)?;
    Ok(lyrics::search_all(&db, &track, query.as_deref()).await)
}
/// Store a chosen search candidate as the track's lyrics (source = candidate.source).
#[tauri::command]
pub fn lyrics_apply(state: S<'_>, track_id: TrackId, candidate: crate::models::LyricsCandidate) -> AppResult<Lyrics> {
    tracks::get(&state.db, track_id)?;
    lyrics::apply_candidate(&state.db, track_id, &candidate)
}
