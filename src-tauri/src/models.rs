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
    /// Number of audio files behind this track (usually 1; more when duplicate copies of the
    /// same song are grouped, see `TrackFile`). `path` is always the primary file.
    #[serde(default)]
    pub file_count: u32,
    /// Online-match state, only for tracks found by the folder scan (source "local"):
    /// "" = not applicable (downloads), "pending", "matched" (confident automatic match),
    /// "none" (no confident match: nothing was applied), "manual" (the user picked or cleared it).
    #[serde(default)]
    pub match_status: String,
    /// Source of the applied online match: "deezer" | "itunes"; None when nothing was applied.
    #[serde(default)]
    pub match_provider: Option<String>,
}

/// One audio file of a track. Every track has at least one; the primary one is mirrored in
/// `Track.path`. Files are never modified by the scanner or matcher.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackFile {
    pub id: i64,
    pub track_id: TrackId,
    pub path: String,
    /// Lowercase extension, e.g. "flac".
    pub format: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub duration_ms: u64,
    pub file_size: u64,
    /// File modification time, Unix epoch ms (used to skip unchanged files on rescans).
    pub mtime_ms: i64,
    pub primary: bool,
    /// The file currently exists on disk.
    pub available: bool,
}

/// A possible online match (metadata) for a local track. `id` is "deezer:<id>" or "itunes:<id>".
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OnlineMatch {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub cover_url: Option<String>,
    /// 0..1 confidence. Automatic matching only applies candidates at or above its threshold.
    pub score: f32,
}

// ───────────────────────────── App updates ─────────────────────────────

/// A newer release found by the update check (from the release's `latest.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// The new version, e.g. "0.2.1".
    pub version: String,
    /// The running version.
    pub current_version: String,
    /// Release notes (markdown) from `latest.json`, if any.
    pub notes: Option<String>,
    /// Publish date (RFC 3339) from `latest.json`, if any.
    pub date: Option<String>,
    /// Set when this copy can't install updates itself (Linux outside an AppImage, e.g. a .deb
    /// install): the release page to download the new version from. None on Windows.
    #[serde(default)]
    pub manual_download_url: Option<String>,
}

/// Update checker state. Emitted as `updates:status`, returned by `updates_status` / `updates_check`.
/// Checks only notify: nothing is downloaded or installed until the user calls `updates_install`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    /// "idle" | "checking" | "downloading" | "installing"
    pub phase: String,
    /// Newer version found by the last successful check; None = up to date (or never checked).
    pub available: Option<UpdateInfo>,
    /// Version the user chose to skip; the quiet notice stays hidden for exactly that version.
    pub skipped_version: Option<String>,
    /// Unix ms of the last check that reached the server.
    pub last_check_at: Option<i64>,
    /// Error of the last check or install attempt (offline etc.); cleared by the next success.
    pub last_error: Option<String>,
    /// Download progress 0..=1 while phase == "downloading".
    pub progress: f32,
}

/// Running version and the version that ran before it (for the once-per-update changelog).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub current: String,
    /// Version of the previous launch; None on a fresh install. Same as `current` when not updated.
    pub previous: Option<String>,
}

/// Folder scan + online matching progress. Emitted as `library:scan`, returned by `library_scan_status`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatus {
    /// "idle" | "scanning" | "matching"
    pub phase: String,
    /// Audio files found so far in this scan.
    pub files_seen: u32,
    /// Files read so far (new or changed ones; unchanged files are skipped quickly).
    pub files_processed: u32,
    pub added: u32,
    pub updated: u32,
    /// Files grouped under an existing track as an extra copy.
    pub grouped: u32,
    /// Tracks removed because their files are gone or outside every library folder.
    pub removed: u32,
    /// Files that could not be read (unsupported or corrupt).
    pub failed: u32,
    pub match_done: u32,
    pub match_total: u32,
    pub matched: u32,
    /// The file or track currently being processed (for display).
    pub current: Option<String>,
    /// Library folders that could not be opened (unplugged drive, no permission).
    pub unavailable_folders: Vec<String>,
    /// Files whose format needs ffmpeg to play (e.g. WMA, APE) while ffmpeg is not installed.
    pub needs_ffmpeg: u32,
    /// Cloud-only files (OneDrive "online-only" placeholders) skipped so the scan does not
    /// download them. They are picked up once they are available offline.
    pub skipped_cloud: u32,
    /// Unix ms when the last scan finished.
    pub last_scan_at: Option<i64>,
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

/// Listening in one calendar month ("YYYY-MM", local time).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthStat {
    pub month: String,
    pub listened_ms: u64,
    pub plays: u32,
}

/// A period compared with an earlier one (see `stats::compare`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodCompare {
    pub prev_listened_ms: u64,
    pub prev_plays: u32,
    pub prev_top_artist: Option<String>,
    /// Songs whose first-ever play falls inside the period.
    pub discovered: u32,
    /// The most played of those songs (up to 3).
    pub discovered_top: Vec<TrackStat>,
    /// Artists first played inside the period.
    pub new_artists: u32,
    /// Whether anything was played before the period began (otherwise "discovered" means nothing).
    pub has_earlier_history: bool,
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
    /// Folders scanned (recursively) for existing music. Default: the Windows Music folder.
    /// Downloads go to `music_dir` and are always part of the library either way.
    pub library_folders: Vec<String>,
    /// Scan the library folders when the app starts.
    pub scan_on_startup: bool,
    /// Import new and changed audio files in the library folders while the app runs.
    pub watch_library_folders: bool,
    /// Look up scanned songs online (Deezer, iTunes) and fill in missing info. Never changes files.
    pub match_online: bool,
    /// Group copies of the same song (same ISRC, or same title + artist + length) into one track.
    pub group_duplicates: bool,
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
    /// Own Google OAuth "Desktop app" client for the YouTube feed. Empty = the built-in client, if any.
    pub youtube_client_id: String,
    pub youtube_client_secret: String,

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

    // Updates
    /// Quietly check for a new version at startup and every 12 hours. Never installs by itself.
    pub check_updates: bool,
    /// Show the changelog once on the first launch after an update.
    pub show_changelog: bool,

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
            library_folders: Vec::new(), // filled on first load with the Windows Music folder
            scan_on_startup: true,
            watch_library_folders: true,
            match_online: true,
            group_duplicates: true,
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
            youtube_client_id: String::new(),
            youtube_client_secret: String::new(),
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
            check_updates: true,
            show_changelog: true,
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

// ---------------------------------------------------------------------------
// YouTube account feed (official YouTube Data API v3, read-only). See youtube_account/.

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtAccountStatus {
    pub signed_in: bool,
    /// The signed-in user's channel name and avatar, when they have a channel.
    pub channel_title: Option<String>,
    pub channel_thumb: Option<String>,
    /// A client ID is available (built in or from settings), so sign-in can start.
    pub has_client: bool,
    /// The client comes from settings.youtube_client_id.
    pub using_own_client: bool,
    /// A sign-in is waiting for the browser.
    pub signing_in: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtVideo {
    pub id: String,
    pub title: String,
    pub channel_id: String,
    pub channel_title: String,
    /// RFC 3339.
    pub published_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub thumbnail: Option<String>,
    /// https://www.youtube.com/watch?v=<id>
    pub url: String,
    /// Best guess of artist and song title ("Artist - Title", "<artist> - Topic" channels).
    pub artist: String,
    pub track_title: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtChannel {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    /// Whether its uploads go into the feed (the user's choice, else music_guess).
    pub included: bool,
    /// Heuristic: a "- Topic"/VEVO channel, or most recent uploads are in the Music category.
    pub music_guess: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtPlaylist {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub item_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtFeed {
    /// Newest music uploads from included subscriptions, newest first.
    pub uploads: Vec<YtVideo>,
    /// Liked videos that are music, newest like first.
    pub liked: Vec<YtVideo>,
    pub playlists: Vec<YtPlaylist>,
    /// Unix seconds.
    pub fetched_at: i64,
}
