/**
 * ListenBrainz API client (https://listenbrainz.readthedocs.io/en/latest/users/api/core.html).
 * The API sends `Access-Control-Allow-Origin: *`, so the webview calls it directly.
 */
import type { ListenMeta } from './rules'
import type { QueuedListen } from './queue'

export const DEFAULT_SERVER = 'https://api.listenbrainz.org'
const TIMEOUT_MS = 15_000

export type ListenType = 'single' | 'import' | 'playing_now'
export type FetchFn = (input: string, init?: RequestInit) => Promise<Response>

export interface Client { name: string; version?: string }

/** `https://host[/path]` without a trailing slash, or null if it isn't an https URL. */
export function normalizeServer(raw: string | null | undefined): string | null {
  const s = (raw ?? '').trim() || DEFAULT_SERVER
  let u: URL
  try { u = new URL(s) } catch { return null }
  if (u.protocol !== 'https:' || u.search || u.hash) return null
  return (u.origin + u.pathname).replace(/\/+$/, '')
}

export function listenPayload(meta: ListenMeta, listenedAt: number | null, client: Client) {
  const info: Record<string, string | number> = { media_player: client.name, submission_client: client.name }
  if (client.version) info.submission_client_version = client.version
  if (meta.durationMs) info.duration_ms = meta.durationMs
  if (meta.isrc) info.isrc = meta.isrc
  if (meta.trackNo) info.tracknumber = meta.trackNo
  const track_metadata: Record<string, unknown> = { artist_name: meta.artist, track_name: meta.title, additional_info: info }
  if (meta.album) track_metadata.release_name = meta.album
  return listenedAt === null ? { track_metadata } : { listened_at: listenedAt, track_metadata }
}

/** Request body for submit-listens. `playing_now` takes one listen without a timestamp. */
export function submitBody(listens: QueuedListen[], client: Client, nowPlaying?: ListenMeta) {
  if (nowPlaying) return { listen_type: 'playing_now' as const, payload: [listenPayload(nowPlaying, null, client)] }
  return {
    listen_type: (listens.length === 1 ? 'single' : 'import') as ListenType,
    payload: listens.map((l) => listenPayload(l.meta, l.listenedAt, client)),
  }
}

/** fetch with a timeout that also follows `signal`. Network errors and timeouts reject. */
async function request(fetchFn: FetchFn, url: string, init: RequestInit, signal?: AbortSignal): Promise<Response> {
  const ctl = new AbortController()
  const abort = () => ctl.abort()
  const timer = setTimeout(abort, TIMEOUT_MS)
  signal?.addEventListener('abort', abort, { once: true })
  try {
    return await fetchFn(url, { ...init, signal: ctl.signal })
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', abort)
  }
}

/** POST /1/submit-listens. Returns the HTTP status, or null for a network error or timeout. */
export async function submit(server: string, token: string, body: unknown, signal?: AbortSignal, fetchFn: FetchFn = fetch): Promise<number | null> {
  try {
    const r = await request(fetchFn, `${server}/1/submit-listens`, {
      method: 'POST',
      headers: { Authorization: `Token ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }, signal)
    return r.status
  } catch {
    return null
  }
}

export type TokenCheck = { ok: true; user: string } | { ok: false; reason: 'invalid' | 'network' }

/** GET /1/validate-token. */
export async function validateToken(server: string, token: string, signal?: AbortSignal, fetchFn: FetchFn = fetch): Promise<TokenCheck> {
  try {
    const r = await request(fetchFn, `${server}/1/validate-token`, { headers: { Authorization: `Token ${token}` } }, signal)
    if (r.status === 401 || r.status === 400) return { ok: false, reason: 'invalid' }
    if (!r.ok) return { ok: false, reason: 'network' }
    const j = (await r.json()) as { valid?: boolean; user_name?: string }
    return j.valid && j.user_name ? { ok: true, user: j.user_name } : { ok: false, reason: 'invalid' }
  } catch {
    return { ok: false, reason: 'network' }
  }
}
