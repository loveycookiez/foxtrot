use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::audio::PlayerHandle;
use crate::db::Db;
use crate::download::DownloadManager;
use crate::models::Settings;

#[derive(Debug, Clone)]
pub struct Paths {
    /// %APPDATA%/app.foxtrot.player
    pub app_data: PathBuf,
    pub db_file: PathBuf,
    /// Cover images: <app_data>/covers/<name>.jpg  (served to UI via asset protocol)
    pub covers_dir: PathBuf,
    /// yt-dlp.exe, ffmpeg.exe, ffprobe.exe live here.
    pub tools_dir: PathBuf,
    /// Scratch space for in-progress downloads.
    pub temp_dir: PathBuf,
    /// Default music dir (<User Music>/Foxtrot), used when settings.music_dir is empty.
    pub default_music_dir: PathBuf,
    /// The Windows Music folder (FOLDERID_Music), the default library folder to scan.
    pub user_music_dir: PathBuf,
}

pub type SharedSettings = Arc<RwLock<Settings>>;

/// Managed Tauri state: access in commands via `state: tauri::State<'_, AppState>`.
pub struct AppState {
    pub db: Db,
    pub paths: Paths,
    pub settings: SharedSettings,
    pub player: PlayerHandle,
    pub downloads: DownloadManager,
}
