import { Radio } from '@lucide/svelte'
import { definePlugin } from '../types'
import { updatesApi } from '../../api'
import { settings as appSettings } from '../../stores/settings.svelte'
import { rx } from './shared/rx.svelte'
import Status from './scrobble/Status.svelte'
import type { ScrobbleView } from './scrobble/view'
import { advance, isReplay, resync, shouldCount, startSession, trackMeta, type PlaySession } from './scrobble/rules'
import { classify, emptyRetry, enqueue, MAX_QUEUE, nextBatch, prepend, settle, wake, type QueuedListen, type RetryState } from './scrobble/queue'
import { loadQueue, readListens, saveQueue } from './scrobble/store'
import * as lb from './scrobble/listenbrainz'

/** Plugin storage (app settings) key that held the queue before it moved to scrobble/store.ts. */
const LEGACY_QUEUE_KEY = 'queue'
const NOW_PLAYING_DELAY_MS = 3000

/**
 * Scrobbling to ListenBrainz. A song counts once it has really been played for half its length
 * or 4 minutes (scrobble/rules.ts). Listens go through a persisted queue (scrobble/queue.ts), so
 * listens made offline are sent later. Nothing here ever waits on the network in the player's way.
 */
export default definePlugin({
  id: 'scrobble',
  name: 'Scrobbling',
  description: 'Sends what you listen to to ListenBrainz, including songs played while offline.',
  category: 'integration',
  icon: Radio,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'service', label: 'Service', type: 'select', default: 'listenbrainz', options: [{ value: 'listenbrainz', label: 'ListenBrainz' }] },
    { key: 'token', label: 'User token', description: 'From listenbrainz.org → Settings → User token.', type: 'string', secret: true, default: '', placeholder: 'xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx' },
    { key: 'nowPlaying', label: 'Show what is playing now', description: 'Also sends the current song as "playing now" on your profile.', type: 'boolean', default: true },
    { key: 'server', label: 'Server', description: 'Only change this for a self-hosted, ListenBrainz-compatible server (https).', type: 'string', default: lb.DEFAULT_SERVER, placeholder: lb.DEFAULT_SERVER },
  ],
  setup(api, settings) {
    const token = settings.token.trim()
    const server = lb.normalizeServer(settings.server)
    const client: lb.Client = { name: 'Foxtrot' }
    void updatesApi.versionInfo().then((v) => { client.version = v.current }).catch(() => {})

    let retry: RetryState = emptyRetry(loadQueue())
    let sent = 0
    const view = rx<ScrobbleView>({ configured: false, user: null, error: null, queued: 0, retryAt: null, sent: 0 })
    const show = (patch: Partial<ScrobbleView> = {}) => {
      view.value = {
        ...view.value,
        configured: !!token,
        queued: retry.pending.length,
        retryAt: retry.attempts > 0 && retry.nextAttemptAt > Date.now() ? retry.nextAttemptAt : null,
        sent,
        ...patch,
      }
    }
    if (token && !server) show({ error: 'The server address must start with https://' })
    else show()

    const save = () => saveQueue(retry.pending)
    /** Replace the queue after adding to it, and log listens that no longer fit. */
    const grow = (next: RetryState) => {
      const lost = next.dropped - retry.dropped
      retry = next
      if (lost > 0) console.warn(`[plugin scrobble] queue is full (${MAX_QUEUE} listens): dropped the oldest ${lost}`)
    }
    const ready = () => !!token && !!server

    // ------------------------------------------------------------ sending
    let flushing = false
    const flush = async (): Promise<void> => {
      if (flushing || !ready() || navigator.onLine === false) return
      const batch = nextBatch(retry, Date.now())
      if (!batch.length) return
      flushing = true
      try {
        const status = await lb.submit(server!, token, lb.submitBody(batch, client), api.signal)
        if (api.signal.aborted) return
        const outcome = classify(status)
        retry = settle(retry, batch, outcome, Date.now())
        save()
        if (outcome === 'ok') { sent += batch.length; show({ error: null }) }
        else if (outcome === 'auth') {
          show({ user: null, error: 'ListenBrainz refused the token. Check it in the settings above.' })
          api.toast.error('Scrobbling: ListenBrainz refused your token. Listens are kept until you fix it.')
        } else if (outcome === 'retry') show({ error: status === null ? 'Offline or no answer. Listens will be sent later.' : `Server error (${status}). Listens will be sent later.` })
        else show({ error: `ListenBrainz rejected a listen (${status}).` })
      } finally {
        flushing = false
      }
      // keep draining a backlog, one batch at a time
      if (!api.signal.aborted && nextBatch(retry, Date.now()).length) await flush()
    }

    const add = (l: QueuedListen) => {
      grow(enqueue(retry, [l]))
      save()
      show()
      void flush()
    }

    // Move a queue left in the app settings by an earlier version. Plugins start before the saved
    // settings arrive, and those replace plugin storage, so moving it any sooner would bring it back.
    api.watch(() => appSettings.loaded, (loaded) => {
      if (!loaded) return
      const old = api.storage.get<unknown>(LEGACY_QUEUE_KEY, undefined)
      if (old === undefined) return
      grow(prepend(retry, readListens(old)))
      if (save()) api.storage.delete(LEGACY_QUEUE_KEY) // keep the old copy until the new one is saved
      show()
      void flush()
    })

    // ------------------------------------------------------------ counting listens
    let session: PlaySession | null = null
    api.on('player:position', ({ positionMs, durationMs }) => {
      const t = api.player.current
      if (!t) return
      const now = Date.now()
      if (!session || session.trackId !== t.id || isReplay(session, positionMs)) {
        session = startSession(t.id, durationMs || t.durationMs, positionMs, now)
        return
      }
      session = advance(session, positionMs, durationMs, now, api.player.state.status === 'playing')
      if (shouldCount(session)) {
        session = { ...session, counted: true }
        const meta = trackMeta(t)
        if (meta) add({ listenedAt: Math.floor(session.startedAt / 1000), meta })
      }
    })
    // Pausing, resuming and buffering only move the reference point; they never count as played.
    api.watch(() => api.player.state.status, () => {
      // Reset the clock only: the first report after a resume then credits nothing for the pause,
      // and a seek made while paused shows up as a jump, which earns nothing either.
      if (session) session = resync(session, session.lastPosMs, Date.now())
    })

    // ------------------------------------------------------------ playing now
    let announced: number | null = null
    let pendingAnnounce: (() => void) | null = null
    api.watch(
      () => ({ id: api.player.current?.id ?? null, playing: api.player.state.status === 'playing' }),
      ({ id, playing }) => {
        if (!settings.nowPlaying || !ready() || id === null || !playing || id === announced) return
        pendingAnnounce?.()
        pendingAnnounce = api.after(NOW_PLAYING_DELAY_MS, () => {
          const t = api.player.current
          if (!t || t.id !== id || api.player.state.status !== 'playing') return
          const meta = trackMeta(t)
          if (!meta) return
          announced = id
          void lb.submit(server!, token, lb.submitBody([], client, meta), api.signal) // best effort, never queued
        })
      },
    )

    // ------------------------------------------------------------ retries
    api.every(30_000, () => { show(); void flush() })
    const online = () => { retry = wake(retry); void flush() }
    window.addEventListener('online', online)

    const check = async () => {
      if (!ready()) return
      const r = await lb.validateToken(server!, token, api.signal)
      if (api.signal.aborted) return
      if (r.ok) {
        if (retry.blocked) retry = { ...retry, blocked: false }
        show({ user: r.user, error: null })
        void flush()
      } else show({ user: null, error: r.reason === 'invalid' ? 'This token is not valid.' : 'Could not reach the server.' })
    }
    const sendNow = async () => { retry = wake(retry); await flush(); show() }

    api.registerSettingsSection(Status, { view, check, sendNow })
    api.registerCommand({ id: 'send', label: 'Scrobbling: send waiting listens now', icon: Radio, keywords: 'listenbrainz scrobble retry', run: sendNow })
    if (ready()) api.after(2000, () => void check())

    return () => window.removeEventListener('online', online)
  },
})
