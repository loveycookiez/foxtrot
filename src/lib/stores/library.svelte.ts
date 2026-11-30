import { library, on, type AlbumSummary, type ArtistSummary, type Track } from '../api'
import { guard, toasts } from './toasts.svelte'
import { ui } from './ui.svelte'
import { debounce } from '../util/format'
import { playerStore } from './player.svelte'

class LibraryStore {
  tracks = $state.raw<Track[]>([])
  artists = $state.raw<ArtistSummary[]>([])
  albums = $state.raw<AlbumSummary[]>([])
  loaded = $state(false)
  loading = $state(false)
  failed = $state(false)
  /** Bumps on every reload so views can refetch derived data. */
  version = $state(0)
  private byId = new Map<number, Track>()

  get(id: number) { return this.byId.get(id) }

  async init() {
    await this.load()
    await on('library:changed', () => this.reloadSoon())
    await on('library:removed-missing', (e) => {
      const shown = e.titles.join(', ')
      const more = e.count > e.titles.length ? ` and ${e.count - e.titles.length} more` : ''
      toasts.info(`Removed ${e.count} song${e.count === 1 ? '' : 's'} whose files were deleted: ${shown}${more}`)
    })
    await on('library:missing', (e) => void this.askRemoveMissing(e.count, e.reason))
  }

  /** The backend held back a removal (folder disconnected or mass delete): let the user decide. */
  async askRemoveMissing(count: number, reason: string) {
    const why = reason === 'music-dir-unavailable' ? 'The music folder is not accessible.' : 'Many songs are missing at once.'
    const r = await ui.confirm({
      title: 'Songs are missing',
      message: `${count} song${count === 1 ? "'s" : "s'"} files are missing. ${why} The music folder may be disconnected. Remove them from the library?`,
      confirmLabel: 'Remove from library',
      danger: true,
    })
    if (!r.ok) return
    const ids = await guard(library.findMissing(), 'Library')
    if (ids?.length) await guard(library.deleteTracks(ids, false), 'Library')
  }

  async load() {
    this.loading = true
    const [t, ar, al] = await Promise.all([
      guard(library.listTracks({ sort: 'addedDesc' }), 'Library'),
      library.listArtists().catch(() => undefined),
      library.listAlbums().catch(() => undefined),
    ])
    if (t) {
      this.tracks = t
      this.byId = new Map(t.map((x) => [x.id, x]))
      this.failed = false
    } else this.failed = true
    if (ar) this.artists = ar
    if (al) this.albums = al
    this.loaded = true
    this.loading = false
    this.version++
  }

  reloadSoon = debounce(() => { void this.load() }, 300)

  async setFavorite(t: Track, favorite: boolean) {
    const ok = await guard(library.setFavorite(t.id, favorite).then(() => true))
    if (!ok) { playerStore.markFavorite(t.id, t.favorite); return }
    // optimistic local patch
    this.tracks = this.tracks.map((x) => (x.id === t.id ? { ...x, favorite } : x))
    this.byId.set(t.id, { ...t, favorite })
    this.version++
  }
}
export const lib = new LibraryStore()
