import { recommend, downloads, library, on, errMsg, type Recommendation, type RecommendationFeed, type RecSection, type DownloadJob } from '../api'
import { dl } from './downloads.svelte'
import { playerStore as p } from './player.svelte'
import { toasts, guard } from './toasts.svelte'
import { ui } from './ui.svelte'

export type GetState =
  | { kind: 'idle' }
  | { kind: 'library'; trackId: number | null }
  | { kind: 'pending' }
  | { kind: 'queued' | 'matching' | 'review' | 'failed'; job: DownloadJob }
  | { kind: 'progress'; job: DownloadJob; pct: number }

/** Preview loudness matching the Rust engine's perceptual volume curve (dsp::volume_to_gain = v³). */
export function previewGain(volume: number, muted: boolean): number {
  if (muted || !Number.isFinite(volume)) return 0
  const v = Math.max(0, Math.min(1, volume))
  return v * v * v
}

/** Shared state of the Discover feed: loading, dismissals, "Get" tracking and the 30 s preview player. */
class DiscoverStore {
  feed = $state.raw<RecommendationFeed | null>(null)
  loading = $state(false)
  error = $state<string | null>(null)
  /** Ids hidden by the user (not interested / artist disliked). */
  hidden = $state<Set<string>>(new Set())
  /** Ids currently animating out. */
  leaving = $state<Set<string>>(new Set())
  /** rec id -> download job id ('pending' until the enqueue call returns). */
  gotJobs = $state<Record<string, string>>({})

  previewId = $state<string | null>(null)
  previewProgress = $state(0)

  private listening = false
  private audio: HTMLAudioElement | null = null
  private resumeMain = false

  constructor() {
    // Follow the volume slider / mute live while a preview plays (the preview is an HTML5
    // <audio>, not the Rust engine, so it has to mirror the engine's volume itself).
    $effect.root(() => {
      $effect(() => {
        const g = previewGain(p.s.volume, p.s.muted)
        if (this.previewId && this.audio) this.audio.volume = g
      })
    })
  }

  // ---- feed
  private listen() {
    if (this.listening) return
    this.listening = true
    void on('recommend:updated', (f) => { this.feed = f; this.error = null })
  }

  /** Load once (lazy); later calls are no-ops unless the last load failed. */
  async ensure() {
    this.listen()
    if (this.feed || this.loading) return
    await this.load(false)
  }

  async load(refresh: boolean) {
    this.listen()
    if (this.loading) return
    this.loading = true
    this.error = null
    try {
      this.feed = await recommend.feed(refresh)
      if (refresh) this.hidden = new Set()
    } catch (e) {
      this.error = errMsg(e)
    } finally {
      this.loading = false
    }
  }
  refresh() { return this.load(true) }

  /** Sections with dismissed items removed and empty sections dropped. */
  get sections(): RecSection[] {
    const f = this.feed
    if (!f) return []
    return f.sections.map((s) => ({ ...s, items: s.items.filter((r) => !this.hidden.has(r.id)) })).filter((s) => s.items.length > 0)
  }

  // ---- dismissing
  private hide(ids: string[]) {
    this.leaving = new Set([...this.leaving, ...ids])
    setTimeout(() => {
      this.hidden = new Set([...this.hidden, ...ids])
      this.leaving = new Set([...this.leaving].filter((x) => !ids.includes(x)))
    }, 240)
  }
  private restore(ids: string[]) {
    this.hidden = new Set([...this.hidden].filter((x) => !ids.includes(x)))
    this.leaving = new Set([...this.leaving].filter((x) => !ids.includes(x)))
  }

  notInterested(r: Recommendation) {
    if (this.previewId === r.id) this.stopPreview()
    this.hide([r.id])
    void guard(recommend.feedback(r.id, r.artist, 'notInterested'))
    toasts.push('info', `Hidden: ${r.title}`, 7000, { label: 'Undo', run: () => { this.restore([r.id]); void guard(recommend.feedback(r.id, r.artist, 'undo')) } })
  }

  dislikeArtist(r: Recommendation) {
    const ids = (this.feed?.sections ?? []).flatMap((s) => s.items).filter((x) => x.artist === r.artist).map((x) => x.id)
    if (this.previewId && ids.includes(this.previewId)) this.stopPreview()
    this.hide(ids)
    void guard(recommend.feedback(r.id, r.artist, 'dislikeArtist'))
    toasts.push('info', `You will not see ${r.artist} again`, 7000, { label: 'Undo', run: () => { this.restore(ids); void guard(recommend.feedback(r.id, r.artist, 'undo')) } })
  }

  // ---- getting a song
  stateOf(r: Recommendation): GetState {
    const jobId = this.gotJobs[r.id]
    if (jobId === 'pending') return { kind: 'pending' }
    const job = jobId ? dl.jobs.find((j) => j.id === jobId) : undefined
    if (job) {
      switch (job.status) {
        case 'done': case 'skipped': return { kind: 'library', trackId: job.trackId ?? r.libraryTrackId }
        case 'queued': return { kind: 'queued', job }
        case 'matching': return { kind: 'matching', job }
        case 'downloading': case 'processing': return { kind: 'progress', job, pct: Math.round(job.progress * 100) }
        case 'needsReview': return { kind: 'review', job }
        case 'failed': case 'cancelled': return { kind: 'failed', job }
      }
    }
    if (r.libraryTrackId != null) return { kind: 'library', trackId: r.libraryTrackId }
    // enqueued, but the first job event has not arrived yet
    if (jobId) return { kind: 'pending' }
    return { kind: 'idle' }
  }

  async get(r: Recommendation) {
    if (this.gotJobs[r.id]) return // already pending or enqueued: ignore double clicks
    this.gotJobs = { ...this.gotJobs, [r.id]: 'pending' }
    const ids = await guard(downloads.enqueue([{ track: {
      title: r.title, artist: r.artist, album: r.album, albumArtist: null, year: null, trackNo: null, genre: null, durationMs: r.durationMs,
      isrc: r.isrc, coverUrl: r.coverUrl, origin: 'deezer', audioUrl: null, existingTrackId: r.libraryTrackId,
    }, addToPlaylist: null, forceUrl: null }]), 'Download')
    if (!ids?.length) {
      const { [r.id]: _drop, ...rest } = this.gotJobs
      this.gotJobs = rest
      return
    }
    this.gotJobs = { ...this.gotJobs, [r.id]: ids[0] }
    // if the job never shows up (e.g. finished jobs were cleared), fall back to the idle state instead of spinning forever
    setTimeout(() => {
      if (this.gotJobs[r.id] === ids[0] && !dl.jobs.some((j) => j.id === ids[0])) { const { [r.id]: _x, ...rest } = this.gotJobs; this.gotJobs = rest }
    }, 10000)
    void guard(recommend.feedback(r.id, r.artist, 'got'))
  }

  /** Click on the state pill: play when in library, review or retry otherwise. */
  async act(r: Recommendation) {
    const st = this.stateOf(r)
    if (st.kind === 'library' && st.trackId != null) {
      this.resumeMain = false
      this.stopPreview()
      const t = await guard(library.getTrack(st.trackId))
      if (t) void p.playTracks([t], 0, 'discover')
    } else if (st.kind === 'review') ui.reviewJobId = st.job.id
    else if (st.kind === 'failed') await guard(downloads.retry(st.job.id))
    else if (st.kind === 'idle') await this.get(r)
  }

  // ---- preview (HTML5 audio; the main player is paused meanwhile)
  /** Incremented on every start/stop so a slow fresh-URL lookup can tell it was superseded. */
  private previewSeq = 0

  async togglePreview(r: Recommendation) {
    if (this.previewId === r.id) { this.stopPreview(); return }
    if (!r.previewUrl && !r.id.startsWith('deezer:')) return
    this.stopPreview()
    const seq = ++this.previewSeq
    // Show the preview as active (loading) right away while a fresh link is fetched.
    this.previewId = r.id
    this.previewProgress = 0
    // Deezer preview links expire ~15 min after they are issued, and the feed is cached for
    // hours, so always ask for a freshly signed link; fall back to the cached one if that fails.
    let url: string | null = null
    try { url = await recommend.previewUrl(r.id) } catch { url = null }
    if (seq !== this.previewSeq) return // stopped or another preview started meanwhile
    url = url || r.previewUrl || null
    if (!url) { this.previewId = null; toasts.error('No preview available for ' + r.title); return }
    const a = new Audio()
    a.preload = 'auto'
    a.volume = previewGain(p.s.volume, p.s.muted)
    a.src = url
    a.ontimeupdate = () => {
      if (this.audio !== a) return
      if (a.duration) this.previewProgress = a.currentTime / a.duration
      // the user started the main player meanwhile: do not play over it, and do not resume it afterwards
      if (a.currentTime > 1 && p.playing) { this.resumeMain = false; this.stopPreview() }
    }
    a.onended = () => { if (this.audio === a) this.stopPreview() }
    a.onerror = () => { if (this.audio === a) { this.stopPreview(); toasts.error('Preview unavailable for ' + r.title) } }
    this.audio = a
    this.previewId = r.id
    this.previewProgress = 0
    if (p.playing) { this.resumeMain = true; void p.pause() }
    a.play().catch(() => { if (this.audio === a) { this.stopPreview(); toasts.error('Preview could not start') } })
  }

  stopPreview() {
    this.previewSeq++
    const a = this.audio
    if (a) { a.ontimeupdate = a.onended = a.onerror = null; a.pause(); a.removeAttribute('src'); a.load() }
    this.audio = null
    if (this.previewId !== null) { this.previewId = null; this.previewProgress = 0 }
    if (this.resumeMain) { this.resumeMain = false; if (!p.playing) void p.play() }
  }
}
export const discover = new DiscoverStore()
