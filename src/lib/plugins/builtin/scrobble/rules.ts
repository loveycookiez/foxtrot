/**
 * When does a play count as a listen? Pure functions, unit-tested in rules.test.ts.
 *
 * The usual scrobble rule (ListenBrainz and Last.fm): a song counts once it has actually been
 * played for half its length or 4 minutes, whichever comes first. Only real playback counts:
 * skipping ahead with a seek earns nothing, and pausing doesn't either.
 */

export const MAX_THRESHOLD_MS = 4 * 60_000
/** Position updates arrive every ~250 ms; this much timing jitter is still "playing", not a seek. */
export const SLACK_MS = 1500
/** A counted song that jumps back to its first seconds is a new play (repeat one, or "previous"). */
const REPLAY_START_MS = 5000
const REPLAY_JUMP_MS = 10_000

export function listenThresholdMs(durationMs: number): number {
  return durationMs > 0 ? Math.min(durationMs / 2, MAX_THRESHOLD_MS) : MAX_THRESHOLD_MS
}

export interface PlaySession {
  trackId: number
  /** When this play started (ms since epoch), the `listened_at` of the listen. */
  startedAt: number
  durationMs: number
  /** Time actually played so far. */
  listenedMs: number
  lastPosMs: number
  lastAt: number
  /** Already queued as a listen. */
  counted: boolean
}

export function startSession(trackId: number, durationMs: number, posMs: number, now: number): PlaySession {
  const pos = Math.max(0, posMs)
  return { trackId, startedAt: now - pos, durationMs: Math.max(0, durationMs), listenedMs: 0, lastPosMs: pos, lastAt: now, counted: false }
}

/**
 * A new position report. Forward movement no larger than the wall-clock time since the last
 * report (plus jitter) is playback and is credited; anything else (a seek either way, or a
 * report while not playing) only moves the reference point.
 */
export function advance(s: PlaySession, posMs: number, durationMs: number, now: number, playing: boolean): PlaySession {
  const dPos = posMs - s.lastPosMs
  const dWall = Math.max(0, now - s.lastAt)
  const credit = playing && dPos > 0 && dPos <= dWall + SLACK_MS ? dPos : 0
  return {
    ...s,
    durationMs: durationMs > 0 ? durationMs : s.durationMs,
    listenedMs: s.listenedMs + credit,
    lastPosMs: posMs,
    lastAt: now,
  }
}

/** Move the reference point without crediting anything (on pause, resume or a status change). */
export function resync(s: PlaySession, posMs: number, now: number): PlaySession {
  return { ...s, lastPosMs: posMs, lastAt: now }
}

export function shouldCount(s: PlaySession): boolean {
  return !s.counted && s.listenedMs >= listenThresholdMs(s.durationMs)
}

/** The same song started over after it was counted: begin a new session for it. */
export function isReplay(s: PlaySession, posMs: number): boolean {
  return s.counted && posMs < REPLAY_START_MS && s.lastPosMs - posMs > REPLAY_JUMP_MS
}

// ---------------------------------------------------------------- what gets sent

export interface ListenMeta {
  artist: string
  title: string
  album?: string
  durationMs?: number
  isrc?: string
  trackNo?: number
}

export interface TrackLike {
  title: string
  artist: string
  album?: string | null
  durationMs?: number | null
  isrc?: string | null
  trackNo?: number | null
}

const PLACEHOLDER_ARTISTS = new Set(['', 'unknown', 'unknown artist', 'various', 'various artists', 'va', 'n/a', 'none', 'no artist'])

/** The metadata to submit, or null when the song can't be scrobbled (no title or no real artist). */
export function trackMeta(t: TrackLike): ListenMeta | null {
  const title = (t.title ?? '').trim()
  const artist = (t.artist ?? '').trim()
  if (!title || PLACEHOLDER_ARTISTS.has(artist.toLowerCase())) return null
  const m: ListenMeta = { artist, title }
  const album = (t.album ?? '').trim()
  if (album) m.album = album
  if (t.durationMs && t.durationMs > 0) m.durationMs = Math.round(t.durationMs)
  const isrc = (t.isrc ?? '').trim()
  if (isrc) m.isrc = isrc
  if (t.trackNo && t.trackNo > 0) m.trackNo = t.trackNo
  return m
}
