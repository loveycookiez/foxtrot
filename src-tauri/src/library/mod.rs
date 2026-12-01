//! Library data layer (OWNER: library agent): tracks, playlists, smart playlists,
//! stats, lyrics (LRCLIB), radio/suggestions, settings persistence, covers.
//! The functions in these submodules marked SHARED are called by other modules —
//! keep their signatures stable.

pub mod files;
pub mod lyrics;
pub mod online;
pub mod playlists;
pub mod radio;
pub mod recommend;
pub mod settings;
pub mod smart;
pub mod stats;
pub mod tracks;
pub mod removal;
pub mod scan;
pub mod watcher;
