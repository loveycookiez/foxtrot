import { youtube, downloads, settingsApi, on, errMsg, type YtAccountStatus, type YtFeed, type YtChannel, type YtVideo } from '../api'
import { dl } from './downloads.svelte'
import { toasts, guard } from './toasts.svelte'
import { ui } from './ui.svelte'
import { settings } from './settings.svelte'
import type { Settings } from '../api'
import { videoRequest } from '../util/youtube'
import type { GetState } from './discover.svelte'

const DISMISS_KEY = 'foxtrot.youtubeCardDismissed'

/** Account status and feed of the connected YouTube account (read-only), loaded lazily. */
class YoutubeStore {
  status = $state.raw<YtAccountStatus | null>(null)
  feed = $state.raw<YtFeed | null>(null)
  loading = $state(false)
  error = $state<string | null>(null)
  channels = $state.raw<YtChannel[] | null>(null)
  channelsLoading = $state(false)
  /** Set when loading failed; the list is then only retried on request. */
  channelsError = $state<string | null>(null)
  /** Items of the playlist that is open on Discover. */
  openPlaylistId = $state<string | null>(null)
  playlistItems = $state.raw<YtVideo[] | null>(null)
  playlistLoading = $state(false)
  playlistError = $state<string | null>(null)
  /** video id -> download job id ('pending' until the enqueue call returns). */
  gotJobs = $state<Record<string, string>>({})
  cardDismissed = $state(readDismissed())

  private listening = false
  private statusLoading = false

  get signedIn() { return !!this.status?.signedIn }
  get signingIn() { return !!this.status?.signingIn }

  private listen() {
    if (this.listening) return
    this.listening = true
    void on('youtube:updated', (f) => { this.feed = f; this.error = null })
    void on('youtube:status', (s) => { this.applyStatus(s) })
  }

  private applyStatus(s: YtAccountStatus) {
    const was = this.status?.signedIn
    this.status = s
    if (was && !s.signedIn) this.reset()
  }

  private reset() {
    this.feed = null
    this.channels = null
    this.channelsError = null
    this.error = null
    this.openPlaylistId = null
    this.playlistItems = null
  }

  /** Load the status once; later calls are no-ops. */
  async ensureStatus() {
    this.listen()
    if (this.status || this.statusLoading) return
    this.statusLoading = true
    try { this.status = await youtube.status() } catch (e) { this.error = errMsg(e) } finally { this.statusLoading = false }
  }

  /** Save the user's own Google client now, then re-read the status so sign-in unlocks at once. */
  async saveClient(patch: Pick<Partial<Settings>, 'youtubeClientId' | 'youtubeClientSecret'>) {
    settings.update(patch)
    const ok = await guard(settingsApi.update($state.snapshot(settings.value) as Settings).then(() => true))
    if (!ok) return
    const s = await guard(youtube.status())
    if (s) this.applyStatus(s)
  }

  /** Status, then the feed when signed in. */
  async ensure() {
    await this.ensureStatus()
    if (this.status?.signedIn && !this.feed && !this.loading) await this.load(false)
  }

  async load(refresh: boolean) {
    if (this.loading) return
    this.loading = true
    this.error = null
    try { this.feed = await youtube.feed(refresh) } catch (e) { this.error = errMsg(e) } finally { this.loading = false }
  }
  refresh() { return this.load(true) }

  async signIn() {
    if (this.signingIn) return
    this.status = { ...(this.status ?? { signedIn: false, channelTitle: null, channelThumb: null, hasClient: true, usingOwnClient: false }), signingIn: true }
    try {
      const s = await youtube.signIn()
      this.status = s
      toasts.success(s.channelTitle ? `Signed in as ${s.channelTitle}` : 'Signed in to YouTube')
      void this.load(false)
    } catch (e) {
      toasts.error('YouTube sign-in: ' + errMsg(e))
      try { this.status = await youtube.status() } catch { if (this.status) this.status = { ...this.status, signingIn: false } }
    }
  }

  async cancelSignIn() {
    await guard(youtube.cancelSignIn())
  }

  async signOut() {
    const r = await ui.confirm({ title: 'Sign out of YouTube?', message: 'Foxtrot will stop showing your YouTube feed. Your downloaded songs stay in the library.', confirmLabel: 'Sign out' })
    if (!r) return
    const ok = await guard(youtube.signOut().then(() => true))
    if (!ok) return
    this.reset()
    try { this.status = await youtube.status() } catch { if (this.status) this.status = { ...this.status, signedIn: false, channelTitle: null, channelThumb: null } }
  }

  // ---- channels
  async loadChannels() {
    if (this.channelsLoading) return
    this.channelsLoading = true
    this.channelsError = null
    try { this.channels = await youtube.channels() } catch (e) { this.channelsError = errMsg(e) } finally { this.channelsLoading = false }
  }

  async setIncluded(id: string, included: boolean) {
    const prev = this.channels
    if (!prev) return
    this.channels = prev.map((c) => (c.id === id ? { ...c, included } : c))
    const ok = await guard(youtube.setChannelIncluded(id, included).then(() => true))
    if (!ok) { this.channels = prev; return }
    // the feed changes with the channel list
    this.feed = null
    void this.load(false)
  }

  // ---- playlists
  async openPlaylist(id: string) {
    this.openPlaylistId = id
    this.playlistItems = null
    this.playlistError = null
    this.playlistLoading = true
    try {
      const items = await youtube.playlistItems(id)
      if (this.openPlaylistId === id) this.playlistItems = items
    } catch (e) {
      if (this.openPlaylistId === id) this.playlistError = errMsg(e)
    } finally {
      if (this.openPlaylistId === id) this.playlistLoading = false
    }
  }
  closePlaylist() { this.openPlaylistId = null; this.playlistItems = null; this.playlistError = null }

  // ---- getting a video
  stateOf(v: YtVideo): GetState {
    const jobId = this.gotJobs[v.id]
    if (!jobId) return { kind: 'idle' }
    if (jobId === 'pending') return { kind: 'pending' }
    const job = dl.jobs.find((j) => j.id === jobId)
    if (!job) return { kind: 'pending' }
    switch (job.status) {
      case 'done': case 'skipped': return { kind: 'library', trackId: job.trackId }
      case 'queued': return { kind: 'queued', job }
      case 'matching': return { kind: 'matching', job }
      case 'downloading': case 'processing': return { kind: 'progress', job, pct: Math.round(job.progress * 100) }
      case 'needsReview': return { kind: 'review', job }
      default: return { kind: 'failed', job }
    }
  }

  async get(v: YtVideo) {
    if (this.gotJobs[v.id]) return
    this.gotJobs = { ...this.gotJobs, [v.id]: 'pending' }
    const ids = await guard(downloads.enqueue([videoRequest(v)]), 'Download')
    if (!ids?.length) {
      const { [v.id]: _d, ...rest } = this.gotJobs
      this.gotJobs = rest
      return
    }
    this.gotJobs = { ...this.gotJobs, [v.id]: ids[0] }
  }

  /** Click on the state pill: review or retry. */
  async act(v: YtVideo) {
    const st = this.stateOf(v)
    if (st.kind === 'review') ui.reviewJobId = st.job.id
    else if (st.kind === 'failed') {
      const { [v.id]: _d, ...rest } = this.gotJobs
      this.gotJobs = rest
      await this.get(v)
    }
  }

  dismissCard() {
    this.cardDismissed = true
    try { localStorage.setItem(DISMISS_KEY, '1') } catch { /* ignore */ }
  }
}

function readDismissed(): boolean {
  try { return localStorage.getItem(DISMISS_KEY) === '1' } catch { return false }
}

export const yt = new YoutubeStore()
