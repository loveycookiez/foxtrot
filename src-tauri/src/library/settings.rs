use crate::db::{kv_get, kv_set, Db};
use crate::error::AppResult;
use crate::models::Settings;
use crate::state::Paths;

/// SHARED (startup): load settings, filling defaults (music_dir, library_folders).
pub fn load(db: &Db, paths: &Paths) -> AppResult<Settings> {
    let raw: Option<serde_json::Value> = kv_get(db, "settings")?;
    // Settings saved before folder scanning existed have no `libraryFolders` key: start with
    // the Windows Music folder. An explicitly emptied list stays empty.
    let has_folders_key = raw.as_ref().is_some_and(|v| v.get("libraryFolders").is_some());
    let mut s: Settings = raw.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let mut dirty = false;
    if s.music_dir.trim().is_empty() {
        s.music_dir = paths.default_music_dir.to_string_lossy().into_owned();
    }
    if !has_folders_key {
        s.library_folders = vec![paths.user_music_dir.to_string_lossy().into_owned()];
        dirty = true;
    }
    if s.eq_bands.len() != 10 {
        s.eq_bands = vec![0.0; 10];
    }
    s.volume = s.volume.clamp(0.0, 1.0);
    if s.bridge_token.trim().is_empty() {
        s.bridge_token = uuid::Uuid::new_v4().simple().to_string();
        dirty = true;
    }
    if s.bridge_port == 0 {
        s.bridge_port = 47823;
    }
    if dirty {
        kv_set(db, "settings", &s)?;
    }
    Ok(s)
}

pub fn save(db: &Db, s: &Settings) -> AppResult<()> {
    kv_set(db, "settings", s)
}
