import { Play, ListPlus, ListStart, ListMusic, Radio, Heart, Pencil, FolderOpen, Trash2, Plus, Minus } from '@lucide/svelte'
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

export async function showInExplorer(t: Track) {
  if (!isTauri) { toasts.info('Available in the desktop app: ' + t.path); return }
  try {
    const { revealItemInDir } = await import('@tauri-apps/plugin-opener')
    await revealItemInDir(t.path)
  } catch (e) { toasts.error('Could not open Explorer: ' + String(e)) }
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
