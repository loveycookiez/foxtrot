//! Shared data types. This file is the CONTRACT between backend modules and the
//! frontend (`src/lib/api/types.ts` mirrors it). All structs serialize as camelCase.
//! Do not rename/remove fields without updating ARCHITECTURE.md and types.ts.

use serde::{Deserialize, Serialize};

pub type TrackId = i64;
pub type PlaylistId = i64;

// ───────────────────────────── Library ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub duration_ms: u64,
    /// Absolute path of the audio file.
    pub path: String,
    /// Absolute path of the cover image (jpg/png) inside the app covers dir, if any.
    pub cover_path: Option<String>,
    /// Remote https cover (for Discord presence). Empty string = looked up, none found.
    #[serde(default)]
    pub cover_url: Option<String>,
    /// "youtube" | "soundcloud" | "spotify" | "manual"
    pub source: Option<String>,
    pub source_url: Option<String>,
    pub isrc: Option<String>,
    /// Integrated loudness in LUFS (EBU R128), used for normalization.
    pub loudness_lufs: Option<f32>,
    pub favorite: bool,
    pub play_count: u32,
    pub skip_count: u32,
    /// Unix epoch milliseconds.
    pub last_played: Option<i64>,
    /// Unix epoch milliseconds.
    pub added_at: i64,
    pub file_size: u64,
    /// File extension / codec, e.g. "opus", "m4a", "mp3", "flac".
    pub format: String,
    pub bitrate_kbps: Option<u32>,
}

/// Used by the download module to insert a finished download.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NewTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub duration_ms: u64,
    pub path: String,
    pub cover_path: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    pub source: Option<String>,
    pub source_url: Option<String>,
    pub isrc: Option<String>,
    pub loudness_lufs: Option<f32>,
    pub file_size: u64,
    pub format: String,
    pub bitrate_kbps: Option<u32>,
}

/// Partial update; `None` = leave unchanged.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackPatch {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TrackSort {
    #[default]
    AddedDesc,
    AddedAsc,
    Title,
    Artist,
    Album,
    Duration,
    PlayCount,
    LastPlayed,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackQuery {
    /// Free-text search over title/artist/album/genre.
    pub search: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub favorites_only: bool,
    pub sort: TrackSort,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub name: String,
    pub track_count: u32,
    pub cover_path: Option<String>,
    pub total_plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub name: String,
    pub artist: String,
    pub year: Option<i32>,
    pub track_count: u32,
    pub cover_path: Option<String>,
}

// ───────────────────────────── Playlists ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub description: Option<String>,
    pub cover_path: Option<String>,
    /// Smart playlists have rules and no manual track list.
    pub smart_rules: Option<SmartRules>,
    pub track_count: u32,
    pub duration_ms: u64,
    pub pinned: bool,
    /// Sidebar ordering.
    pub position: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub cover_path: Option<String>,
    pub smart_rules: Option<SmartRules>,
    pub pinned: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SmartRules {
    /// true = all rules must match, false = any rule.
    pub match_all: bool,
    pub rules: Vec<SmartRule>,
    pub sort: TrackSort,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartRule {
    /// "title" | "artist" | "album" | "genre" | "year" | "playCount" | "skipCount" |
    /// "favorite" | "addedDaysAgo" | "lastPlayedDaysAgo" | "durationSec" | "source"
    pub field: String,
    /// "contains" | "notContains" | "is" | "isNot" | "gt" | "lt" | "startsWith"
    pub op: String,
    pub value: serde_json::Value,
}

// ───────────────────────────── Player ─────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
    Loading,
}

/// Emitted as `player:state` whenever anything other than position changes.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub status: PlaybackStatus,
    pub current: Option<Track>,
    /// Index into `queue` of the current track.
    pub queue_index: Option<usize>,
    /// True when Previous would go to another song (history or queue), not just restart.
    #[serde(default)]
    pub can_go_back: bool,
    /// Full queue in play order (after shuffle).
    pub queue: Vec<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    /// 0.0..=1.0
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// Remaining sleep timer in ms, if any.
    pub sleep_timer_ms: Option<u64>,
    pub sleep_at_end_of_track: bool,
    /// Where the queue came from, e.g. "playlist:12", "library", "radio:5".
    pub context: Option<String>,
    pub output_device: Option<String>,
}

/// Emitted as `player:position` roughly 4x per second while playing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionUpdate {
    pub position_ms: u64,
    pub duration_ms: u64,
}

/// Recorded by the player when a track stops being the current track.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecord {
    pub track_id: TrackId,
    /// Unix epoch ms when playback started.
    pub started_at: i64,
    pub listened_ms: u64,
    /// true if listened >= 50% or >= 4 minutes (counts as a play).
    pub completed: bool,
    /// true if user skipped before 30s / 50%.
    pub skipped: bool,
    pub context: Option<String>,
}

// ───────────────────────────── Stats ─────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum StatsRange {
    Week,
    Month,
    Year,
    AllTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackStat {
    pub track: Track,
    pub plays: u32,
    pub listened_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistStat {
    pub artist: String,
    pub plays: u32,
    pub listened_ms: u64,
    pub cover_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayStat {
    /// "YYYY-MM-DD" local date.
    pub date: String,
    pub listened_ms: u64,
    pub plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsOverview {
    pub range: StatsRange,
    pub total_listened_ms: u64,
    pub total_plays: u32,
    pub total_skips: u32,
    pub unique_tracks: u32,
    pub unique_artists: u32,
    pub top_tracks: Vec<TrackStat>,
    pub top_artists: Vec<ArtistStat>,
    pub top_genres: Vec<(String, u32)>,
    /// 24 entries, listened ms per local hour of day.
    pub by_hour: Vec<u64>,
    /// 7 entries Mon..Sun, listened ms per weekday.
    pub by_weekday: Vec<u64>,
    pub by_day: Vec<DayStat>,
    /// Consecutive days (ending today) with at least one play.
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub library_track_count: u32,
    pub library_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub track: Track,
    pub played_at: i64,
    pub listened_ms: u64,
    pub completed: bool,
    pub skipped: bool,
}

// ───────────────────────────── Lyrics ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub track_id: TrackId,
    pub synced: Option<Vec<LyricLine>>,
    pub plain: Option<String>,
    pub instrumental: bool,
    /// "lrclib" | "embedded" | "manual" | ...
    pub source: String,
    /// User-adjustable offset applied to synced lyrics.
    pub offset_ms: i64,
}

/// One search hit from a lyrics provider (manual "search lyrics" picker).
/// Carries the full text so applying it needs no second fetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsCandidate {
    /// Provider id: "lrclib" | "netease" | "kugou" | "youtube" | ...
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// Raw LRC text when the hit is time-synced.
    pub synced_lrc: Option<String>,
    pub plain: Option<String>,
    pub instrumental: bool,
    /// 0.0..=1.0 match confidence against the track (title/artist/duration).
    pub score: f32,
}

// ───────────────────────────── Radio / suggestions ─────────────────────────────

/// A song that is not (necessarily) in the library; can be sent to the downloader.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub cover_url: Option<String>,
    pub isrc: Option<String>,
    /// If already in library.
    pub library_track_id: Option<TrackId>,
}

// ───────────────────────────── Downloads ─────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SearchSource {
    Youtube,
    YoutubeMusic,
    Soundcloud,
    Spotify,
}

/// A raw search hit from a source (for the manual search UI).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub source: SearchSource,
    pub url: String,
    pub title: String,
    /// Channel / uploader / artist.
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub view_count: Option<u64>,
    pub isrc: Option<String>,
}

/// Normalized track metadata resolved from any input (URL or "artist - title").
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub genre: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub cover_url: Option<String>,
    /// Where the metadata came from: "spotify" | "youtube" | "soundcloud" | "deezer" | "query"
    pub origin: String,
    /// Direct audio URL if the input itself is downloadable (YouTube/SoundCloud link).
    /// None => must be matched on YouTube.
    pub audio_url: Option<String>,
    /// Library track id if this song already exists (duplicate detection).
    pub existing_track_id: Option<TrackId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedInput {
    /// "track" | "playlist" | "album" | "search"
    pub kind: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub items: Vec<ResolvedTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub track: ResolvedTrack,
    /// Optional playlist to add the finished track to.
    pub add_to_playlist: Option<PlaylistId>,
    /// If set, skip matching and download exactly this URL.
    pub force_url: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    Queued,
    Matching,
    /// Match confidence below auto-accept threshold; user must pick a candidate.
    NeedsReview,
    Downloading,
    Processing,
    Done,
    Failed,
    Cancelled,
    /// Track already in library.
    Skipped,
}

/// A candidate YouTube (or other) match with a confidence score.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchCandidate {
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration_ms: Option<u64>,
    pub thumbnail_url: Option<String>,
    /// 0.0..=1.0
    pub score: f32,
    /// Human-readable reasons, e.g. ["duration +2s", "official channel", "penalty: live"].
    pub reasons: Vec<String>,
}

/// Emitted as `download:job` on every change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJob {
    pub id: String,
    pub request: DownloadRequest,
    pub status: DownloadStatus,
    /// 0.0..=1.0
    pub progress: f32,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub error: Option<String>,
    pub chosen: Option<MatchCandidate>,
    pub candidates: Vec<MatchCandidate>,
    pub track_id: Option<TrackId>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
    pub yt_dlp_version: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub installing: bool,
}

/// Emitted as `tools:progress` while installing/updating yt-dlp/ffmpeg.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsProgress {
    pub tool: String,
    pub progress: f32,
    pub message: String,
}

// ───────────────────────────── Settings ─────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum AudioFormat {
    #[default]
    Opus,
    M4a,
    Mp3,
    Flac,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // Library / downloads
    pub music_dir: String,
    /// Remove tracks from the library when their files are deleted outside the app.
    pub remove_missing_tracks: bool,
    pub download_format: AudioFormat,
    /// Only for mp3: 128 | 192 | 256 | 320
    pub mp3_bitrate: u32,
    /// Placeholders: {artist} {title} {album} {year} {track}
    pub filename_template: String,
    pub concurrent_downloads: u8,
    /// Matches with score >= this are downloaded automatically.
    pub match_auto_accept: f32,
    /// Matches with score < this are rejected outright (job fails with candidates for review).
    pub match_min_score: f32,
    pub prefer_youtube_music: bool,
    pub skip_duplicates: bool,
    pub embed_cover: bool,
    pub embed_lyrics: bool,
    pub spotify_client_id: String,
    pub spotify_client_secret: String,

    // Playback
    pub volume: f32,
    pub crossfade_ms: u32,
    pub gapless: bool,
    pub normalize: bool,
    /// Target loudness for normalization, LUFS.
    pub normalize_target_lufs: f32,
    pub eq_enabled: bool,
    /// 10 bands: 31, 62, 125, 250, 500, 1k, 2k, 4k, 8k, 16k Hz; gain dB -12..=12
    pub eq_bands: Vec<f32>,
    pub eq_preamp_db: f32,
    pub eq_preset: String,
    pub output_device: Option<String>,
    pub resume_on_start: bool,
    /// Fade in/out on play/pause, ms.
    pub fade_on_pause_ms: u32,

    // Lyrics
    pub lyrics_auto_fetch: bool,
    /// Lyrics providers tried in order for automatic fetching. Known ids:
    /// "lrclib", "netease", "kugou", "youtube" (captions of the source video).
    pub lyrics_providers: Vec<String>,

    // Integrations
    pub discord_presence: bool,
    pub discord_client_id: String,
    pub media_controls: bool,
    pub close_to_tray: bool,
    pub notify_on_track_change: bool,
    /// Local HTTP API used by the browser extension.
    pub bridge_enabled: bool,
    pub bridge_port: u16,
    /// Shared secret the extension sends in `X-Foxtrot-Token` (generated on first run).
    pub bridge_token: String,

    // Appearance
    /// "dark" | "light" | "system"
    pub theme: String,
    /// CSS color, or "auto" = derived from current cover art.
    pub accent_color: String,
    pub compact_mode: bool,
    /// Opaque UI layout blob owned by the frontend (panel order, sizes, columns...).
    pub ui_layout: serde_json::Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_dir: String::new(), // filled at startup with <Music>/Foxtrot
            remove_missing_tracks: true,
            download_format: AudioFormat::Opus,
            mp3_bitrate: 320,
            filename_template: "{artist} - {title}".into(),
            concurrent_downloads: 3,
            match_auto_accept: 0.78,
            match_min_score: 0.45,
            prefer_youtube_music: true,
            skip_duplicates: true,
            embed_cover: true,
            embed_lyrics: true,
            spotify_client_id: String::new(),
            spotify_client_secret: String::new(),
            volume: 0.8,
            crossfade_ms: 0,
            gapless: true,
            normalize: true,
            normalize_target_lufs: -14.0,
            eq_enabled: false,
            eq_bands: vec![0.0; 10],
            eq_preamp_db: 0.0,
            eq_preset: "Flat".into(),
            output_device: None,
            resume_on_start: true,
            fade_on_pause_ms: 150,
            lyrics_auto_fetch: true,
            lyrics_providers: vec!["lrclib".into(), "netease".into(), "kugou".into(), "youtube".into()],
            discord_presence: false,
            discord_client_id: String::new(),
            media_controls: true,
            close_to_tray: false,
            notify_on_track_change: false,
            bridge_enabled: true,
            bridge_port: 47823,
            bridge_token: String::new(),
            theme: "dark".into(),
            accent_color: "auto".into(),
            compact_mode: false,
            ui_layout: serde_json::Value::Null,
        }
    }
}

// ───────────────────────────── Recommendations ─────────────────────────────

/// A name with a normalised (0..1) affinity weight.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeightedName {
    pub name: String,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TasteProfile {
    pub top_artists: Vec<WeightedName>,
    pub top_genres: Vec<WeightedName>,
    pub plays_considered: u32,
    pub favorites_considered: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// Stable id, e.g. "deezer:3135556".
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub cover_url: Option<String>,
    pub isrc: Option<String>,
    /// 30 s https mp3 preview.
    pub preview_url: Option<String>,
    /// Human reason, e.g. "Because you liked Lemon".
    pub reason: String,
    pub seed_track_id: Option<TrackId>,
    pub seed_artist: Option<String>,
    pub score: f32,
    pub library_track_id: Option<TrackId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecSection {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// "becauseTrack" | "similarArtists" | "moreFrom" | "genre" | "deepCuts" | "fresh"
    pub kind: String,
    pub items: Vec<Recommendation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationFeed {
    pub generated_at: i64,
    pub profile: TasteProfile,
    pub sections: Vec<RecSection>,
    /// True when there was too little listening history (seeds came from favorites/library).
    pub cold_start: bool,
}
