//! Update checker commands (thin wrappers over `crate::updater`). Check/notify only.
use tauri::AppHandle;

use crate::error::AppResult;
use crate::models::{UpdateStatus, VersionInfo};

#[tauri::command]
pub fn updates_status() -> UpdateStatus {
    crate::updater::status()
}

/// Manual check (works in debug builds too).
#[tauri::command]
pub async fn updates_check(app: AppHandle) -> UpdateStatus {
    crate::updater::check(&app, true).await
}

#[tauri::command]
pub async fn updates_install(app: AppHandle) -> AppResult<()> {
    crate::updater::install(&app).await
}

#[tauri::command]
pub fn updates_skip(app: AppHandle, version: Option<String>) -> UpdateStatus {
    crate::updater::skip(&app, version)
}

#[tauri::command]
pub fn app_version_info() -> VersionInfo {
    crate::updater::version_info()
}
