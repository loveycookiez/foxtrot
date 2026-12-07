/**
 * The scrobble plugin end to end, against a fake PluginApi and a fake fetch: player events in,
 * HTTP requests out. Timers are fake, so minutes of playback take no time.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PlayerState, Track } from '../../../api'
import type { PluginApi } from '../../types'

vi.mock('../../../api', () => ({ updatesApi: { versionInfo: async () => ({ current: '9.9.9', previous: null }) } }))
const appSettings = { loaded: true }
vi.mock('../../../stores/settings.svelte', () => ({ settings: appSettings }))
vi.mock('./Status.svelte', () => ({ default: {} }))
// the icon barrel is thousands of modules; the plugin only needs a component reference
vi.mock('@lucide/svelte', () => ({ Radio: {} }))

const { default: plugin } = await import('../scrobble')
const { MAX_QUEUE } = await import('./queue')
const { QUEUE_KEY } = await import('./store')

/** Position report interval in the harness (the app reports every ~250 ms; 1 s is within the jitter allowance). */
const STEP = 1000

const track = (id: number, durationMs = 180_000, artist = 'Artist'): Track =>
  ({ id, title: `Song ${id}`, artist, album: 'LP', durationMs, isrc: null, trackNo: null } as unknown as Track)

interface Sent { url: string; body: { listen_type: string; payload: { listened_at?: number; track_metadata: { track_name: string } }[] } }

function harness(opts: { token?: string; nowPlaying?: boolean; stored?: unknown[]; legacy?: unknown } = {}) {
  const listeners = new Map<string, ((p: unknown) => void)[]>()
  const watchers: { read: () => unknown; cb: (v: never) => void; last: string }[] = []
  const store = new Map<string, unknown>(opts.legacy !== undefined ? [['queue', opts.legacy]] : [])
  if (opts.stored) localStorage.setItem(QUEUE_KEY, JSON.stringify(opts.stored))
  const ctl = new AbortController()
  const state = { status: 'stopped', current: null, positionMs: 0, durationMs: 0 } as unknown as PlayerState
  const toasts: string[] = []
  let section: Record<string, unknown> | null = null

  const runWatchers = () => {
    for (const w of watchers) {
      const v = w.read(); const k = JSON.stringify(v)
      if (k !== w.last) { w.last = k; w.cb(v as never) }
    }
  }
  const api = {
    signal: ctl.signal,
    player: { get state() { return state }, get current() { return state.current } },
    storage: { get: (k: string, d: unknown) => (store.has(k) ? store.get(k) : d), set: (k: string, v: unknown) => store.set(k, v), delete: (k: string) => store.delete(k) },
    on: (ev: string, cb: (p: unknown) => void) => { listeners.set(ev, [...(listeners.get(ev) ?? []), cb]); return () => {} },
    watch: (read: () => unknown, cb: (v: never) => void) => { const v = read(); watchers.push({ read, cb, last: JSON.stringify(v) }); cb(v as never); return () => {} },
    after: (ms: number, fn: () => void) => { const t = setTimeout(fn, ms); return () => clearTimeout(t) },
    every: (ms: number, fn: () => void) => { const t = setInterval(fn, ms); return () => clearInterval(t) },
    toast: { error: (m: string) => toasts.push(m), info: () => {}, success: () => {}, show: () => {} },
    registerSettingsSection: (_c: unknown, props: Record<string, unknown>) => { section = props; return () => {} },
    registerCommand: () => () => {},
  } as unknown as PluginApi

  const settings = { service: 'listenbrainz', token: opts.token ?? 'tok', nowPlaying: opts.nowPlaying ?? false, server: 'https://lb.test' }
  const teardown = plugin.setup(api, settings as never)

  const emit = (ev: string, p: unknown) => listeners.get(ev)?.forEach((cb) => cb(p))
  return {
    store, toasts, ctl, teardown, runWatchers,
    /** The saved queue. */
    queue: () => JSON.parse(localStorage.getItem(QUEUE_KEY) ?? '[]') as { meta: { title: string } }[],
    get section() { return section as { view: { value: { queued: number; user: string | null; error: string | null } } } },
    play(t: Track) { Object.assign(state, { current: t, status: 'playing', positionMs: 0, durationMs: t.durationMs }); runWatchers(); emit('player:position', { positionMs: 0, durationMs: t.durationMs }) },
    pause() { state.status = 'paused'; runWatchers() },
    resume() { state.status = 'playing'; runWatchers() },
    /** Advance real time by `ms`, reporting the position every second while playing. */
    async tick(ms: number) {
      if (state.status !== 'playing') return void (await vi.advanceTimersByTimeAsync(ms))
      for (let t = 0; t < ms; t += STEP) {
        await vi.advanceTimersByTimeAsync(STEP)
        state.positionMs += STEP
        emit('player:position', { positionMs: state.positionMs, durationMs: state.durationMs })
      }
    },
    seek(pos: number) { state.positionMs = pos; emit('player:position', { positionMs: pos, durationMs: state.durationMs }) },
  }
}

let sent: Sent[]
let reply: () => Promise<Response>
let online: boolean
let local: Map<string, string>

beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-04T12:00:00Z') })
  sent = []
  online = true
  appSettings.loaded = true
  local = new Map()
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => local.get(k) ?? null,
    setItem: (k: string, v: string) => void local.set(k, v),
    removeItem: (k: string) => void local.delete(k),
  })
  reply = async () => new Response('{"status":"ok"}', { status: 200 })
  vi.stubGlobal('window', new EventTarget())
  vi.stubGlobal('navigator', { get onLine() { return online } })
  vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
    if (url.endsWith('/1/validate-token')) return new Response('{"valid":true,"user_name":"fox"}', { status: 200 })
    sent.push({ url, body: JSON.parse(String(init?.body)) })
    return reply()
  }))
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

const listens = () => sent.filter((s) => s.body.listen_type !== 'playing_now')

describe('scrobble plugin', () => {
  it('submits one listen once half of a 3-minute song has played', async () => {
    const h = harness()
    h.play(track(1))
    await h.tick(89_000)
    expect(listens()).toHaveLength(0)
    await h.tick(2_000)
    expect(listens()).toHaveLength(1)
    const l = listens()[0]
    expect(l.url).toBe('https://lb.test/1/submit-listens')
    expect(l.body.listen_type).toBe('single')
    expect(l.body.payload[0].track_metadata.track_name).toBe('Song 1')
    expect(l.body.payload[0].listened_at).toBe(Date.parse('2026-12-04T12:00:00Z') / 1000)
    await h.tick(60_000)
    expect(listens()).toHaveLength(1) // only once
  })

  it('does not count a song that was skipped through with seeks', async () => {
    const h = harness()
    h.play(track(1))
    await h.tick(5_000)
    h.seek(170_000)
    await h.tick(9_000)
    expect(listens()).toHaveLength(0)
  })

  it('does not count paused time', async () => {
    const h = harness()
    h.play(track(1))
    await h.tick(30_000)
    h.pause()
    await h.tick(10 * 60_000)
    h.resume()
    await h.tick(30_000)
    expect(listens()).toHaveLength(0)
    await h.tick(31_000)
    expect(listens()).toHaveLength(1)
  })

  it('queues listens while offline and sends them as one import when back online', async () => {
    online = false
    const h = harness()
    h.play(track(1)); await h.tick(91_000)
    h.play(track(2)); await h.tick(91_000)
    expect(sent).toHaveLength(0)
    expect(h.queue()).toHaveLength(2)

    online = true
    window.dispatchEvent(new Event('online'))
    await vi.advanceTimersByTimeAsync(0)
    expect(listens()).toHaveLength(1)
    expect(listens()[0].body.listen_type).toBe('import')
    expect(listens()[0].body.payload.map((p) => p.track_metadata.track_name)).toEqual(['Song 1', 'Song 2'])
    expect(h.queue()).toEqual([])
  })

  it('drops the oldest listen and logs a warning when the queue is full', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    try {
      online = false
      const stored = Array.from({ length: MAX_QUEUE - 1 }, (_, i) => ({ listenedAt: 1_700_000_000 + i, meta: { artist: 'Old', title: `Old ${i}` } }))
      const h = harness({ stored })
      const titles = () => h.queue().map((l) => l.meta.title)

      h.play(track(1)); await h.tick(91_000) // fills the last place
      expect(titles()).toHaveLength(MAX_QUEUE)
      expect(titles()[0]).toBe('Old 0')
      expect(warn).not.toHaveBeenCalled()

      h.play(track(2)); await h.tick(91_000) // one too many
      expect(titles()).toHaveLength(MAX_QUEUE)
      expect(titles()[0]).toBe('Old 1')
      expect(titles().slice(-2)).toEqual(['Song 1', 'Song 2'])
      expect(warn).toHaveBeenCalledTimes(1)
      expect(warn.mock.calls[0][0]).toContain('queue is full')
    } finally {
      warn.mockRestore()
    }
  })

  it('retries with backoff after a network error and never loses the listen', async () => {
    let fail = true
    reply = async () => { if (fail) throw new TypeError('Failed to fetch'); return new Response('{}', { status: 200 }) }
    const h = harness()
    h.play(track(1)); await h.tick(91_000)
    expect(sent).toHaveLength(1)
    expect(h.queue()).toHaveLength(1)
    fail = false
    await h.tick(31_000) // first backoff is 30 s, checked every 30 s
    expect(sent).toHaveLength(2)
    expect(h.queue()).toEqual([])
  })

  it('sends listens left in storage by a previous session', async () => {
    const stored = [{ listenedAt: 1_700_000_000, meta: { artist: 'Old', title: 'Song' } }, 'junk']
    const h = harness({ stored })
    await h.tick(30_000)
    expect(listens()).toHaveLength(1)
    expect(listens()[0].body.payload).toHaveLength(1)
    expect(h.queue()).toEqual([])
  })

  describe('queue left in the app settings by an earlier version', () => {
    const old = (n: number) => ({ listenedAt: 1_700_000_000 + n, meta: { artist: 'Old', title: `Old ${n}` } })
    const titles = (h: ReturnType<typeof harness>) => h.queue().map((l) => l.meta.title)

    it('moves to its own key, in front of newer listens, and leaves the settings', () => {
      online = false
      const h = harness({ legacy: [old(1), 'junk', old(2)], stored: [old(2), old(3)] })
      expect(titles(h)).toEqual(['Old 1', 'Old 2', 'Old 3'])
      expect(h.store.has('queue')).toBe(false)
      expect(h.section.view.value.queued).toBe(3)
    })

    it('waits for the saved settings, which replace plugin storage when they load', () => {
      online = false
      appSettings.loaded = false
      const h = harness({ legacy: [old(1)] })
      expect(h.store.has('queue')).toBe(true)
      h.store.set('queue', [old(1), old(2)])
      appSettings.loaded = true
      h.runWatchers()
      expect(titles(h)).toEqual(['Old 1', 'Old 2'])
      expect(h.store.has('queue')).toBe(false)
    })

    it('stays in the settings when the new key cannot be written', () => {
      online = false
      const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
      try {
        localStorage.setItem = () => { throw new Error('QuotaExceededError') }
        const h = harness({ legacy: [old(1)] })
        expect(h.store.get('queue')).toEqual([old(1)])
        expect(h.section.view.value.queued).toBe(1)
      } finally {
        warn.mockRestore()
      }
    })

    it('never writes new listens to the settings', async () => {
      online = false
      const h = harness()
      h.play(track(1)); await h.tick(91_000)
      expect(h.queue()).toHaveLength(1)
      expect(h.store.size).toBe(0)
    })
  })

  it('keeps listens and tells the user when the token is refused', async () => {
    reply = async () => new Response('{"code":401}', { status: 401 })
    const h = harness()
    h.play(track(1)); await h.tick(91_000)
    h.play(track(2)); await h.tick(91_000)
    expect(listens()).toHaveLength(1) // blocked after the first refusal
    expect(h.queue()).toHaveLength(2)
    expect(h.toasts).toHaveLength(1)
  })

  it('announces playing now after a few seconds, but not for songs skipped right away', async () => {
    const h = harness({ nowPlaying: true })
    h.play(track(1)); await h.tick(1_000)
    h.play(track(2)); await h.tick(4_000)
    const np = sent.filter((s) => s.body.listen_type === 'playing_now')
    expect(np.map((s) => s.body.payload[0].track_metadata.track_name)).toEqual(['Song 2'])
    expect(np[0].body.payload[0].listened_at).toBeUndefined()
  })

  it('does nothing without a token', async () => {
    const h = harness({ token: '  ' })
    h.play(track(1)); await h.tick(91_000)
    expect(fetch).not.toHaveBeenCalled()
    expect(h.queue()).toHaveLength(1) // still counted, sent once a token is set
  })

  it('skips songs without a real artist', async () => {
    const h = harness()
    h.play(track(1, 180_000, 'Unknown Artist')); await h.tick(91_000)
    expect(listens()).toHaveLength(0)
  })

  it('checks the token on start and shows the user', async () => {
    const h = harness()
    await vi.advanceTimersByTimeAsync(2_500)
    expect(h.section.view.value.user).toBe('fox')
  })
})
