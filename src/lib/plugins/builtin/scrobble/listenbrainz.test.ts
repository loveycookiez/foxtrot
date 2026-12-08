import { describe, expect, it, vi } from 'vitest'
import { DEFAULT_SERVER, normalizeServer, submit, submitBody, validateToken, type FetchFn } from './listenbrainz'

const client = { name: 'Foxtrot', version: '0.2.2' }
const res = (status: number, body: unknown = {}) => new Response(JSON.stringify(body), { status })

describe('normalizeServer', () => {
  it('defaults to ListenBrainz and trims slashes', () => {
    expect(normalizeServer('')).toBe(DEFAULT_SERVER)
    expect(normalizeServer(undefined)).toBe(DEFAULT_SERVER)
    expect(normalizeServer(' https://lb.example.org/ ')).toBe('https://lb.example.org')
    expect(normalizeServer('https://example.org/apis/listenbrainz/')).toBe('https://example.org/apis/listenbrainz')
  })
  it('refuses anything but plain https URLs', () => {
    expect(normalizeServer('http://lb.example.org')).toBeNull()
    expect(normalizeServer('not a url')).toBeNull()
    expect(normalizeServer('https://lb.example.org/?x=1')).toBeNull()
  })
})

describe('submitBody', () => {
  const l = { listenedAt: 1_700_000_000, meta: { artist: 'Artist', title: 'Song', album: 'LP', durationMs: 200_000, isrc: 'X1', trackNo: 2 } }

  it('builds a single listen', () => {
    expect(submitBody([l], client)).toEqual({
      listen_type: 'single',
      payload: [{
        listened_at: 1_700_000_000,
        track_metadata: {
          artist_name: 'Artist', track_name: 'Song', release_name: 'LP',
          additional_info: { media_player: 'Foxtrot', submission_client: 'Foxtrot', submission_client_version: '0.2.2', duration_ms: 200_000, isrc: 'X1', tracknumber: 2 },
        },
      }],
    })
  })

  it('sends a backlog as an import', () => {
    const b = submitBody([l, { ...l, listenedAt: l.listenedAt + 300 }], client)
    expect(b.listen_type).toBe('import')
    expect(b.payload).toHaveLength(2)
  })

  it('sends playing now without a timestamp or optional fields', () => {
    const b = submitBody([], { name: 'Foxtrot' }, { artist: 'A', title: 'T' })
    expect(b).toEqual({ listen_type: 'playing_now', payload: [{ track_metadata: { artist_name: 'A', track_name: 'T', additional_info: { media_player: 'Foxtrot', submission_client: 'Foxtrot' } } }] })
  })
})

describe('submit', () => {
  it('posts JSON with the token and returns the status', async () => {
    const f = vi.fn<FetchFn>(async () => res(200, { status: 'ok' }))
    expect(await submit('https://lb.test', 'tok', { a: 1 }, undefined, f)).toBe(200)
    const [url, init] = f.mock.calls[0]
    expect(url).toBe('https://lb.test/1/submit-listens')
    expect(init?.method).toBe('POST')
    expect((init?.headers as Record<string, string>).Authorization).toBe('Token tok')
    expect(init?.body).toBe('{"a":1}')
  })
  it('returns null on a network error', async () => {
    expect(await submit('https://lb.test', 't', {}, undefined, async () => { throw new TypeError('Failed to fetch') })).toBeNull()
  })
  it('returns null when aborted', async () => {
    const ctl = new AbortController()
    const f: FetchFn = (_u, init) => new Promise((_, rej) => init?.signal?.addEventListener('abort', () => rej(new DOMException('aborted', 'AbortError'))))
    const p = submit('https://lb.test', 't', {}, ctl.signal, f)
    ctl.abort()
    expect(await p).toBeNull()
  })
})

describe('validateToken', () => {
  it('returns the user name for a valid token', async () => {
    expect(await validateToken('https://lb.test', 't', undefined, async () => res(200, { valid: true, user_name: 'fox' }))).toEqual({ ok: true, user: 'fox' })
  })
  it('reports an invalid token', async () => {
    expect(await validateToken('https://lb.test', 't', undefined, async () => res(200, { valid: false }))).toEqual({ ok: false, reason: 'invalid' })
    expect(await validateToken('https://lb.test', 't', undefined, async () => res(401))).toEqual({ ok: false, reason: 'invalid' })
  })
  it('reports network trouble separately', async () => {
    expect(await validateToken('https://lb.test', 't', undefined, async () => res(502))).toEqual({ ok: false, reason: 'network' })
    expect(await validateToken('https://lb.test', 't', undefined, async () => { throw new TypeError('offline') })).toEqual({ ok: false, reason: 'network' })
  })
})
