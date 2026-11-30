use crate::db::{kv_get, kv_set, Db};
use crate::error::AppResult;
use crate::models::Settings;
use crate::state::Paths;

/// SHARED (startup): load settings, filling defaults (music_dir).
pub fn load(db: &Db, paths: &Paths) -> AppResult<Settings> {
    let mut s: Settings = kv_get(db, "settings")?.unwrap_or_default();
    if s.music_dir.trim().is_empty() {
        s.music_dir = paths.default_music_dir.to_string_lossy().into_owned();
    }
    if s.eq_bands.len() != 10 {
        s.eq_bands = vec![0.0; 10];
    }
    s.volume = s.volume.clamp(0.0, 1.0);
    if s.bridge_token.trim().is_empty() {
        s.bridge_token = uuid::Uuid::new_v4().simple().to_string();
        kv_set(db, "settings", &s)?;
    }
    if s.bridge_port == 0 {
        s.bridge_port = 47823;
    }
    Ok(s)
}

pub fn save(db: &Db, s: &Settings) -> AppResult<()> {
    kv_set(db, "settings", s)
}
