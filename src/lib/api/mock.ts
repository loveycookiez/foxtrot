// Browser-only mock backend so `npm run dev` shows a full UI without Tauri.
import type * as T from './types'
import { hash } from '../util/format'

type Cb = (p: unknown) => void
const listeners = new Map<string, Set<Cb>>()
export function listen(name: string, cb: Cb): () => void {
  if (!listeners.has(name)) listeners.set(name, new Set())
  listeners.get(name)!.add(cb)
  return () => listeners.get(name)?.delete(cb)
}
function emit(name: string, payload: unknown) {
  listeners.get(name)?.forEach((cb) => cb(payload))
}

// ---------- seeded data
let seed = 42
const rnd = () => ((seed = (seed * 1664525 + 1013904223) % 4294967296) / 4294967296)
const pick = <A,>(a: A[]) => a[Math.floor(rnd() * a.length)]

const ARTISTS = ['Lumen Drift', 'Nova Heights', 'The Paper Moons', 'Kite & Compass', 'Violet Hour', 'Static Bloom', 'Marlow Reed', 'Echo Harbor', 'Juno Vale', 'Slow Parade', 'Neon Orchard', 'Aria Quinn']
const WORDS = ['Midnight', 'Gold', 'Echoes', 'Paper', 'Ocean', 'Fading', 'Neon', 'Summer', 'Hollow', 'Satellite', 'Velvet', 'Wildfire', 'Glass', 'Daydream', 'Parade', 'Tides', 'Coast', 'Lantern', 'Static', 'Bloom', 'Runaway', 'Horizon']
const GENRES = ['Indie', 'Electronic', 'Pop', 'Rock', 'Ambient', 'Hip-Hop', 'Folk']
const albumsByArtist = new Map<string, string[]>()
const tracks: T.Track[] = []
const now = Date.now()
for (let i = 1; i <= 360; i++) {
  const artist = ARTISTS[i % ARTISTS.length]
  if (!albumsByArtist.has(artist)) albumsByArtist.set(artist, [0, 1, 2].map(() => `${pick(WORDS)} ${pick(WORDS)}`))
  const album = pick(albumsByArtist.get(artist)!)
  const title = `${pick(WORDS)} ${pick(WORDS)}${rnd() > 0.7 ? ' (Remastered)' : ''}`
  tracks.push({
    id: i, title, artist, album, albumArtist: artist, genre: pick(GENRES), year: 2008 + Math.floor(rnd() * 17),
    trackNo: 1 + Math.floor(rnd() * 12), durationMs: 150000 + Math.floor(rnd() * 150000), path: `C:\\Music\\${artist} - ${title}.opus`,
    coverPath: null, coverUrl: null, source: pick(['youtube', 'spotify', 'manual']), sourceUrl: null, isrc: null, loudnessLufs: -9 - rnd() * 6,
    favorite: rnd() > 0.85, playCount: Math.floor(rnd() * 60), skipCount: Math.floor(rnd() * 5),
    lastPlayed: rnd() > 0.3 ? now - Math.floor(rnd() * 14 * 86400000) : null, addedAt: now - Math.floor(rnd() * 90 * 86400000),
    fileSize: 3_000_000 + Math.floor(rnd() * 6_000_000), format: pick(['opus', 'm4a', 'mp3', 'flac']), bitrateKbps: pick([128, 192, 256, 320]), fileCount: 1, matchStatus: '',
  })
}
const byId = (id: number) => tracks.find((t) => t.id === id)!

// ---------- scanned (local) songs, some with several files
const localTrack = (id: number, title: string, artist: string, album: string | null, o: Partial<T.Track> = {}): T.Track => ({
  id, title, artist, album, albumArtist: album ? artist : null, genre: null, year: null, trackNo: null, durationMs: 190000 + id * 1000,
  path: `C:\\Users\\you\\Music\\${artist}\\${title}.flac`, coverPath: null, coverUrl: null, source: 'local', sourceUrl: null, isrc: null, loudnessLufs: null,
  favorite: false, playCount: 0, skipCount: 0, lastPlayed: null, addedAt: Date.now() - id * 60000, fileSize: 24_000_000, format: 'flac', bitrateKbps: null,
  fileCount: 1, matchStatus: 'matched', matchProvider: o.matchStatus && o.matchStatus !== 'matched' ? null : 'deezer', ...o,
})
tracks.push(
  localTrack(361, 'Harbor Lights', 'Echo Harbor', 'Night Shift', { year: 2019, genre: 'Electronic', fileCount: 2, sourceUrl: 'https://www.deezer.com/track/1' }),
  localTrack(362, 'Untitled Demo 3', 'Unknown artist', null, { matchStatus: 'none', format: 'mp3', bitrateKbps: 192, fileSize: 4_500_000, path: 'C:\\Users\\you\\Music\\Untitled Demo 3.mp3' }),
  localTrack(363, 'Glass Garden', 'Juno Vale', 'Glass Garden', { year: 2021, sourceUrl: 'https://www.deezer.com/track/2' }),
  localTrack(364, 'Slow Burn', 'Marlow Reed', null, { matchStatus: 'pending', format: 'm4a', bitrateKbps: 256, fileSize: 7_000_000 }),
  localTrack(365, 'Paper Planes (Live)', 'The Paper Moons', 'Live at the Barn', { matchStatus: 'manual', year: 2016 }),
)
const mkFile = (id: number, trackId: number, path: string, format: string, extra: Partial<T.TrackFile> = {}): T.TrackFile => ({
  id, trackId, path, format, bitrateKbps: format === 'flac' ? null : 320, sampleRate: 44100, bitDepth: format === 'flac' ? 16 : null,
  durationMs: byId(trackId).durationMs, fileSize: format === 'flac' ? 24_000_000 : 8_000_000, mtimeMs: Date.now() - 864e5 * 30, primary: false, available: true, ...extra,
})
let files: T.TrackFile[] = [
  mkFile(1, 361, 'C:\\Users\\you\\Music\\Echo Harbor\\Night Shift\\Harbor Lights.flac', 'flac', { primary: true }),
  mkFile(2, 361, 'D:\\Backup\\Echo Harbor - Harbor Lights.mp3', 'mp3', { available: false }),
  mkFile(3, 362, 'C:\\Users\\you\\Music\\Untitled Demo 3.mp3', 'mp3', { primary: true, bitrateKbps: 192 }),
  mkFile(4, 363, 'C:\\Users\\you\\Music\\Juno Vale\\Glass Garden.flac', 'flac', { primary: true }),
  mkFile(5, 364, 'C:\\Users\\you\\Music\\Slow Burn.m4a', 'm4a', { primary: true, bitrateKbps: 256 }),
  mkFile(6, 365, 'C:\\Users\\you\\Music\\Paper Planes (Live).flac', 'flac', { primary: true }),
]
let nextTrackId = 400
let nextFileId = 100

let playlists: T.Playlist[] = [
  { id: 1, name: 'Most Played', description: 'Your heavy rotation', coverPath: null, smartRules: { matchAll: true, rules: [{ field: 'playCount', op: 'gt', value: 10 }], sort: 'playCount', limit: 50 }, trackCount: 50, durationMs: 50 * 200000, pinned: true, position: 0, createdAt: now, updatedAt: now },
  { id: 2, name: 'Favorites', description: null, coverPath: null, smartRules: { matchAll: true, rules: [{ field: 'favorite', op: 'is', value: true }], sort: 'addedDesc' }, trackCount: 0, durationMs: 0, pinned: true, position: 1, createdAt: now, updatedAt: now },
  { id: 5, name: 'Recently Added', description: null, coverPath: null, smartRules: { matchAll: true, rules: [{ field: 'addedDaysAgo', op: 'lt', value: 30 }], sort: 'addedDesc' }, trackCount: 0, durationMs: 0, pinned: false, position: 4, createdAt: now, updatedAt: now },
  { id: 6, name: 'Never Played', description: null, coverPath: null, smartRules: { matchAll: true, rules: [{ field: 'playCount', op: 'is', value: 0 }], sort: 'addedDesc' }, trackCount: 0, durationMs: 0, pinned: false, position: 5, createdAt: now, updatedAt: now },
  { id: 7, name: 'Gym Tempo', description: null, coverPath: null, smartRules: { matchAll: true, rules: [{ field: 'genre', op: 'contains', value: 'dance' }, { field: 'year', op: 'gt', value: 2010 }], sort: 'title' }, trackCount: 0, durationMs: 0, pinned: false, position: 6, createdAt: now, updatedAt: now },
  { id: 3, name: 'Late Night Drive', description: 'Neon lights and empty roads', coverPath: null, smartRules: null, trackCount: 18, durationMs: 18 * 210000, pinned: false, position: 2, createdAt: now, updatedAt: now },
  { id: 4, name: 'Focus', description: null, coverPath: null, smartRules: null, trackCount: 24, durationMs: 24 * 220000, pinned: false, position: 3, createdAt: now, updatedAt: now },
]
const plTracks = new Map<number, number[]>([[3, tracks.slice(10, 28).map((t) => t.id)], [4, tracks.slice(40, 64).map((t) => t.id)]])

function smartTracks(r: T.SmartRules): T.Track[] {
  const m = (t: T.Track, x: T.SmartRule) => {
    const v = (t as unknown as Record<string, unknown>)[x.field]
    if (x.op === 'gt') return Number(v) > Number(x.value)
    if (x.op === 'lt') return Number(v) < Number(x.value)
    if (x.op === 'is') return v === x.value
    if (x.op === 'isNot') return v !== x.value
    const s = String(v ?? '').toLowerCase(); const q = String(x.value).toLowerCase()
    return x.op === 'contains' ? s.includes(q) : x.op === 'notContains' ? !s.includes(q) : s.startsWith(q)
  }
  let out = tracks.filter((t) => (r.matchAll ? r.rules.every((x) => m(t, x)) : r.rules.some((x) => m(t, x))))
  out = sortTracks(out, r.sort)
  return r.limit ? out.slice(0, r.limit) : out
}
function sortTracks(a: T.Track[], s: T.TrackSort) {
  const c: Record<T.TrackSort, (x: T.Track, y: T.Track) => number> = {
    addedDesc: (x, y) => y.addedAt - x.addedAt, addedAsc: (x, y) => x.addedAt - y.addedAt,
    title: (x, y) => x.title.localeCompare(y.title), artist: (x, y) => x.artist.localeCompare(y.artist),
    album: (x, y) => (x.album ?? '').localeCompare(y.album ?? ''), duration: (x, y) => x.durationMs - y.durationMs,
    playCount: (x, y) => y.playCount - x.playCount, lastPlayed: (x, y) => (y.lastPlayed ?? 0) - (x.lastPlayed ?? 0),
  }
  return [...a].sort(c[s])
}
function plDetail(id: number): T.PlaylistDetail {
  const p = playlists.find((x) => x.id === id)!
  const list = p.smartRules ? smartTracks(p.smartRules) : (plTracks.get(id) ?? []).map(byId)
  p.trackCount = list.length
  p.durationMs = list.reduce((a, t) => a + t.durationMs, 0)
  return { playlist: p, tracks: list }
}

let settings: T.Settings = {
  musicDir: 'C:\\Users\\you\\Music\\Foxtrot', removeMissingTracks: true, downloadFormat: 'opus', mp3Bitrate: 320, filenameTemplate: '{artist} - {title}',
  concurrentDownloads: 3, matchAutoAccept: 0.78, matchMinScore: 0.45, preferYoutubeMusic: true, skipDuplicates: true,
  embedCover: true, embedLyrics: true, spotifyClientId: '', spotifyClientSecret: '', youtubeClientId: '', youtubeClientSecret: '', volume: 0.8, crossfadeMs: 0, gapless: true,
  normalize: true, normalizeTargetLufs: -14, eqEnabled: false, eqBands: Array(10).fill(0), eqPreampDb: 0, eqPreset: 'Flat',
  outputDevice: null, resumeOnStart: true, fadeOnPauseMs: 150, lyricsAutoFetch: true, lyricsProviders: ['lrclib', 'netease', 'kugou', 'youtube'], discordPresence: false, discordClientId: '',
  libraryFolders: ['C:\\Users\\you\\Music', 'D:\\Backup'], scanOnStartup: true, watchLibraryFolders: true, matchOnline: true, groupDuplicates: true, checkUpdates: true, showChangelog: true,
  mediaControls: true, closeToTray: false, notifyOnTrackChange: false, bridgeEnabled: true, bridgePort: 47823, bridgeToken: 'mock0000mock0000mock0000mock0000', theme: 'dark', accentColor: 'auto', compactMode: false, uiLayout: null,
}

// ---------- player simulation
const ps: T.PlayerState = {
  status: 'stopped', current: null, queueIndex: null, queue: [], positionMs: 0, durationMs: 0, volume: 0.8, muted: false,
  shuffle: false, repeat: 'off', sleepTimerMs: null, sleepAtEndOfTrack: false, context: null, outputDevice: null,
}
let lastTick = 0
const pushState = () => emit('player:state', structuredClone(ps))
function setCurrent(i: number) {
  ps.queueIndex = i; ps.current = ps.queue[i] ?? null; ps.positionMs = 0; ps.durationMs = ps.current?.durationMs ?? 0
  ps.status = ps.current ? 'playing' : 'stopped'; pushState()
}
setInterval(() => {
  const t = performance.now(); const dt = t - lastTick; lastTick = t
  if (ps.status !== 'playing') return
  ps.positionMs += dt
  if (ps.positionMs >= ps.durationMs) {
    if (ps.repeat === 'one') ps.positionMs = 0
    else if ((ps.queueIndex ?? 0) + 1 < ps.queue.length) setCurrent((ps.queueIndex ?? 0) + 1)
    else if (ps.repeat === 'all') setCurrent(0)
    else { ps.status = 'paused'; ps.positionMs = 0; pushState() }
  }
  emit('player:position', { positionMs: Math.round(ps.positionMs), durationMs: ps.durationMs })
}, 250)
// fake spectrum frames while playing, only when the visualizer is switched on
let vizOn = false
let vizT = 0
setInterval(() => {
  if (!vizOn || ps.status !== 'playing') return
  vizT += 0.033
  const beat = Math.pow(Math.max(0, Math.sin(vizT * 7.5)), 4)
  emit('player:spectrum', Array.from({ length: 64 }, (_, i) => {
    const f = i / 63
    const body = 0.55 * Math.exp(-f * 2.6) * (0.55 + 0.45 * Math.sin(vizT * 3 + i * 0.5))
    const kick = beat * 0.5 * Math.exp(-f * 6)
    const hat = 0.14 * f * Math.abs(Math.sin(vizT * 17 + i * 1.7))
    return Math.max(0, Math.min(1, body + kick + hat + rnd() * 0.05))
  }))
}, 33)
setTimeout(() => { // preload a paused session so the UI has something to show
  ps.queue = tracks.slice(0, 12); ps.context = 'library'; setCurrent(0); ps.status = new URLSearchParams(location.search).has('play') ? 'playing' : 'paused'; ps.positionMs = 42000; pushState()
}, 400)

// ---------- downloads
let jobs: T.DownloadJob[] = []
const cand = (title: string, channel: string, score: number, reasons: string[]): T.MatchCandidate =>
  ({ url: 'https://youtube.com/watch?v=' + Math.random().toString(36).slice(2, 9), title, channel, durationMs: 200000, thumbnailUrl: null, score, reasons })
// ---------- YouTube account feed (fake)
/** `?ytnoclient`: signed out, with no Google client until one is entered in Settings. */
const ytNoClient = typeof location !== 'undefined' && new URLSearchParams(location.search).has('ytnoclient')
/** `?yterror`: feed and channel requests fail. */
const ytError = typeof location !== 'undefined' && new URLSearchParams(location.search).has('yterror') ? 'The YouTube API is switched off for your Google project. In the Google Cloud Console, enable "YouTube Data API v3", wait a few minutes, then try again.' : ''
let ytSignedIn = !ytNoClient
let ytSigningIn = false
let ytCancel: (() => void) | null = null
const ytStatus = (): T.YtAccountStatus => ({ signedIn: ytSignedIn, channelTitle: ytSignedIn ? 'Sam Listener' : null, channelThumb: null, hasClient: !ytNoClient || !!settings.youtubeClientId, usingOwnClient: !!settings.youtubeClientId, signingIn: ytSigningIn })
const YT_CHANNELS: T.YtChannel[] = Array.from({ length: 15 }, (_, i) => ({
  id: 'UC' + i, title: i % 3 === 0 ? `${ARTISTS[i % ARTISTS.length]} - Topic` : i % 3 === 1 ? `${ARTISTS[i % ARTISTS.length]} Official` : `${pick(WORDS)} ${pick(WORDS)} Vlogs`,
  thumbnail: null, included: i % 3 !== 2 && i < 12, musicGuess: i % 3 !== 2,
}))
const ytVideo = (i: number, ageH: number): T.YtVideo => {
  const artist = ARTISTS[i % ARTISTS.length]
  const trackTitle = `${pick(WORDS)} ${pick(WORDS)}`
  const id = 'yt' + i + '_' + Math.round(ageH)
  return { id, title: `${artist} - ${trackTitle} (Official Audio)`, channelId: 'UC' + (i % 12), channelTitle: artist, publishedAt: new Date(Date.now() - ageH * 3600000).toISOString(), durationMs: 150000 + ((i * 17000) % 120000), thumbnail: null, url: 'https://www.youtube.com/watch?v=' + id, artist, trackTitle }
}
const ytFeedData = (): T.YtFeed => ({
  uploads: Array.from({ length: 12 }, (_, i) => ytVideo(i, 2 + i * 9)),
  liked: Array.from({ length: 8 }, (_, i) => ytVideo(i + 3, 200 + i * 120)),
  playlists: [{ id: 'PL1', title: 'Late night drive', thumbnail: null, itemCount: 14 }, { id: 'PL2', title: 'Focus', thumbnail: null, itemCount: 32 }, { id: 'PL3', title: 'Old favourites', thumbnail: null, itemCount: 7 }],
  fetchedAt: Date.now(),
})
function ytAction(cmd: string, a: Record<string, unknown>): unknown {
  switch (cmd) {
    case 'youtube_status': return wait(ytStatus(), 150)
    case 'youtube_sign_in': return new Promise((resolve, reject) => {
      ytSigningIn = true; emit('youtube:status', ytStatus())
      const t = setTimeout(() => { ytCancel = null; ytSigningIn = false; ytSignedIn = true; const s = ytStatus(); emit('youtube:status', s); resolve(s) }, 2500)
      ytCancel = () => { clearTimeout(t); ytCancel = null; ytSigningIn = false; emit('youtube:status', ytStatus()); reject('Sign-in was cancelled') }
    })
    case 'youtube_sign_in_cancel': ytCancel?.(); return
    case 'youtube_sign_out': ytSignedIn = false; emit('youtube:status', ytStatus()); return wait(undefined, 150)
    case 'youtube_feed': case 'youtube_channels': if (ytError) { console.debug('mock ' + cmd); return wait(null, 200).then(() => Promise.reject(ytError)) }
      return cmd === 'youtube_channels' ? wait(structuredClone(YT_CHANNELS), 250) : wait(ytFeedData(), a.refresh ? 900 : 500)
    case 'youtube_set_channel_included': { const c = YT_CHANNELS.find((x) => x.id === a.channelId); if (c) c.included = !!a.included; return wait(undefined, 100) }
    case 'youtube_playlist_items': return wait(Array.from({ length: 6 }, (_, i) => ytVideo(i + 5, 400 + i * 50)), 400)
  }
}

function emitJob(j: T.DownloadJob) { j.updatedAt = Date.now(); emit('download:job', structuredClone(j)) }
// ---------- recommendations (Discover)
const recHidden = new Set<string>()
let recGen = 0
let toneUrl: string | null = null
/** ~2 s sine WAV as a data URL so Preview is testable offline. */
function tone(): string {
  if (toneUrl) return toneUrl
  const rate = 8000, n = rate * 2
  const buf = new Uint8Array(44 + n)
  const dv = new DataView(buf.buffer)
  const s = (o: number, t: string) => { for (let i = 0; i < t.length; i++) buf[o + i] = t.charCodeAt(i) }
  s(0, 'RIFF'); dv.setUint32(4, 36 + n, true); s(8, 'WAVEfmt '); dv.setUint32(16, 16, true); dv.setUint16(20, 1, true); dv.setUint16(22, 1, true)
  dv.setUint32(24, rate, true); dv.setUint32(28, rate, true); dv.setUint16(32, 1, true); dv.setUint16(34, 8, true); s(36, 'data'); dv.setUint32(40, n, true)
  for (let i = 0; i < n; i++) buf[44 + i] = 128 + Math.round(Math.sin(i / 9) * 40 * Math.min(1, (n - i) / 2000))
  let bin = ''
  for (const b of buf) bin += String.fromCharCode(b)
  return (toneUrl = 'data:audio/wav;base64,' + btoa(bin))
}

function recFeed(refresh: boolean): T.RecommendationFeed {
  if (refresh) recGen++
  const r = (() => { let x = 7 + recGen * 13; return () => ((x = (x * 1103515245 + 12345) % 2147483648) / 2147483648) })()
  const p = <A,>(a: A[]) => a[Math.floor(r() * a.length)]
  const seedTracks = tracks.filter((t) => t.favorite).slice(0, 6)
  const defs: { id: string; title: string; subtitle: string | null; kind: string; reason: (i: number) => string }[] = [
    { id: 'because-1', title: `Because you liked ${seedTracks[0]?.title ?? 'Lemon'}`, subtitle: 'Songs with a similar feel', kind: 'becauseTrack', reason: () => `Because you liked ${seedTracks[0]?.title ?? 'Lemon'}` },
    { id: 'similar', title: 'Artists like Lumen Drift', subtitle: 'Fans of your top artists also play these', kind: 'similarArtists', reason: () => 'Similar to Lumen Drift' },
    { id: 'more-from', title: 'More from Nova Heights', subtitle: 'You play them a lot', kind: 'moreFrom', reason: () => 'More from an artist you play often' },
    { id: 'genre', title: 'Deep in Indie', subtitle: 'Your top genre this month', kind: 'genre', reason: () => 'Popular in Indie' },
    { id: 'fresh', title: 'Fresh finds', subtitle: 'New releases that fit your taste', kind: 'fresh', reason: () => 'New from artists you like' },
  ]
  let n = 1000 + recGen * 100
  const sections = defs.map((d, si) => ({
    id: d.id, title: d.title, subtitle: d.subtitle, kind: d.kind,
    items: Array.from({ length: 10 }, (_, i): T.Recommendation => {
      const id = `deezer:${n++}`
      const reprise = si === 0 && i === 3
      return {
        id, title: `${p(WORDS)} ${p(WORDS)}${reprise ? ' Reprise' : ''}`, artist: p(ARTISTS), album: r() > 0.4 ? `${p(WORDS)} ${p(WORDS)}` : null,
        durationMs: 150000 + Math.floor(r() * 150000), coverUrl: null, isrc: null, previewUrl: i % 3 === 2 ? null : tone(),
        reason: d.reason(i), seedTrackId: seedTracks[0]?.id ?? null, seedArtist: null, score: 1 - i * 0.05,
        libraryTrackId: si === 2 && i === 0 ? 3 : null,
      }
    }).filter((x) => !recHidden.has(x.id)),
  }))
  return { generatedAt: Date.now(), coldStart: false, sections, profile: recProfile() }
}
function recProfile(): T.TasteProfile {
  return {
    topArtists: ['Lumen Drift', 'Nova Heights', 'Violet Hour', 'Echo Harbor', 'Juno Vale'].map((name, i) => ({ name, weight: 1 - i * 0.18 })),
    topGenres: [['Indie', 1], ['Electronic', 0.7], ['Pop', 0.45]].map(([name, weight]) => ({ name: name as string, weight: weight as number })),
    playsConsidered: 482, favoritesConsidered: 37,
  }
}

function simulate(j: T.DownloadJob, review: boolean) {
  j.status = 'matching'; emitJob(j)
  setTimeout(() => {
    if (review) {
      j.status = 'needsReview'
      j.candidates = [
        cand(`${j.request.track.artist} - ${j.request.track.title} (Official Audio)`, j.request.track.artist + ' - Topic', 0.71, ['title match', 'duration +3s', 'official channel']),
        cand(`${j.request.track.title} (Live at Arena)`, 'LiveMusicHD', 0.52, ['penalty: live', 'duration +24s']),
        cand(`${j.request.track.title} sped up`, 'nightcorez', 0.47, ['penalty: sped up']),
      ]; emitJob(j); return
    }
    j.status = 'downloading'; j.chosen = cand(j.request.track.title, j.request.track.artist, 0.92, ['title match', 'official channel'])
    const iv = setInterval(() => {
      j.progress = Math.min(1, j.progress + 0.07); j.speed = '2.4 MiB/s'; j.eta = '0:0' + Math.ceil((1 - j.progress) * 6)
      if (j.progress >= 1) { clearInterval(iv); j.status = 'done'; j.speed = null; j.eta = null; j.trackId ??= 1 + Math.floor(rnd() * 300) }
      emitJob(j)
    }, 350)
  }, 900)
}

function resolved(title: string, artist: string, existing: number | null = null): T.ResolvedTrack {
  return { title, artist, album: 'Single', albumArtist: artist, year: 2021, trackNo: 1, genre: null, durationMs: 200000, isrc: null, coverUrl: null, origin: 'deezer', audioUrl: null, existingTrackId: existing }
}

const dayKey = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const parseDay = (s: string) => { const [y, m, d] = s.split('-').map(Number); return new Date(y, m - 1, d) }
/** Stable pseudo-random 0..1 for a string (so a past period looks the same every time you open it). */
const h01 = (s: string) => (hash(s) % 10007) / 10007
/** The mock library has history from this month, two years ago, up to today. */
const MOCK_START = (() => { const n = new Date(); return new Date(n.getFullYear() - 2, n.getMonth(), 1) })()

function stat(range: T.StatsRange, from?: string, to?: string): T.StatsOverview {
  const today = parseDay(dayKey(new Date()))
  let first: Date, last: Date
  if (from || to) {
    first = from ? parseDay(from) : MOCK_START
    last = to ? parseDay(to) : today
    if (last > today) last = today
  } else {
    const days = range === 'week' ? 7 : range === 'month' ? 30 : range === 'year' ? 365 : 400
    last = today
    first = new Date(today.getFullYear(), today.getMonth(), today.getDate() - (days - 1))
  }
  const explicit = !!(from || to)
  const byDay: T.DayStat[] = []
  const seedKey = `${from ?? ''}|${to ?? ''}|${range}`
  for (let d = new Date(first); d <= last; d.setDate(d.getDate() + 1)) {
    const k = dayKey(d)
    if (d < MOCK_START) { byDay.push({ date: k, listenedMs: 0, plays: 0 }); continue }
    // Busy winter, quiet summer, a few silent days.
    const season = 0.65 + 0.45 * Math.cos(((d.getMonth() + 1) / 12) * Math.PI * 2)
    const r = h01(k)
    const quiet = h01('q' + k) < 0.12
    const ms = quiet ? 0 : Math.floor((0.3 + r * 2.6) * season * 3600000)
    byDay.push({ date: k, listenedMs: ms, plays: Math.round(ms / 195000) })
  }
  const totalMs = byDay.reduce((a, d) => a + d.listenedMs, 0)
  const totalPlays = byDay.reduce((a, d) => a + d.plays, 0)
  // A different period gets a different favourite artist.
  const shiftedArtists = (() => { const k = hash(seedKey) % ARTISTS.length; return [...ARTISTS.slice(k), ...ARTISTS.slice(0, k)] })()
  const top = [...tracks].sort((a, b) => b.playCount - a.playCount).slice(0, 10)
  return {
    range, totalListenedMs: totalMs, totalPlays, totalSkips: Math.round(totalPlays * 0.12),
    uniqueTracks: Math.min(tracks.length, Math.round(totalPlays * 0.6)), uniqueArtists: Math.min(ARTISTS.length, totalPlays ? 12 : 0),
    topTracks: totalPlays ? top.map((t, i) => ({ track: t, plays: Math.max(1, Math.round(totalPlays / 30 / (1 + i * 0.35))), listenedMs: t.playCount * t.durationMs })) : [],
    topArtists: totalPlays ? shiftedArtists.slice(0, 8).map((a, i) => ({ artist: a, plays: Math.round(totalPlays / 8 * (1 - i * 0.1)), listenedMs: Math.round(totalPlays / 8 * (1 - i * 0.1)) * 200000, coverPath: null })) : [],
    topGenres: totalPlays ? GENRES.map((g, i) => [g, Math.max(1, Math.round(totalPlays / 14 - i * (totalPlays / 120)))] as [string, number]) : [],
    byHour: Array.from({ length: 24 }, (_, h) => totalPlays ? Math.floor((h > 7 && h < 23 ? 1 + Math.sin(h / 3) : 0.1) * 900000 * (1 + h01('h' + h + seedKey))) : 0),
    byWeekday: Array.from({ length: 7 }, (_, i) => totalPlays ? Math.floor(h01('w' + i + seedKey) * 5 * 3600000 + 3600000) : 0),
    byDay, currentStreakDays: explicit ? 0 : 6, longestStreakDays: totalPlays ? (explicit ? 9 : 19) : 0, libraryTrackCount: tracks.length, libraryDurationMs: tracks.reduce((a, t) => a + t.durationMs, 0),
  }
}

function mockMonths(): T.MonthStat[] {
  const out: T.MonthStat[] = []
  const now = new Date()
  for (let d = new Date(MOCK_START); d <= now; d.setMonth(d.getMonth() + 1)) {
    const key = dayKey(d).slice(0, 7)
    const o = stat('allTime', `${key}-01`, dayKey(new Date(d.getFullYear(), d.getMonth() + 1, 0)))
    out.push({ month: key, listenedMs: o.totalListenedMs, plays: o.totalPlays })
  }
  return out
}

function mockCompare(from: string, to: string, prevFrom?: string, prevTo?: string): T.PeriodCompare {
  const prev = prevFrom && prevTo ? stat('allTime', prevFrom, prevTo) : null
  const cur = stat('allTime', from, to)
  const hasEarlier = parseDay(from) > MOCK_START
  const disc = Math.round(cur.uniqueTracks * (hasEarlier ? 0.35 : 1))
  return {
    prevListenedMs: prev?.totalListenedMs ?? 0, prevPlays: prev?.totalPlays ?? 0,
    prevTopArtist: prev && prev.totalPlays ? ARTISTS[(hash(prevFrom ?? '') + 1) % 4] : null,
    discovered: cur.totalPlays ? disc : 0,
    discoveredTop: cur.totalPlays ? tracks.slice(40, 43).map((t, i) => ({ track: t, plays: 14 - i * 4, listenedMs: (14 - i * 4) * t.durationMs })) : [],
    newArtists: cur.totalPlays ? (hasEarlier ? 3 : cur.uniqueArtists) : 0, hasEarlierHistory: hasEarlier,
  }
}

function lyricsFor(id: number): T.Lyrics {
  const words = ['Walking through the neon rain', 'Every light a memory', 'Hold me closer, don\'t let go', 'We were echoes in the dark', 'Paper moons above the sea', 'Sing it louder, let it ring', 'Fading slowly, golden hour', 'Carry me back to the coast', 'Stars are falling out of tune', 'Everything we wanted, here']
  const synced = Array.from({ length: 28 }, (_, i) => ({ timeMs: 8000 + i * 6500, text: words[i % words.length] }))
  return { trackId: id, synced, plain: synced.map((l) => l.text).join('\n'), instrumental: false, source: 'lrclib', offsetMs: 0 }
}

// ---------- update simulation (?update = 0.2.1 available, ?changelog=<prev> = just updated from <prev>)
const qs = typeof location !== 'undefined' ? new URLSearchParams(location.search) : new URLSearchParams()
let updSt: T.UpdateStatus = {
  phase: 'idle', skippedVersion: null, lastCheckAt: Date.now() - 3 * 3600_000, lastError: null, progress: 0,
  available: qs.has('update') ? { version: '0.2.1', currentVersion: '0.2.0', date: '2026-12-10', notes: '### Fixed\n- Songs with very long titles no longer overflow the player bar.\n- Scanning a disconnected drive is faster.\n\n### New\n- Small polish to the update notice.', manualDownloadUrl: qs.has('manualUpdate') ? 'https://github.com/loveycookiez/foxtrot/releases/tag/v0.2.1' : null } : null,
}
let updTimer: ReturnType<typeof setInterval> | null = null
function pushUpd() { emit('updates:status', structuredClone(updSt)) }

// ---------- library scan simulation
const IDLE_SCAN: T.ScanStatus = {
  phase: 'idle', filesSeen: 0, filesProcessed: 0, added: 0, updated: 0, grouped: 0, removed: 0, failed: 0, matchDone: 0, matchTotal: 0, matched: 0,
  current: null, unavailableFolders: [], needsFfmpeg: 0, skippedCloud: 0, lastScanAt: null,
}
let scanSt: T.ScanStatus = { ...IDLE_SCAN, lastScanAt: Date.now() - 3600_000, unavailableFolders: ['D:\\Backup'], needsFfmpeg: 3, skippedCloud: 12 }
let scanTimer: ReturnType<typeof setInterval> | null = null
function runScan(): T.ScanStatus {
  if (scanTimer) return scanSt
  const total = 240
  scanSt = { ...IDLE_SCAN, phase: 'scanning', filesSeen: total, unavailableFolders: scanSt.unavailableFolders, needsFfmpeg: scanSt.needsFfmpeg, skippedCloud: scanSt.skippedCloud }
  scanTimer = setInterval(() => {
    const s = scanSt
    if (s.phase === 'scanning') {
      s.filesProcessed = Math.min(total, s.filesProcessed + 20)
      s.added = Math.floor(s.filesProcessed * 0.6); s.updated = Math.floor(s.filesProcessed * 0.1); s.grouped = Math.floor(s.filesProcessed * 0.05)
      s.current = `C:\\Users\\you\\Music\\Album ${s.filesProcessed}\\track.flac`
      if (s.filesProcessed >= total) { s.phase = 'matching'; s.matchTotal = 40; s.current = null }
    } else if (s.phase === 'matching') {
      s.matchDone = Math.min(s.matchTotal, s.matchDone + 5); s.matched = Math.floor(s.matchDone * 0.8)
      if (s.matchDone >= s.matchTotal) {
        s.phase = 'idle'; s.lastScanAt = Date.now()
        clearInterval(scanTimer!); scanTimer = null
        emit('library:scan', structuredClone(s)); emit('library:changed', { trackIds: [] }); return
      }
    }
    emit('library:scan', structuredClone(s))
  }, 250)
  emit('library:scan', structuredClone(scanSt))
  return structuredClone(scanSt)
}
function fileCountOf(id: number) { return files.filter((f) => f.trackId === id).length }
function syncCount(id: number) { const t = tracks.find((x) => x.id === id); if (t) t.fileCount = Math.max(1, fileCountOf(id)) }
function candidatesFor(t: T.Track, q: string | null): T.OnlineMatch[] {
  const title = q?.trim() || t.title
  return [
    { id: 'deezer:1001', title, artist: t.artist === 'Unknown artist' ? 'Lumen Drift' : t.artist, album: 'Night Shift', albumArtist: null, genre: 'Electronic', year: 2019, trackNo: 3, durationMs: t.durationMs, isrc: null, coverUrl: null, score: 0.91 },
    { id: 'itunes:2002', title: title + ' (Remastered)', artist: t.artist, album: 'Greatest Hits', albumArtist: null, genre: 'Pop', year: 2022, trackNo: 7, durationMs: t.durationMs + 4000, isrc: null, coverUrl: null, score: 0.66 },
    { id: 'deezer:1003', title: title + ' - Live', artist: t.artist, album: 'Live Sessions', albumArtist: null, genre: null, year: 2020, trackNo: null, durationMs: t.durationMs + 31000, isrc: null, coverUrl: null, score: 0.38 },
  ]
}

const mockWindows = new Map<string, Window>()
const wait = <R,>(v: R, ms = 60) => new Promise<R>((r) => setTimeout(() => r(v), ms))

export async function handle(cmd: string, a: Record<string, unknown>): Promise<unknown> {
  switch (cmd) {
    case 'player_get_state': return wait(structuredClone(ps), 0)
    case 'player_play_tracks': {
      ps.queue = (a.trackIds as number[]).map(byId); ps.context = (a.context as string) ?? null; setCurrent(a.startIndex as number); return
    }
    case 'player_toggle': ps.status = ps.status === 'playing' ? 'paused' : ps.current ? 'playing' : 'stopped'; pushState(); return
    case 'player_play': if (ps.current) ps.status = 'playing'; pushState(); return
    case 'player_pause': ps.status = 'paused'; pushState(); return
    case 'player_stop': ps.status = 'stopped'; ps.positionMs = 0; pushState(); return
    case 'player_next': if ((ps.queueIndex ?? -1) + 1 < ps.queue.length) setCurrent((ps.queueIndex ?? 0) + 1); return
    case 'player_prev': if (ps.positionMs > 3000 || !ps.queueIndex) { ps.positionMs = 0; pushState() } else setCurrent(ps.queueIndex - 1); return
    case 'player_seek': ps.positionMs = a.positionMs as number; emit('player:position', { positionMs: ps.positionMs, durationMs: ps.durationMs }); return
    case 'player_set_volume': ps.volume = a.volume as number; pushState(); return
    case 'player_set_muted': ps.muted = a.muted as boolean; pushState(); return
    case 'player_set_shuffle': ps.shuffle = a.shuffle as boolean; pushState(); return
    case 'player_set_repeat': ps.repeat = a.mode as T.RepeatMode; pushState(); return
    case 'player_queue_add': {
      const add = (a.trackIds as number[]).map(byId)
      if (a.playNext) ps.queue.splice((ps.queueIndex ?? -1) + 1, 0, ...add); else ps.queue.push(...add)
      if (ps.queueIndex === null && ps.queue.length) setCurrent(0); else pushState(); return
    }
    case 'player_queue_remove': {
      const i = a.index as number; ps.queue.splice(i, 1)
      if (ps.queueIndex !== null && i < ps.queueIndex) ps.queueIndex--; else if (i === ps.queueIndex) setCurrent(Math.min(i, ps.queue.length - 1))
      pushState(); return
    }
    case 'player_queue_move': {
      const from = a.from as number, to = a.to as number; const cur = ps.current
      const [t] = ps.queue.splice(from, 1); ps.queue.splice(to, 0, t); ps.queueIndex = cur ? ps.queue.findIndex((x) => x.id === cur.id) : null; pushState(); return
    }
    case 'player_queue_jump': setCurrent(a.index as number); return
    case 'player_queue_clear': ps.queue = ps.current ? [ps.current] : []; ps.queueIndex = ps.current ? 0 : null; pushState(); return
    case 'player_set_sleep_timer': ps.sleepTimerMs = a.minutes ? (a.minutes as number) * 60000 : null; ps.sleepAtEndOfTrack = !!a.endOfTrack; pushState(); return
    case 'player_list_devices': return ['Default output', 'Speakers (Realtek Audio)', 'Headphones (USB DAC)']

    case 'library_list_tracks': {
      const q = a.query as T.TrackQuery; let out = tracks
      if (q.search) { const s = q.search.toLowerCase(); out = out.filter((t) => `${t.title} ${t.artist} ${t.album} ${t.genre}`.toLowerCase().includes(s)) }
      if (q.artist) out = out.filter((t) => t.artist === q.artist)
      if (q.album) out = out.filter((t) => t.album === q.album)
      if (q.favoritesOnly) out = out.filter((t) => t.favorite)
      out = sortTracks(out, q.sort)
      if (q.offset) out = out.slice(q.offset)
      if (q.limit) out = out.slice(0, q.limit)
      return wait(structuredClone(out))
    }
    case 'library_get_track': return byId(a.id as number)
    case 'library_update_track': { const t = byId(a.id as number); Object.assign(t, Object.fromEntries(Object.entries(a.patch as object).filter(([, v]) => v !== undefined))); emit('library:changed', { trackIds: [t.id] }); return t }
    case 'library_delete_tracks': { for (const id of a.ids as number[]) { const i = tracks.findIndex((t) => t.id === id); if (i >= 0) tracks.splice(i, 1) } emit('library:changed', { trackIds: a.ids }); return }
    case 'library_set_favorite': byId(a.id as number).favorite = a.favorite as boolean; emit('library:changed', { trackIds: [a.id] }); return
    case 'library_list_artists': return ARTISTS.map((n) => { const ts = tracks.filter((t) => t.artist === n); return { name: n, trackCount: ts.length, coverPath: null, totalPlays: ts.reduce((s, t) => s + t.playCount, 0) } })
    case 'library_list_albums': {
      const out: T.AlbumSummary[] = []
      for (const [artist, albs] of albumsByArtist) {
        if (a.artist && a.artist !== artist) continue
        for (const al of new Set(albs)) { const ts = tracks.filter((t) => t.album === al && t.artist === artist); if (ts.length) out.push({ name: al, artist, year: ts[0].year, trackCount: ts.length, coverPath: null }) }
      }
      return out
    }
    case 'library_set_cover': return byId(a.id as number)
    case 'library_find_missing': return []
    case 'updates_status': return structuredClone(updSt)
    case 'updates_check': {
      updSt = { ...updSt, phase: 'checking' }; pushUpd()
      await wait(null, 700)
      updSt = { ...updSt, phase: 'idle', lastCheckAt: Date.now(), lastError: null }; pushUpd()
      return structuredClone(updSt)
    }
    case 'updates_skip': updSt = { ...updSt, skippedVersion: a.version as string | null }; pushUpd(); return structuredClone(updSt)
    case 'updates_install': {
      if (updTimer) return
      updSt = { ...updSt, phase: 'downloading', progress: 0, lastError: null }; pushUpd()
      updTimer = setInterval(() => {
        updSt = { ...updSt, progress: Math.min(1, updSt.progress + 0.08) }
        if (updSt.progress >= 1) { clearInterval(updTimer!); updTimer = null; updSt = { ...updSt, phase: 'installing' } }
        pushUpd()
      }, 300)
      return
    }
    case 'app_version_info': return { current: '0.2.0', previous: qs.get('changelog') || '0.2.0' } satisfies T.VersionInfo
    case 'library_scan': return runScan()
    case 'library_scan_status': return structuredClone(scanSt)
    case 'library_track_files': return wait(structuredClone(files.filter((f) => f.trackId === a.trackId).sort((x, y) => Number(y.primary) - Number(x.primary))
      .concat(fileCountOf(a.trackId as number) ? [] : [mkFile(900 + (a.trackId as number), a.trackId as number, byId(a.trackId as number).path, byId(a.trackId as number).format, { primary: true })])), 80)
    case 'library_set_primary_file': { for (const f of files) if (f.trackId === a.trackId) f.primary = f.id === a.fileId; emit('library:changed', { trackIds: [a.trackId] }); return byId(a.trackId as number) }
    case 'library_split_file': {
      const f = files.find((x) => x.id === a.fileId)!; const old = f.trackId; const src = byId(old)
      const t = { ...src, id: nextTrackId++, fileCount: 1 }; tracks.push(t); f.trackId = t.id; f.primary = true
      if (!files.some((x) => x.trackId === old && x.primary)) { const r = files.find((x) => x.trackId === old); if (r) r.primary = true }
      syncCount(old); syncCount(t.id); emit('library:changed', { trackIds: [old, t.id] }); return t
    }
    case 'library_merge_tracks': {
      const ids = a.otherIds as number[]
      for (const id of ids) {
        const own = files.filter((f) => f.trackId === id)
        if (!own.length) { const s = byId(id); files.push(mkFile(nextFileId++, a.targetId as number, s.path, s.format)) } else own.forEach((f) => { f.trackId = a.targetId as number; f.primary = false })
        const i = tracks.findIndex((t) => t.id === id); if (i >= 0) tracks.splice(i, 1)
      }
      const tgt = byId(a.targetId as number)
      if (!files.some((f) => f.trackId === tgt.id)) files.push(mkFile(nextFileId++, tgt.id, tgt.path, tgt.format, { primary: true }))
      if (!files.some((f) => f.trackId === tgt.id && f.primary)) files.find((f) => f.trackId === tgt.id)!.primary = true
      tgt.fileCount = Math.max(1, fileCountOf(tgt.id)); emit('library:changed', { trackIds: [tgt.id, ...ids] }); return tgt
    }
    case 'library_match_candidates': return wait(candidatesFor(byId(a.trackId as number), a.query as string | null), 700)
    case 'library_apply_match': {
      const t = byId(a.trackId as number); const c = a.candidate as T.OnlineMatch | null
      if (!c) t.matchStatus = 'none'
      else { t.matchStatus = 'manual'; t.title = c.title; t.artist = c.artist; t.album ??= c.album; t.year ??= c.year; t.genre ??= c.genre; t.sourceUrl = 'https://www.' + c.id.split(':')[0] + '.com/track/' + c.id.split(':')[1] }
      emit('library:changed', { trackIds: [t.id] }); return t
    }
    case 'library_rematch': for (const id of a.trackIds as number[]) { const t = byId(id); if (t.source === 'local') t.matchStatus = 'pending' } emit('library:changed', { trackIds: a.trackIds }); return

    case 'playlist_list': return structuredClone([...playlists].sort((x, y) => Number(y.pinned) - Number(x.pinned) || x.position - y.position))
    case 'playlist_get': return structuredClone(plDetail(a.id as number))
    case 'playlist_create': {
      const p: T.Playlist = { id: Math.max(...playlists.map((x) => x.id)) + 1, name: a.name as string, description: (a.description as string) ?? null, coverPath: null, smartRules: (a.smartRules as T.SmartRules) ?? null, trackCount: 0, durationMs: 0, pinned: false, position: playlists.length, createdAt: Date.now(), updatedAt: Date.now() }
      playlists.push(p); emit('playlists:changed', null); return p
    }
    case 'playlist_update': { const p = playlists.find((x) => x.id === a.id)!; Object.assign(p, Object.fromEntries(Object.entries(a.patch as object).filter(([, v]) => v !== undefined && v !== null))); emit('playlists:changed', null); return p }
    case 'playlist_set_cover': { const p = playlists.find((x) => x.id === a.id)!; p.coverPath = (a.source as string | null) ?? null; p.updatedAt = Date.now(); emit('playlists:changed', null); return structuredClone(p) }
    case 'playlist_delete': playlists = playlists.filter((x) => x.id !== a.id); emit('playlists:changed', null); return
    case 'playlist_duplicate': { const p = await handle('playlist_create', { name: (playlists.find((x) => x.id === a.id)!.name) + ' copy' }) as T.Playlist; plTracks.set(p.id, [...(plTracks.get(a.id as number) ?? [])]); return p }
    case 'playlist_add_tracks': { const l = plTracks.get(a.id as number) ?? []; l.push(...(a.trackIds as number[])); plTracks.set(a.id as number, l); emit('playlists:changed', null); return }
    case 'playlist_remove_tracks': { const l = plTracks.get(a.id as number) ?? []; const rm = new Set(a.positions as number[]); plTracks.set(a.id as number, l.filter((_, i) => !rm.has(i))); emit('playlists:changed', null); return }
    case 'playlist_move_track': { const l = plTracks.get(a.id as number) ?? []; const [x] = l.splice(a.from as number, 1); l.splice(a.to as number, 0, x); return }
    case 'playlist_reorder': (a.ids as number[]).forEach((id, i) => { const p = playlists.find((x) => x.id === id); if (p) p.position = i }); return
    case 'playlist_preview_smart': return wait(smartTracks(a.rules as T.SmartRules).slice(0, 200))
    case 'playlist_export_m3u': return
    case 'playlist_import_m3u': return handle('playlist_create', { name: 'Imported playlist' })

    case 'stats_overview': return wait(stat(a.range as T.StatsRange, a.from as string | undefined, a.to as string | undefined), 120)
    case 'stats_months': return wait(mockMonths(), 80)
    case 'stats_compare': return wait(mockCompare(a.from as string, a.to as string, a.prevFrom as string | undefined, a.prevTo as string | undefined), 100)
    case 'stats_history': return tracks.slice(0, a.limit as number).map((t, i) => ({ track: t, playedAt: Date.now() - i * 1800000, listenedMs: t.durationMs, completed: i % 5 !== 0, skipped: i % 5 === 0 }))
    case 'stats_clear_history': return

    case 'lyrics_get': return wait(lyricsFor(a.trackId as number), 300)
    case 'lyrics_save': return { ...lyricsFor(a.trackId as number), plain: a.text as string }
    case 'lyrics_set_offset': return
    case 'lyrics_search': {
      const t = byId(a.trackId as number)
      const base = lyricsFor(t.id)
      const lrc = (base.synced ?? []).map((l) => `[${String(Math.floor(l.timeMs / 60000)).padStart(2, '0')}:${((l.timeMs % 60000) / 1000).toFixed(2).padStart(5, '0')}]${l.text}`).join('\n')
      const q = (a.query as string | null)?.trim()
      return wait<T.LyricsCandidate[]>([
        { source: 'lrclib', title: q || t.title, artist: t.artist, album: t.album, durationMs: t.durationMs + 400, syncedLrc: lrc, plain: base.plain, instrumental: false, score: 0.96 },
        { source: 'netease', title: (q || t.title) + ' (Live)', artist: t.artist, album: null, durationMs: t.durationMs + 6000, syncedLrc: lrc, plain: base.plain, instrumental: false, score: 0.74 },
        { source: 'kugou', title: q || t.title, artist: '木林森 ' + t.artist, album: null, durationMs: t.durationMs - 2200, syncedLrc: null, plain: base.plain, instrumental: false, score: 0.58 },
        { source: 'youtube', title: t.title, artist: t.artist, album: null, durationMs: null, syncedLrc: null, plain: (base.plain ?? '').split('\n').slice(0, 8).join('\n'), instrumental: false, score: 0.35 },
      ], 700)
    }
    case 'lyrics_apply': {
      const c = a.candidate as T.LyricsCandidate
      const synced = c.syncedLrc ? c.syncedLrc.split('\n').map((ln) => { const m = /^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/.exec(ln); return m ? { timeMs: Math.round((+m[1] * 60 + +m[2]) * 1000), text: m[3] } : null }).filter(Boolean) as T.LyricLine[] : null
      return { trackId: a.trackId as number, synced, plain: c.plain, instrumental: c.instrumental, source: c.source, offsetMs: 0 }
    }
    case 'player_set_visualizer': vizOn = !!a.enabled; return

    case 'radio_from_track': return tracks.slice(5, 5 + (a.limit as number))
    case 'radio_suggestions': return wait(Array.from({ length: 8 }, (_, i) => ({ title: `${pick(WORDS)} ${pick(WORDS)}`, artist: pick(ARTISTS), album: null, durationMs: 200000, coverUrl: null, isrc: null, libraryTrackId: i === 2 ? 3 : null })), 200)

    case 'youtube_status': case 'youtube_sign_in': case 'youtube_sign_in_cancel': case 'youtube_sign_out': case 'youtube_feed': case 'youtube_channels': case 'youtube_set_channel_included': case 'youtube_playlist_items': return ytAction(cmd, a)
    case 'recommend_feed': return wait(recFeed(!!a.refresh), a.refresh ? 900 : 500)
    case 'recommend_feedback': if (a.action === 'undo') recHidden.delete(a.id as string); else recHidden.add(a.id as string); return
    case 'recommend_profile': return wait(recProfile(), 150)
    case 'recommend_preview_url': return wait(null, 80)

    case 'download_resolve': {
      const input = a.input as string
      if (/^https?:/.test(input)) return wait({ kind: 'playlist', title: 'Imported playlist', coverUrl: null, items: [resolved('Blinding Lights', 'The Weeknd'), resolved('Midnight City', 'M83'), resolved(tracks[0].title, tracks[0].artist, 1), resolved('Take On Me', 'a-ha')] }, 500)
      const [artist, title] = input.includes(' - ') ? input.split(' - ') : ['Unknown Artist', input]
      return wait({ kind: 'search', title: input, coverUrl: null, items: [resolved(title, artist)] }, 400)
    }
    case 'download_search': return wait(Array.from({ length: 8 }, (_, i) => ({ source: a.source as T.SearchSource, url: 'https://youtube.com/watch?v=' + i, title: `${a.query} ${i ? '(Live)' : '(Official Audio)'}`, artist: 'Some Channel', album: null, durationMs: 190000 + i * 4000, thumbnailUrl: null, viewCount: 1200000 / (i + 1), isrc: null })), 400)
    case 'download_enqueue': {
      const ids: string[] = []
      for (const r of a.requests as T.DownloadRequest[]) {
        const j: T.DownloadJob = { id: crypto.randomUUID(), request: r, status: 'queued', progress: 0, speed: null, eta: null, error: null, chosen: null, candidates: [], trackId: null, createdAt: Date.now(), updatedAt: Date.now() }
        jobs.unshift(j); ids.push(j.id); simulate(j, ids.length === 2 || r.track.title.endsWith('Reprise'))
      }
      return ids
    }
    case 'download_list_jobs': return structuredClone(jobs)
    case 'download_cancel': { const j = jobs.find((x) => x.id === a.jobId); if (j) { j.status = 'cancelled'; emitJob(j) } return }
    case 'download_retry': { const j = jobs.find((x) => x.id === a.jobId); if (j) { j.progress = 0; simulate(j, false) } return }
    case 'download_pick_candidate': { const j = jobs.find((x) => x.id === a.jobId); if (j) { j.progress = 0; simulate(j, false) } return }
    case 'download_clear_finished': jobs = jobs.filter((j) => !['done', 'failed', 'cancelled', 'skipped'].includes(j.status)); return
    case 'tools_status': return { ytDlpVersion: '2025.01.15', ffmpegVersion: '7.1', installing: false }
    case 'tools_install': return { ytDlpVersion: '2025.01.15', ffmpegVersion: '7.1', installing: false }

    case 'settings_get': return structuredClone(settings)
    case 'settings_update': settings = a.settings as T.Settings; emit('settings:changed', structuredClone(settings)); return structuredClone(settings)
    case 'app_paths': return { appData: 'C:\\Users\\you\\AppData\\Roaming\\app.foxtrot.player', covers: '...\\covers', tools: '...\\tools', musicDir: settings.musicDir, version: '0.1.0 (mock)' }
    case 'bridge_status': return { running: settings.bridgeEnabled, port: settings.bridgePort, error: null }
    case 'bridge_regenerate_token': settings = { ...settings, bridgeToken: Math.random().toString(16).slice(2).padEnd(32, '0').slice(0, 32) }; emit('settings:changed', structuredClone(settings)); return settings.bridgeToken
    case 'window_toggle_mini': case 'window_show_main': return
    case 'window_open_overlay': { // the browser mock opens a popup that renders ?overlay=<id>
      const label = String(a.label)
      if (!/^overlay-[A-Za-z0-9_-]{1,64}$/.test(label)) throw new Error('overlay label must start with "overlay-"')
      const w = mockWindows.get(label)
      if (w && !w.closed) { w.focus(); return }
      const feat = `popup,width=${Math.round(Number(a.width))},height=${Math.round(Number(a.height))}` + (a.x != null ? `,left=${a.x},top=${a.y}` : '')
      const win = window.open(location.pathname + '?overlay=' + encodeURIComponent(label.slice(8)), label, feat)
      if (win) mockWindows.set(label, win)
      return
    }
    case 'window_close_overlay': { mockWindows.get(String(a.label))?.close(); mockWindows.delete(String(a.label)); return }
    case 'window_set_click_through': return
    case 'window_list_overlays': return [...mockWindows.entries()].filter(([, w]) => !w.closed).map(([l]) => l)
    case 'app_notify': {
      try {
        if (typeof Notification !== 'undefined' && Notification.permission === 'granted') new Notification(String(a.title), { body: (a.body as string) ?? undefined })
        else console.info('[mock notify]', a.title, a.body ?? '')
      } catch { /* ignore */ }
      return
    }
  }
  throw new Error('mock: unknown command ' + cmd)
}
