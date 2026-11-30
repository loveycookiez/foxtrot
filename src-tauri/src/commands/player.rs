//! OWNER: audio agent. Thin, non-blocking wrappers over `state.player`.
use tauri::State;

use crate::error::AppResult;
use crate::models::{PlayerState, RepeatMode, TrackId};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

#[tauri::command]
pub fn player_get_state(state: S<'_>) -> AppResult<PlayerState> { Ok(state.player.state()) }
/// Replace the queue with `track_ids` and start playing at `start_index`.
#[tauri::command]
pub fn player_play_tracks(state: S<'_>, track_ids: Vec<TrackId>, start_index: usize, context: Option<String>) -> AppResult<()> {
    state.player.play_tracks(track_ids, start_index, context);
    Ok(())
}
#[tauri::command]
pub fn player_toggle(state: S<'_>) -> AppResult<()> { state.player.toggle(); Ok(()) }
#[tauri::command]
pub fn player_play(state: S<'_>) -> AppResult<()> { state.player.play(); Ok(()) }
#[tauri::command]
pub fn player_pause(state: S<'_>) -> AppResult<()> { state.player.pause(); Ok(()) }
#[tauri::command]
pub fn player_stop(state: S<'_>) -> AppResult<()> { state.player.stop(); Ok(()) }
#[tauri::command]
pub fn player_next(state: S<'_>) -> AppResult<()> { state.player.next(); Ok(()) }
/// Restart current track if position > 3s, else go to previous.
#[tauri::command]
pub fn player_prev(state: S<'_>) -> AppResult<()> { state.player.prev(); Ok(()) }
#[tauri::command]
pub fn player_seek(state: S<'_>, position_ms: u64) -> AppResult<()> { state.player.seek(position_ms); Ok(()) }
#[tauri::command]
pub fn player_set_volume(state: S<'_>, volume: f32) -> AppResult<()> { state.player.set_volume(volume); Ok(()) }
#[tauri::command]
pub fn player_set_muted(state: S<'_>, muted: bool) -> AppResult<()> { state.player.set_muted(muted); Ok(()) }
#[tauri::command]
pub fn player_set_shuffle(state: S<'_>, shuffle: bool) -> AppResult<()> { state.player.set_shuffle(shuffle); Ok(()) }
#[tauri::command]
pub fn player_set_repeat(state: S<'_>, mode: RepeatMode) -> AppResult<()> { state.player.set_repeat(mode); Ok(()) }
/// Append to queue, or insert right after current if `play_next`.
#[tauri::command]
pub fn player_queue_add(state: S<'_>, track_ids: Vec<TrackId>, play_next: bool) -> AppResult<()> {
    state.player.queue_add(track_ids, play_next);
    Ok(())
}
#[tauri::command]
pub fn player_queue_remove(state: S<'_>, index: usize) -> AppResult<()> { state.player.queue_remove(index); Ok(()) }
#[tauri::command]
pub fn player_queue_move(state: S<'_>, from: usize, to: usize) -> AppResult<()> { state.player.queue_move(from, to); Ok(()) }
#[tauri::command]
pub fn player_queue_jump(state: S<'_>, index: usize) -> AppResult<()> { state.player.queue_jump(index); Ok(()) }
/// Clears everything except the current track.
#[tauri::command]
pub fn player_queue_clear(state: S<'_>) -> AppResult<()> { state.player.queue_clear(); Ok(()) }
/// `minutes: None` cancels. `end_of_track: true` = stop after current track.
#[tauri::command]
pub fn player_set_sleep_timer(state: S<'_>, minutes: Option<u32>, end_of_track: bool) -> AppResult<()> {
    state.player.set_sleep_timer(minutes, end_of_track);
    Ok(())
}
#[tauri::command]
pub fn player_list_devices(state: S<'_>) -> AppResult<Vec<String>> { Ok(state.player.list_devices()) }
/// Turn spectrum analysis on/off. While on and playing, the backend emits
/// `player:spectrum` (`number[]`, 64 log-spaced bands 0..1) at ~30 fps. Off by default.
#[tauri::command]
pub fn player_set_visualizer(state: S<'_>, enabled: bool) -> AppResult<()> {
    state.player.set_visualizer(enabled);
    Ok(())
}
