import { SvelteMap } from 'svelte/reactivity'
import { playlists as api, type Playlist, type Track } from '../api'
import { lib } from './library.svelte'

interface Entry { sig: string; paths: string[] }

/** Distinct album covers per manual playlist, fetched lazily (max 2 at a time) and recomputed only when the playlist changes. */
class PlaylistArtStore {
  private map = new SvelteMap<number, Entry>()
  private pending = new Set<number>()
  private queue: Playlist[] = []
  private running = 0

  private sig(p: Playlist) { return `${p.trackCount}:${p.updatedAt}:${lib.version}` }

  covers(id: number): string[] { return this.map.get(id)?.paths ?? [] }

  /** Call from an effect; schedules a fetch when the cached list is stale. */
  ensure(p: Playlist) {
    if (p.smartRules || p.coverPath || p.trackCount === 0) return
    if (this.map.get(p.id)?.sig === this.sig(p) || this.pending.has(p.id)) return
    this.pending.add(p.id)
    this.queue.push(p)
    this.pump()
  }

  /** The playlist page already loaded the tracks: reuse them. */
  seed(p: Playlist, tracks: Track[]) {
    this.map.set(p.id, { sig: this.sig(p), paths: distinct(tracks) })
  }

  private pump() {
    while (this.running < 2 && this.queue.length) {
      const p = this.queue.shift()!
      const sig = this.sig(p)
      this.running++
      api.get(p.id)
        .then((d) => this.map.set(p.id, { sig, paths: distinct(d.tracks) }))
        .catch(() => this.map.set(p.id, { sig, paths: [] }))
        .finally(() => { this.running--; this.pending.delete(p.id); this.pump() })
    }
  }
}

function distinct(tracks: Track[]): string[] {
  const out: string[] = []
  for (const t of tracks) {
    if (t.coverPath && !out.includes(t.coverPath)) out.push(t.coverPath)
    if (out.length >= 4) break
  }
  return out
}

export const playlistArt = new PlaylistArtStore()
