import { Play, Merge, Globe, Search, ListPlus, ListStart, ListMusic, Radio, Heart, Pencil, FolderOpen, Trash2, Plus, Minus } from '@lucide/svelte'
import { library, radio, playlists as plApi, isTauri } from './api'
import type { Track } from './api'
import { playerStore } from './stores/player.svelte'
import { lib } from './stores/library.svelte'
import { playlistsStore } from './stores/playlists.svelte'
import { ui, type MenuItem } from './stores/ui.svelte'
import { guard, toasts } from './stores/toasts.svelte'
import { slots } from './plugins/slots.svelte'

export async function startRadio(t: Track) {
  const list = await guard(radio.fromTrack(t.id, 60), 'Radio')
  if (!list || !list.length) { if (list) toasts.info('No similar tracks found yet'); return }
  await playerStore.playTracks(list, 0, `radio:${t.id}`)
  toasts.success(`Radio started from "${t.title}"`)
}

export async function toggleFavorite(t: Track) {
  const v = !t.favorite
  playerStore.markFavorite(t.id, v)
  await lib.setFavorite(t, v)
}

export async function showPathInExplorer(path: string) {
  if (!isTauri) { toasts.info('Available in the desktop app: ' + path); return }
  try {
    const { revealItemInDir } = await import('@tauri-apps/plugin-opener')
    await revealItemInDir(path)
  } catch (e) { toasts.error('Could not open Explorer: ' + String(e)) }
}

export const showInExplorer = (t: Track) => showPathInExplorer(t.path)

/** Merge several tracks into one song with several files (the first one is kept). */
export async function mergeTracks(tracks: Track[]) {
  if (tracks.length < 2) return
  const r = await ui.confirm({
    title: 'Merge into one song?',
    message: `${tracks.length} songs will become one song with several files. "${tracks[0].title}" keeps its info. No file is changed.`,
    confirmLabel: 'Merge',
  })
  if (!r.ok) return
  const t = await guard(library.mergeTracks(tracks[0].id, tracks.slice(1).map((x) => x.id)), 'Merge')
  if (t) { toasts.success('Merged into one song'); void lib.load(); void playlistsStore.load() }
}

export async function rematchTracks(tracks: Track[]) {
  const ok = await guard(library.rematch(tracks.map((t) => t.id)).then(() => true), 'Match')
  if (ok) { toasts.info('Matching again in the background'); void lib.load() }
}

export async function deleteTracks(tracks: Track[]) {
  const r = await ui.confirm({
    title: tracks.length === 1 ? 'Delete track?' : `Delete ${tracks.length} tracks?`,
    message: tracks.length === 1 ? `"${tracks[0].title}" will be removed from your library.` : 'These tracks will be removed from your library.',
    confirmLabel: 'Delete', danger: true, checkbox: 'Also delete the file(s) from disk', checkboxDefault: true,
  })
  if (!r.ok) return
  await guard(library.deleteTracks(tracks.map((t) => t.id), r.checked), 'Delete')
  void lib.load()
  void playlistsStore.load()
}

export async function newPlaylistWith(tracks: Track[]) {
  const name = await ui.prompt({ title: 'New playlist', label: 'Name', value: '', confirmLabel: 'Create' })
  if (!name?.trim()) return
  const p = await playlistsStore.create(name.trim())
  if (p && tracks.length) await playlistsStore.addTracks(p.id, tracks.map((t) => t.id))
}

export function playlistSubmenu(tracks: Track[]): MenuItem[] {
  const manual = playlistsStore.list.filter((p) => !p.smartRules)
  return [
    { label: 'New playlist…', icon: Plus, action: () => void newPlaylistWith(tracks) },
    ...(manual.length ? [{ sep: true } as MenuItem] : []),
    ...manual.map((p) => ({ label: p.name, icon: ListMusic, action: () => void playlistsStore.addTracks(p.id, tracks.map((t) => t.id)) })),
  ]
}

export function trackMenu(
  tracks: Track[],
  o: { context?: string | null; all?: Track[]; index?: number; removeFromPlaylist?: () => void } = {},
): MenuItem[] {
  const one = tracks.length === 1 ? tracks[0] : null
  const items: MenuItem[] = [
    {
      label: one ? 'Play' : `Play ${tracks.length} tracks`, icon: Play, hint: 'Enter',
      action: () => void playerStore.playTracks(o.all && o.index !== undefined && one ? o.all : tracks, o.all && o.index !== undefined && one ? o.index : 0, o.context ?? null),
    },
    { label: 'Play next', icon: ListStart, action: () => void playerStore.queueAdd(tracks, true) },
    { label: 'Add to queue', icon: ListPlus, action: () => void playerStore.queueAdd(tracks, false) },
    { label: 'Add to playlist', icon: ListMusic, sub: playlistSubmenu(tracks) },
    { sep: true },
  ]
  if (one) items.push({ label: 'Start radio', icon: Radio, action: () => void startRadio(one) })
  const allFav = tracks.every((t) => t.favorite)
  items.push({
    label: allFav ? 'Remove from favorites' : 'Add to favorites', icon: Heart,
    action: () => tracks.forEach((t) => { if (t.favorite === allFav) void toggleFavorite(t) }),
  })
  if (one) {
    items.push({ label: 'Edit info…', icon: Pencil, action: () => (ui.tagEditor = one) })
    items.push({ label: 'Show in Explorer', icon: FolderOpen, action: () => void showInExplorer(one) })
  }
  if (tracks.length > 1) items.push({ label: 'Merge into one song', icon: Merge, action: () => void mergeTracks(tracks) })
  if (one?.source === 'local') items.push({ label: 'Find online match…', icon: Search, action: () => (ui.matchTrack = one) })
  if (tracks.every((t) => t.source === 'local')) items.push({ label: 'Match online again', icon: Globe, action: () => void rematchTracks(tracks) })
  const extra = slots.trackMenuItems(tracks)
  if (extra.length) items.push({ sep: true }, ...extra)
  items.push({ sep: true })
  if (o.removeFromPlaylist) items.push({ label: 'Remove from playlist', icon: Minus, action: o.removeFromPlaylist })
  items.push({ label: 'Delete…', icon: Trash2, danger: true, action: () => void deleteTracks(tracks) })
  return items
}

export async function addToPlaylistById(id: number, trackIds: number[]) {
  await guard(plApi.addTracks(id, trackIds))
  void playlistsStore.load()
}
