//! Tauri command handlers. Each file is owned by one agent (see ARCHITECTURE.md).
//! Command names and argument names are the frontend contract: JS passes args in
//! camelCase (e.g. `trackIds`) which Tauri maps to snake_case params.

pub mod download;
pub mod matching;
pub mod library;
pub mod lyrics;
pub mod player;
pub mod playlists;
pub mod radio;
pub mod recommend;
pub mod scan;
pub mod settings;
pub mod stats;
pub mod updates;
pub mod window;
pub mod youtube;
