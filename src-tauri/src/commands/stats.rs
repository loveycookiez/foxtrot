//! OWNER: library agent. Stats commands.
use tauri::State;

use crate::error::AppResult;
use crate::library::stats;
use crate::models::{HistoryItem, MonthStat, PeriodCompare, StatsOverview, StatsRange};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

#[tauri::command(async)]
pub fn stats_overview(state: S<'_>, range: StatsRange, from: Option<String>, to: Option<String>) -> AppResult<StatsOverview> {
    // `from`/`to` ("YYYY-MM-DD", inclusive, local time) replace the rolling window when given.
    let bounds = stats::parse_bounds(from.as_deref(), to.as_deref())?;
    stats::overview_between(&state.db, range, bounds)
}
#[tauri::command(async)]
pub fn stats_months(state: S<'_>) -> AppResult<Vec<MonthStat>> {
    stats::months(&state.db)
}
#[tauri::command(async)]
pub fn stats_compare(state: S<'_>, from: String, to: String, prev_from: Option<String>, prev_to: Option<String>) -> AppResult<PeriodCompare> {
    let (f, t) = (stats::parse_day(&from)?, stats::parse_day(&to)?);
    let prev = match (prev_from.as_deref(), prev_to.as_deref()) {
        (Some(a), Some(b)) => Some((stats::parse_day(a)?, stats::parse_day(b)?)),
        _ => None,
    };
    stats::compare(&state.db, f, t, prev)
}
#[tauri::command(async)]
pub fn stats_history(state: S<'_>, limit: u32, offset: u32) -> AppResult<Vec<HistoryItem>> {
    stats::history(&state.db, limit, offset)
}
#[tauri::command(async)]
pub fn stats_clear_history(state: S<'_>) -> AppResult<()> {
    stats::clear_history(&state.db)
}
