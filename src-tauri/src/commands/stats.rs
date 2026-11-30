//! OWNER: library agent. Stats commands.
use tauri::State;

use crate::error::AppResult;
use crate::library::stats;
use crate::models::{HistoryItem, StatsOverview, StatsRange};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

#[tauri::command(async)]
pub fn stats_overview(state: S<'_>, range: StatsRange) -> AppResult<StatsOverview> {
    stats::overview(&state.db, range)
}
#[tauri::command(async)]
pub fn stats_history(state: S<'_>, limit: u32, offset: u32) -> AppResult<Vec<HistoryItem>> {
    stats::history(&state.db, limit, offset)
}
#[tauri::command(async)]
pub fn stats_clear_history(state: S<'_>) -> AppResult<()> {
    stats::clear_history(&state.db)
}
