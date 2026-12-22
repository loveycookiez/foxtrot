import { invoke } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'
import type * as T from './types'

export * from './types'

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function call<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  if (isTauri) return invoke<R>(cmd, args)
  const mock = await import('./mock')
  return mock.handle(cmd, args ?? {}) as Promise<R>
}

export function errMsg(e: unknown): string {
  if (typeof e === 'string') return e
  if (e && typeof e === 'object' && 'message' in e) return String((e as { message: unknown }).message)
  try { return JSON.stringify(e) } catch { return 'Unknown error' }
}

// ---- player
export const player = {
  getState: () => call<T.PlayerState>('player_get_state'),
  playTracks: (trackIds: number[], startIndex = 0, context: string | null = null) =>
    call<void>('player_play_tracks', { trackIds, startIndex, context }),
  toggle: () => call<void>('player_toggle'),
  play: () => call<void>('player_play'),
  pause: () => call<void>('player_pause'),
  stop: () => call<void>('player_stop'),
  next: () => call<void>('player_next'),
  prev: () => call<void>('player_prev'),
  seek: (positionMs: number) => call<void>('player_seek', { positionMs: Math.round(positionMs) }),
  setVolume: (volume: number) => call<void>('player_set_volume', { volume }),
  setMuted: (muted: boolean) => call<void>('player_set_muted', { muted }),
  setShuffle: (shuffle: boolean) => call<void>('player_set_shuffle', { shuffle }),
  setRepeat: (mode: T.RepeatMode) => call<void>('player_set_repeat', { mode }),
  queueAdd: (trackIds: number[], playNext = false) => call<void>('player_queue_add', { trackIds, playNext }),
  queueRemove: (index: number) => call<void>('player_queue_remove', { index }),
  queueMove: (from: number, to: number) => call<void>('player_queue_move', { from, to }),
  queueJump: (index: number) => call<void>('player_queue_jump', { index }),
  queueClear: () => call<void>('player_queue_clear'),
  setSleepTimer: (minutes: number | null, endOfTrack = false) =>
    call<void>('player_set_sleep_timer', { minutes, endOfTrack }),
  listDevices: () => call<string[]>('player_list_devices'),
  setVisualizer: (enabled: boolean) => call<void>('player_set_visualizer', { enabled }),
}

// ---- library
export const library = {
  listTracks: (query: Partial<T.TrackQuery> = {}) =>
    call<T.Track[]>('library_list_tracks', { query: { favoritesOnly: false, sort: 'addedDesc', ...query } }),
  getTrack: (id: number) => call<T.Track>('library_get_track', { id }),
  updateTrack: (id: number, patch: T.TrackPatch) => call<T.Track>('library_update_track', { id, patch }),
  deleteTracks: (ids: number[], deleteFiles: boolean) => call<void>('library_delete_tracks', { ids, deleteFiles }),
  setFavorite: (id: number, favorite: boolean) => call<void>('library_set_favorite', { id, favorite }),
  listArtists: () => call<T.ArtistSummary[]>('library_list_artists'),
  listAlbums: (artist: string | null = null) => call<T.AlbumSummary[]>('library_list_albums', { artist }),
  setCover: (id: number, source: string) => call<T.Track>('library_set_cover', { id, source }),
  findMissing: () => call<number[]>('library_find_missing'),
  scan: (full = false) => call<T.ScanStatus>('library_scan', { full }),
  scanStatus: () => call<T.ScanStatus>('library_scan_status'),
  trackFiles: (trackId: number) => call<T.TrackFile[]>('library_track_files', { trackId }),
  setPrimaryFile: (trackId: number, fileId: number) => call<T.Track>('library_set_primary_file', { trackId, fileId }),
  splitFile: (fileId: number) => call<T.Track>('library_split_file', { fileId }),
  mergeTracks: (targetId: number, otherIds: number[]) => call<T.Track>('library_merge_tracks', { targetId, otherIds }),
  matchCandidates: (trackId: number, query: string | null = null) => call<T.OnlineMatch[]>('library_match_candidates', { trackId, query }),
  applyMatch: (trackId: number, candidate: T.OnlineMatch | null) => call<T.Track>('library_apply_match', { trackId, candidate }),
  rematch: (trackIds: number[]) => call<void>('library_rematch', { trackIds }),
}

// ---- playlists
export const playlists = {
  list: () => call<T.Playlist[]>('playlist_list'),
  get: (id: number) => call<T.PlaylistDetail>('playlist_get', { id }),
  create: (name: string, description: string | null = null, smartRules: T.SmartRules | null = null) =>
    call<T.Playlist>('playlist_create', { name, description, smartRules }),
  update: (id: number, patch: T.PlaylistPatch) => call<T.Playlist>('playlist_update', { id, patch }),
  /** source: local path, http(s) URL or data:image URL; null clears (back to automatic art). */
  setCover: (id: number, source: string | null) => call<T.Playlist>('playlist_set_cover', { id, source }),
  delete: (id: number) => call<void>('playlist_delete', { id }),
  duplicate: (id: number) => call<T.Playlist>('playlist_duplicate', { id }),
  addTracks: (id: number, trackIds: number[]) => call<void>('playlist_add_tracks', { id, trackIds }),
  removeTracks: (id: number, positions: number[]) => call<void>('playlist_remove_tracks', { id, positions }),
  moveTrack: (id: number, from: number, to: number) => call<void>('playlist_move_track', { id, from, to }),
  reorder: (ids: number[]) => call<void>('playlist_reorder', { ids }),
  previewSmart: (rules: T.SmartRules) => call<T.Track[]>('playlist_preview_smart', { rules }),
  exportM3u: (id: number, path: string) => call<void>('playlist_export_m3u', { id, path }),
  importM3u: (path: string) => call<T.Playlist>('playlist_import_m3u', { path }),
}

// ---- stats / lyrics / radio
export const stats = {
  /** `from`/`to` ("YYYY-MM-DD", inclusive, local time) replace the rolling `range` window when given. */
  overview: (range: T.StatsRange, from?: string, to?: string) =>
    call<T.StatsOverview>('stats_overview', { range, ...(from ? { from } : {}), ...(to ? { to } : {}) }),
  /** Listening per calendar month, oldest first (only months with plays). */
  months: () => call<T.MonthStat[]>('stats_months'),
  /** Compare [from, to] with an earlier [prevFrom, prevTo] and list what was discovered in it. */
  compare: (from: string, to: string, prevFrom?: string, prevTo?: string) =>
    call<T.PeriodCompare>('stats_compare', { from, to, ...(prevFrom && prevTo ? { prevFrom, prevTo } : {}) }),
  history: (limit: number, offset = 0) => call<T.HistoryItem[]>('stats_history', { limit, offset }),
  clearHistory: () => call<void>('stats_clear_history'),
}
export const lyrics = {
  get: (trackId: number, force = false) => call<T.Lyrics | null>('lyrics_get', { trackId, force }),
  save: (trackId: number, text: string) => call<T.Lyrics>('lyrics_save', { trackId, text }),
  setOffset: (trackId: number, offsetMs: number) => call<void>('lyrics_set_offset', { trackId, offsetMs }),
  search: (trackId: number, query: string | null = null) => call<T.LyricsCandidate[]>('lyrics_search', { trackId, query }),
  apply: (trackId: number, candidate: T.LyricsCandidate) => call<T.Lyrics>('lyrics_apply', { trackId, candidate }),
}
export const radio = {
  fromTrack: (trackId: number, limit = 50) => call<T.Track[]>('radio_from_track', { trackId, limit }),
  suggestions: (trackId: number, limit = 12) => call<T.SuggestedTrack[]>('radio_suggestions', { trackId, limit }),
}

// ---- recommendations
export const recommend = {
  feed: (refresh = false) => call<T.RecommendationFeed>('recommend_feed', { refresh }),
  feedback: (id: string, artist: string, action: T.RecFeedbackAction) => call<void>('recommend_feedback', { id, artist, action }),
  profile: () => call<T.TasteProfile>('recommend_profile'),
  /** Freshly signed preview URL (feed URLs expire within minutes). */
  previewUrl: (id: string) => call<string | null>('recommend_preview_url', { id }),
}

// ---- YouTube account feed
export const youtube = {
  status: () => call<T.YtAccountStatus>('youtube_status'),
  /** Opens Google sign-in in the browser and resolves once it finishes (up to 5 minutes). */
  signIn: () => call<T.YtAccountStatus>('youtube_sign_in'),
  cancelSignIn: () => call<void>('youtube_sign_in_cancel'),
  signOut: () => call<void>('youtube_sign_out'),
  feed: (refresh = false) => call<T.YtFeed>('youtube_feed', { refresh }),
  channels: () => call<T.YtChannel[]>('youtube_channels'),
  setChannelIncluded: (channelId: string, included: boolean) => call<void>('youtube_set_channel_included', { channelId, included }),
  playlistItems: (playlistId: string) => call<T.YtVideo[]>('youtube_playlist_items', { playlistId }),
}

// ---- downloads
export const downloads = {
  resolve: (input: string) => call<T.ResolvedInput>('download_resolve', { input }),
  search: (query: string, source: T.SearchSource, limit = 15) =>
    call<T.SearchResult[]>('download_search', { query, source, limit }),
  enqueue: (requests: T.DownloadRequest[]) => call<string[]>('download_enqueue', { requests }),
  listJobs: () => call<T.DownloadJob[]>('download_list_jobs'),
  cancel: (jobId: string) => call<void>('download_cancel', { jobId }),
  retry: (jobId: string) => call<void>('download_retry', { jobId }),
  pickCandidate: (jobId: string, url: string) => call<void>('download_pick_candidate', { jobId, url }),
  clearFinished: () => call<void>('download_clear_finished'),
  toolsStatus: () => call<T.ToolsStatus>('tools_status'),
  toolsInstall: () => call<T.ToolsStatus>('tools_install'),
}

// ---- settings / window
export const updatesApi = {
  status: () => call<T.UpdateStatus>('updates_status'),
  check: () => call<T.UpdateStatus>('updates_check'),
  install: () => call<void>('updates_install'),
  skip: (version: string | null) => call<T.UpdateStatus>('updates_skip', { version }),
  versionInfo: () => call<T.VersionInfo>('app_version_info'),
}

export const settingsApi = {
  get: () => call<T.Settings>('settings_get'),
  update: (settings: T.Settings) => call<T.Settings>('settings_update', { settings }),
  paths: () => call<Record<string, string>>('app_paths'),
}
export type BridgeStatus = { running: boolean; port: number; error: string | null }
export const bridgeApi = {
  status: () => call<BridgeStatus>('bridge_status'),
  regenerateToken: () => call<string>('bridge_regenerate_token'),
}
/** Options for a plugin overlay window (see window_open_overlay in src-tauri/src/commands/window.rs). */
export interface OverlayWindowOptions {
  /** "overlay-<pluginId>" or "overlay-<pluginId>--<name>"; [A-Za-z0-9_-] only. */
  label: string
  width: number
  height: number
  alwaysOnTop?: boolean
  transparent?: boolean
  decorations?: boolean
  /** Let mouse input pass through to whatever is below. */
  clickThrough?: boolean
  /** Logical screen position; centred when omitted. */
  x?: number | null
  y?: number | null
  skipTaskbar?: boolean
  title?: string
}
export const windowApi = {
  toggleMini: () => call<void>('window_toggle_mini'),
  showMain: () => call<void>('window_show_main'),
  openOverlay: (o: OverlayWindowOptions) => call<void>('window_open_overlay', {
    label: o.label, width: o.width, height: o.height, alwaysOnTop: o.alwaysOnTop ?? true, transparent: o.transparent ?? false,
    decorations: o.decorations ?? false, clickThrough: o.clickThrough ?? false, x: o.x ?? null, y: o.y ?? null,
    skipTaskbar: o.skipTaskbar ?? true, title: o.title ?? null,
  }),
  closeOverlay: (label: string) => call<void>('window_close_overlay', { label }),
  setClickThrough: (label: string, enabled: boolean) => call<void>('window_set_click_through', { label, enabled }),
  listOverlays: () => call<string[]>('window_list_overlays'),
  /** Native OS notification. */
  notify: (title: string, body: string | null = null) => call<void>('app_notify', { title, body }),
}

// ---- events
export type EventMap = {
  'player:state': T.PlayerState
  'player:position': T.PositionUpdate
  'player:error': string
  'player:spectrum': number[]
  'download:job': T.DownloadJob
  'tools:progress': T.ToolsProgress
  'library:changed': { trackIds: number[] }
  'library:scan': T.ScanStatus
  'updates:status': T.UpdateStatus
  'playlists:changed': null
  'library:missing': { count: number; reason: 'music-dir-unavailable' | 'mass-missing' }
  'library:removed-missing': { count: number; titles: string[] }
  'settings:changed': T.Settings
  'recommend:updated': T.RecommendationFeed
  'youtube:updated': T.YtFeed
  'youtube:status': T.YtAccountStatus
  'bridge:added': { title: string; count: number; jobIds: string[]; duplicates: number }
}
export async function on<K extends keyof EventMap>(name: K, cb: (payload: EventMap[K]) => void): Promise<() => void> {
  if (isTauri) return tauriListen<EventMap[K]>(name, (e) => cb(e.payload))
  const mock = await import('./mock')
  return mock.listen(name, cb as (p: unknown) => void)
}
