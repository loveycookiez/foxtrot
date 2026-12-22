// Mirrors src-tauri/src/models.rs (camelCase JSON).
export type TrackId = number
export type PlaylistId = number

export interface Track {
  id: TrackId
  title: string
  artist: string
  album: string | null
  albumArtist: string | null
  genre: string | null
  year: number | null
  trackNo: number | null
  durationMs: number
  path: string
  coverPath: string | null
  coverUrl?: string | null
  source: string | null
  sourceUrl: string | null
  isrc: string | null
  loudnessLufs: number | null
  favorite: boolean
  playCount: number
  skipCount: number
  lastPlayed: number | null
  addedAt: number
  fileSize: number
  format: string
  bitrateKbps: number | null
  /** Number of files grouped into this song (copies). */
  fileCount: number
  /** Online match state for scanned songs; empty for downloads. */
  matchStatus: MatchStatus
  /** Where the applied online match came from; null when nothing was applied. */
  matchProvider?: 'deezer' | 'itunes' | null
}

export interface TrackPatch {
  title?: string | null
  artist?: string | null
  album?: string | null
  albumArtist?: string | null
  genre?: string | null
  year?: number | null
  trackNo?: number | null
}

export type TrackSort =
  | 'addedDesc' | 'addedAsc' | 'title' | 'artist' | 'album' | 'duration' | 'playCount' | 'lastPlayed'

export interface TrackQuery {
  search?: string | null
  artist?: string | null
  album?: string | null
  favoritesOnly: boolean
  sort: TrackSort
  limit?: number | null
  offset?: number | null
}

export interface ArtistSummary { name: string; trackCount: number; coverPath: string | null; totalPlays: number }
export interface AlbumSummary { name: string; artist: string; year: number | null; trackCount: number; coverPath: string | null }

export interface SmartRule { field: string; op: string; value: unknown }
export interface SmartRules { matchAll: boolean; rules: SmartRule[]; sort: TrackSort; limit?: number | null }

export interface Playlist {
  id: PlaylistId
  name: string
  description: string | null
  coverPath: string | null
  smartRules: SmartRules | null
  trackCount: number
  durationMs: number
  pinned: boolean
  position: number
  createdAt: number
  updatedAt: number
}
export interface PlaylistDetail { playlist: Playlist; tracks: Track[] }
export interface PlaylistPatch {
  name?: string | null
  description?: string | null
  coverPath?: string | null
  smartRules?: SmartRules | null
  pinned?: boolean | null
}

export type RepeatMode = 'off' | 'all' | 'one'
export type PlaybackStatus = 'stopped' | 'playing' | 'paused' | 'loading'

export interface PlayerState {
  status: PlaybackStatus
  current: Track | null
  queueIndex: number | null
  canGoBack?: boolean
  queue: Track[]
  positionMs: number
  durationMs: number
  volume: number
  muted: boolean
  shuffle: boolean
  repeat: RepeatMode
  sleepTimerMs: number | null
  sleepAtEndOfTrack: boolean
  context: string | null
  outputDevice: string | null
}
export interface PositionUpdate { positionMs: number; durationMs: number }

export type StatsRange = 'week' | 'month' | 'year' | 'allTime'
export interface TrackStat { track: Track; plays: number; listenedMs: number }
export interface ArtistStat { artist: string; plays: number; listenedMs: number; coverPath: string | null }
export interface DayStat { date: string; listenedMs: number; plays: number }
export interface StatsOverview {
  range: StatsRange
  totalListenedMs: number
  totalPlays: number
  totalSkips: number
  uniqueTracks: number
  uniqueArtists: number
  topTracks: TrackStat[]
  topArtists: ArtistStat[]
  topGenres: [string, number][]
  byHour: number[]
  byWeekday: number[]
  byDay: DayStat[]
  currentStreakDays: number
  longestStreakDays: number
  libraryTrackCount: number
  libraryDurationMs: number
}
export interface MonthStat { month: string; listenedMs: number; plays: number }
export interface PeriodCompare {
  prevListenedMs: number
  prevPlays: number
  prevTopArtist: string | null
  discovered: number
  discoveredTop: TrackStat[]
  newArtists: number
  hasEarlierHistory: boolean
}
export interface HistoryItem { track: Track; playedAt: number; listenedMs: number; completed: boolean; skipped: boolean }

export interface LyricLine { timeMs: number; text: string }
export interface Lyrics {
  trackId: TrackId
  synced: LyricLine[] | null
  plain: string | null
  instrumental: boolean
  source: string
  offsetMs: number
}

export interface LyricsCandidate {
  source: string
  title: string
  artist: string
  album: string | null
  durationMs: number | null
  syncedLrc: string | null
  plain: string | null
  instrumental: boolean
  score: number
}

export interface SuggestedTrack {
  title: string
  artist: string
  album: string | null
  durationMs: number | null
  coverUrl: string | null
  isrc: string | null
  libraryTrackId: TrackId | null
}

export type SearchSource = 'youtube' | 'youtubeMusic' | 'soundcloud' | 'spotify'
export interface SearchResult {
  source: SearchSource
  url: string
  title: string
  artist: string
  album: string | null
  durationMs: number | null
  thumbnailUrl: string | null
  viewCount: number | null
  isrc: string | null
}
export interface ResolvedTrack {
  title: string
  artist: string
  album: string | null
  albumArtist: string | null
  year: number | null
  trackNo: number | null
  genre: string | null
  durationMs: number | null
  isrc: string | null
  coverUrl: string | null
  origin: string
  audioUrl: string | null
  existingTrackId: TrackId | null
}
export interface ResolvedInput { kind: string; title: string; coverUrl: string | null; items: ResolvedTrack[] }
export interface DownloadRequest { track: ResolvedTrack; addToPlaylist?: PlaylistId | null; forceUrl?: string | null }
export type DownloadStatus =
  | 'queued' | 'matching' | 'needsReview' | 'downloading' | 'processing' | 'done' | 'failed' | 'cancelled' | 'skipped'
export interface MatchCandidate {
  url: string
  title: string
  channel: string
  durationMs: number | null
  thumbnailUrl: string | null
  score: number
  reasons: string[]
}
export interface DownloadJob {
  id: string
  request: DownloadRequest
  status: DownloadStatus
  progress: number
  speed: string | null
  eta: string | null
  error: string | null
  chosen: MatchCandidate | null
  candidates: MatchCandidate[]
  trackId: TrackId | null
  createdAt: number
  updatedAt: number
}
export interface ToolsStatus { ytDlpVersion: string | null; ffmpegVersion: string | null; installing: boolean }
export interface ToolsProgress { tool: string; progress: number; message: string }

export type AudioFormat = 'opus' | 'm4a' | 'mp3' | 'flac'

export interface Settings {
  musicDir: string
  removeMissingTracks: boolean
  downloadFormat: AudioFormat
  mp3Bitrate: number
  filenameTemplate: string
  concurrentDownloads: number
  matchAutoAccept: number
  matchMinScore: number
  preferYoutubeMusic: boolean
  skipDuplicates: boolean
  embedCover: boolean
  embedLyrics: boolean
  spotifyClientId: string
  spotifyClientSecret: string
  /** Own Google OAuth "Desktop app" client for the YouTube feed. Empty = the built-in one, if any. */
  youtubeClientId: string
  youtubeClientSecret: string
  volume: number
  crossfadeMs: number
  gapless: boolean
  normalize: boolean
  normalizeTargetLufs: number
  eqEnabled: boolean
  eqBands: number[]
  eqPreampDb: number
  eqPreset: string
  outputDevice: string | null
  resumeOnStart: boolean
  fadeOnPauseMs: number
  lyricsAutoFetch: boolean
  lyricsProviders: string[]
  discordPresence: boolean
  discordClientId: string
  mediaControls: boolean
  closeToTray: boolean
  notifyOnTrackChange: boolean
  bridgeEnabled: boolean
  bridgePort: number
  bridgeToken: string
  checkUpdates: boolean
  showChangelog: boolean
  theme: 'dark' | 'light' | 'system' | string
  accentColor: string
  compactMode: boolean
  uiLayout: unknown
  libraryFolders: string[]
  scanOnStartup: boolean
  watchLibraryFolders: boolean
  matchOnline: boolean
  groupDuplicates: boolean
}

// ---- recommendations (Discover)
export interface WeightedName { name: string; weight: number }
export interface TasteProfile {
  topArtists: WeightedName[]
  topGenres: WeightedName[]
  playsConsidered: number
  favoritesConsidered: number
}
export interface Recommendation {
  /** Stable id, e.g. "deezer:3135556". */
  id: string
  title: string
  artist: string
  album: string | null
  durationMs: number | null
  coverUrl: string | null
  isrc: string | null
  /** 30 s https mp3. */
  previewUrl: string | null
  /** Human reason, e.g. "Because you liked Lemon". */
  reason: string
  seedTrackId: TrackId | null
  seedArtist: string | null
  score: number
  libraryTrackId: TrackId | null
}
export type RecKind = 'becauseTrack' | 'similarArtists' | 'moreFrom' | 'genre' | 'deepCuts' | 'fresh'
export interface RecSection {
  id: string
  title: string
  subtitle: string | null
  kind: RecKind | string
  items: Recommendation[]
}
export interface RecommendationFeed {
  generatedAt: number
  profile: TasteProfile
  sections: RecSection[]
  /** Too little history: sections come from favorites / library artists only. */
  coldStart: boolean
}
export type RecFeedbackAction = 'notInterested' | 'dislikeArtist' | 'got' | 'undo'

// ---- app updates (check + notify only; installs only on user action)
export interface UpdateInfo {
  version: string
  currentVersion: string
  /** Release notes (markdown) from latest.json. */
  notes: string | null
  date: string | null
  /** Set when this copy can't update itself (Linux outside an AppImage, e.g. a .deb install):
   *  the release page to download the new version from. Absent/null on Windows. */
  manualDownloadUrl?: string | null
}
export interface UpdateStatus {
  phase: 'idle' | 'checking' | 'downloading' | 'installing'
  available: UpdateInfo | null
  skippedVersion: string | null
  lastCheckAt: number | null
  lastError: string | null
  /** 0..1 while downloading. */
  progress: number
}
export interface VersionInfo {
  current: string
  /** Version of the previous launch; null on a fresh install. */
  previous: string | null
}

// ---- library scan / files / online match
export type MatchStatus = '' | 'pending' | 'matched' | 'none' | 'manual'

export interface TrackFile {
  id: number
  trackId: TrackId
  path: string
  format: string
  bitrateKbps: number | null
  sampleRate: number | null
  bitDepth: number | null
  durationMs: number
  fileSize: number
  mtimeMs: number
  primary: boolean
  available: boolean
}

export interface OnlineMatch {
  /** "deezer:123" or "itunes:456" */
  id: string
  title: string
  artist: string
  album: string | null
  albumArtist: string | null
  genre: string | null
  year: number | null
  trackNo: number | null
  durationMs: number | null
  isrc: string | null
  coverUrl: string | null
  score: number
}

export interface ScanStatus {
  phase: 'idle' | 'scanning' | 'matching'
  filesSeen: number
  filesProcessed: number
  added: number
  updated: number
  grouped: number
  removed: number
  failed: number
  matchDone: number
  matchTotal: number
  matched: number
  current: string | null
  unavailableFolders: string[]
  needsFfmpeg: number
  skippedCloud: number
  lastScanAt: number | null
}

// ---- YouTube account feed (official YouTube Data API v3, read-only)
export interface YtAccountStatus {
  signedIn: boolean
  channelTitle: string | null
  channelThumb: string | null
  /** A client ID is available (built in or from settings), so sign-in can start. */
  hasClient: boolean
  usingOwnClient: boolean
  /** A sign-in is waiting for the browser. */
  signingIn: boolean
}
export interface YtVideo {
  id: string
  title: string
  channelId: string
  channelTitle: string
  publishedAt: string | null
  durationMs: number | null
  thumbnail: string | null
  url: string
  /** Best guess from the title or a "- Topic" channel. */
  artist: string
  trackTitle: string
}
export interface YtChannel { id: string; title: string; thumbnail: string | null; included: boolean; musicGuess: boolean }
export interface YtPlaylist { id: string; title: string; thumbnail: string | null; itemCount: number }
export interface YtFeed { uploads: YtVideo[]; liked: YtVideo[]; playlists: YtPlaylist[]; fetchedAt: number }
