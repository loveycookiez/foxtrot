//! OWNER: library agent (may be refined).
use std::collections::HashMap;

use tauri::{Emitter, State};

use crate::error::AppResult;
use crate::library;
use crate::models::Settings;
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

#[tauri::command]
pub fn settings_get(state: S<'_>) -> AppResult<Settings> {
    Ok(state.settings.read().clone())
}

/// Persists, applies to the player, and emits `settings:changed` (to all windows).
#[tauri::command]
pub fn settings_update(app: tauri::AppHandle, state: S<'_>, settings: Settings) -> AppResult<Settings> {
    let mut s = settings;
    s.volume = s.volume.clamp(0.0, 1.0);
    if s.eq_bands.len() != 10 {
        s.eq_bands.resize(10, 0.0);
    }
    if s.music_dir.trim().is_empty() {
        s.music_dir = state.paths.default_music_dir.to_string_lossy().into_owned();
    }
    // The UI may hold a stale copy; never let it blank or change the pairing token.
    s.bridge_token = state.settings.read().bridge_token.clone();
    if s.bridge_port == 0 {
        s.bridge_port = 47823;
    }
    library::settings::save(&state.db, &s)?;
    *state.settings.write() = s.clone();
    crate::allow_asset_dirs(&app, &state.paths, &s.music_dir);
    state.player.apply_settings(&s);
    let _ = app.emit("settings:changed", &s);
    Ok(s)
}

/// Useful paths for the Settings UI ("open data folder", etc.).
#[tauri::command]
pub fn app_paths(state: S<'_>) -> AppResult<HashMap<String, String>> {
    let p = &state.paths;
    let mut m = HashMap::new();
    m.insert("appData".into(), p.app_data.to_string_lossy().into_owned());
    m.insert("covers".into(), p.covers_dir.to_string_lossy().into_owned());
    m.insert("tools".into(), p.tools_dir.to_string_lossy().into_owned());
    m.insert("musicDir".into(), state.settings.read().music_dir.clone());
    m.insert("version".into(), env!("CARGO_PKG_VERSION").into());
    Ok(m)
}
