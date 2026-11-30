import { player, on, type PlayerState, type RepeatMode, type Track } from '../api'
import { guard, toasts } from './toasts.svelte'
import { appVisibility } from './appVisibility.svelte'

const empty: PlayerState = {
  status: 'stopped', current: null, queueIndex: null, queue: [], positionMs: 0, durationMs: 0, volume: 0.8, muted: false,
  shuffle: false, repeat: 'off', sleepTimerMs: null, sleepAtEndOfTrack: false, context: null, outputDevice: null,
}

class PlayerStore {
  s = $state.raw<PlayerState>(empty)
  /** Locally interpolated position (ms). */
  pos = $state(0)
  private baseMs = 0
  private baseAt = 0
  private timer: ReturnType<typeof setInterval> | null = null
  private ready = false

  get playing() { return this.s.status === 'playing' }
  get current() { return this.s.current }
  get duration() { return this.s.durationMs || this.s.current?.durationMs || 0 }

  async init() {
    if (this.ready) return
    this.ready = true
    await on('player:state', (st) => this.apply(st))
    await on('player:position', (p) => {
      this.setBase(p.positionMs)
      if (p.durationMs && p.durationMs !== this.s.durationMs) this.s = { ...this.s, durationMs: p.durationMs }
    })
    await on('player:error', (m) => toasts.error('Playback error: ' + m))
    const st = await guard(player.getState())
    if (st) this.apply(st)
    this.timer = setInterval(() => {
      if (this.s.status === 'playing' && appVisibility.visible) {
        this.pos = Math.min(this.duration || Infinity, this.baseMs + (performance.now() - this.baseAt))
      }
    }, 100)
    // recompute at once when the window comes back
    appVisibility.subscribe((v) => { if (v) this.tick() })
  }

  private tick() {
    if (this.s.status === 'playing') this.pos = Math.min(this.duration || Infinity, this.baseMs + (performance.now() - this.baseAt))
  }

  private setBase(ms: number) {
    this.baseMs = ms
    this.baseAt = performance.now()
    this.pos = ms
  }

  private apply(st: PlayerState) {
    this.s = st
    this.setBase(st.positionMs)
  }

  private patch(p: Partial<PlayerState>) { this.s = { ...this.s, ...p } }

  // --- commands
  toggle() { return guard(player.toggle()) }
  play() { return guard(player.play()) }
  pause() { return guard(player.pause()) }
  next() { return guard(player.next()) }
  prev() { return guard(player.prev()) }
  seek(ms: number) {
    this.setBase(ms)
    return guard(player.seek(ms))
  }
  seekBy(deltaMs: number) { return this.seek(Math.max(0, Math.min(this.duration, this.pos + deltaMs))) }
  setVolume(v: number) {
    const volume = Math.max(0, Math.min(1, v))
    this.patch({ volume, muted: false })
    return guard(player.setVolume(volume))
  }
  setMuted(m: boolean) { this.patch({ muted: m }); return guard(player.setMuted(m)) }
  toggleMute() { return this.setMuted(!this.s.muted) }
  setShuffle(v: boolean) { this.patch({ shuffle: v }); return guard(player.setShuffle(v)) }
  toggleShuffle() { return this.setShuffle(!this.s.shuffle) }
  setRepeat(m: RepeatMode) { this.patch({ repeat: m }); return guard(player.setRepeat(m)) }
  cycleRepeat() { return this.setRepeat(this.s.repeat === 'off' ? 'all' : this.s.repeat === 'all' ? 'one' : 'off') }
  playTracks(tracks: Track[], startIndex = 0, context: string | null = null) {
    if (!tracks.length) return
    return guard(player.playTracks(tracks.map((t) => t.id), startIndex, context))
  }
  queueAdd(tracks: Track[], playNext = false) {
    if (!tracks.length) return
    toasts.success(playNext ? `Playing next: ${label(tracks)}` : `Added to queue: ${label(tracks)}`)
    return guard(player.queueAdd(tracks.map((t) => t.id), playNext))
  }
  setSleep(minutes: number | null, endOfTrack = false) { return guard(player.setSleepTimer(minutes, endOfTrack)) }

  /** Reflect a favorite change immediately on current/queue entries. */
  markFavorite(id: number, favorite: boolean) {
    const upd = (t: Track) => (t.id === id ? { ...t, favorite } : t)
    this.s = { ...this.s, current: this.s.current ? upd(this.s.current) : null, queue: this.s.queue.map(upd) }
  }
}

function label(t: Track[]) { return t.length === 1 ? t[0].title : `${t.length} tracks` }

export const playerStore = new PlayerStore()
