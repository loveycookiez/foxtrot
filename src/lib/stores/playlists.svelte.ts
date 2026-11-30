import { playlists as api, on, errMsg, type Playlist, type SmartRules } from '../api'
import { SvelteSet } from 'svelte/reactivity'
import { guard, toasts } from './toasts.svelte'

class PlaylistsStore {
  list = $state.raw<Playlist[]>([])
  loaded = $state(false)
  /** Bumps whenever playlists change so open playlist pages can refetch. */
  version = $state(0)

  async init() {
    await this.load()
    await on('playlists:changed', () => { void this.load() })
  }

  async load() {
    const l = await guard(api.list(), 'Playlists')
    if (l) this.list = l
    this.loaded = true
    this.version++
  }

  /** Playlist ids with an image change in flight. */
  busy = new SvelteSet<number>()

  /** Optimistic local edit of one list entry (the server state replaces it on the next load). */
  patchLocal(id: number, patch: Partial<Playlist>) {
    this.list = this.list.map((p) => (p.id === id ? { ...p, ...patch } : p))
  }

  get(id: number) { return this.list.find((p) => p.id === id) }

  async create(name: string, smartRules: SmartRules | null = null, description: string | null = null) {
    const p = await guard(api.create(name, description, smartRules))
    if (p) { await this.load(); toasts.success(`Created "${p.name}"`) }
    return p
  }

  async addTracks(id: number, trackIds: number[]) {
    try { await api.addTracks(id, trackIds) } catch (e) { toasts.error(errMsg(e)); return }
    const p = this.get(id)
    toasts.success(`Added ${trackIds.length} track${trackIds.length === 1 ? '' : 's'} to ${p?.name ?? 'playlist'}`)
    void this.load()
  }

  async reorder(ids: number[]) {
    // optimistic
    const byId = new Map(this.list.map((p) => [p.id, p]))
    this.list = ids.map((i, n) => ({ ...byId.get(i)!, position: n })).filter((p) => p.id !== undefined)
    await guard(api.reorder(ids))
  }
}
export const playlistsStore = new PlaylistsStore()
