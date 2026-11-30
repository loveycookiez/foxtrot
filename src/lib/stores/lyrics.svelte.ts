import { lyrics as api, type Lyrics, type LyricsCandidate } from '../api'
import { playerStore as p } from './player.svelte'
import { guard, toasts } from './toasts.svelte'

/** Lyrics of the current track, shared by the side panel, Now Playing and the fullscreen player. */
class LyricsStore {
  data = $state<Lyrics | null>(null)
  loading = $state(false)
  /** Track id the current `data` belongs to. */
  forId = $state<number | null>(null)

  /** Load lyrics for `id` unless they are already loaded (or loading). */
  ensure(id: number | null) {
    if (id === this.forId) return
    this.forId = id
    this.data = null
    if (id !== null) void this.load(false)
  }

  async load(force: boolean) {
    const id = this.forId
    if (id === null) return
    this.loading = true
    const r = await guard(api.get(id, force), 'Lyrics')
    if (id === this.forId) {
      this.data = r ?? null
      this.loading = false
      if (force && r) toasts.success('Lyrics refreshed')
    }
  }

  set(l: Lyrics) { if (l.trackId === this.forId) this.data = l }

  async offset(delta: number) {
    const id = this.forId
    if (!this.data || id === null) return
    const v = this.data.offsetMs + delta
    this.data = { ...this.data, offsetMs: v }
    await guard(api.setOffset(id, v))
  }

  async save(text: string) {
    const id = this.forId
    if (id === null) return false
    const r = await guard(api.save(id, text), 'Lyrics')
    if (r && id === this.forId) { this.data = r; toasts.success('Lyrics saved') }
    return !!r
  }

  async apply(c: LyricsCandidate) {
    const id = p.current?.id
    if (id === undefined) return false
    const r = await guard(api.apply(id, c), 'Lyrics')
    if (r) {
      this.forId = id
      this.data = r
      toasts.success(`Lyrics applied from ${c.source}`)
    }
    return !!r
  }
}
export const lyricsStore = new LyricsStore()
