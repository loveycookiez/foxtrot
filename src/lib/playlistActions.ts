import { Play, Pin, PinOff, Pencil, Copy, Trash2, Download, Shuffle, Image as ImageIcon } from '@lucide/svelte'
import { playlists as api, isTauri, type Playlist, type Track } from './api'
import { playlistsStore } from './stores/playlists.svelte'
import { playerStore } from './stores/player.svelte'
import { ui, type MenuItem } from './stores/ui.svelte'
import { guard, toasts } from './stores/toasts.svelte'
import { nav, router } from './stores/router.svelte'
import { coverMenu } from './util/playlistCover.svelte'

export async function playPlaylist(p: Playlist, shuffle = false) {
  const d = await guard(api.get(p.id), 'Playlist')
  if (!d || !d.tracks.length) { if (d) toasts.info('This playlist is empty'); return }
  if (shuffle) await playerStore.setShuffle(true)
  await playerStore.playTracks(d.tracks, shuffle ? Math.floor(Math.random() * d.tracks.length) : 0, `playlist:${p.id}`)
}

export async function renamePlaylist(p: Playlist) {
  const name = await ui.prompt({ title: 'Rename playlist', label: 'Name', value: p.name })
  if (name?.trim() && name.trim() !== p.name) {
    await guard(api.update(p.id, { name: name.trim() }))
    void playlistsStore.load()
  }
}

export async function deletePlaylist(p: Playlist) {
  const r = await ui.confirm({ title: 'Delete playlist?', message: `"${p.name}" will be deleted. Your tracks stay in the library.`, confirmLabel: 'Delete', danger: true })
  if (!r.ok) return
  await guard(api.delete(p.id))
  await playlistsStore.load()
  if (router.name === 'playlist' && router.route.params[0] === String(p.id)) nav.library('tracks')
}

export async function exportPlaylist(p: Playlist) {
  if (!isTauri) { toasts.info('Export is available in the desktop app'); return }
  const { save } = await import('@tauri-apps/plugin-dialog')
  const path = await save({ defaultPath: `${p.name}.m3u8`, filters: [{ name: 'Playlist', extensions: ['m3u8', 'm3u'] }] })
  if (!path) return
  const r = await guard(api.exportM3u(p.id, path), 'Export')
  if (r !== undefined) toasts.success('Playlist exported')
}

export async function importPlaylist() {
  if (!isTauri) { toasts.info('Import is available in the desktop app'); return }
  const { open } = await import('@tauri-apps/plugin-dialog')
  const path = await open({ multiple: false, filters: [{ name: 'Playlist', extensions: ['m3u8', 'm3u'] }] })
  if (typeof path !== 'string') return
  const p = await guard(api.importM3u(path), 'Import')
  if (p) { await playlistsStore.load(); toasts.success(`Imported "${p.name}"`); nav.playlist(p.id) }
}

export function playlistMenu(p: Playlist): MenuItem[] {
  return [
    { label: 'Play', icon: Play, action: () => void playPlaylist(p) },
    { label: 'Shuffle', icon: Shuffle, action: () => void playPlaylist(p, true) },
    { sep: true },
    { label: p.pinned ? 'Unpin' : 'Pin to top', icon: p.pinned ? PinOff : Pin, action: () => void guard(api.update(p.id, { pinned: !p.pinned })).then(() => playlistsStore.load()) },
    { label: 'Change image', icon: ImageIcon, sub: coverMenu(p) },
    { label: 'Rename…', icon: Pencil, action: () => void renamePlaylist(p) },
    ...(p.smartRules ? [{ label: 'Edit rules…', icon: Pencil, action: () => (ui.smartEditor = { id: p.id }) } as MenuItem] : []),
    { label: 'Duplicate', icon: Copy, action: () => void guard(api.duplicate(p.id)).then(() => playlistsStore.load()) },
    { label: 'Export M3U…', icon: Download, action: () => void exportPlaylist(p) },
    { sep: true },
    { label: 'Delete…', icon: Trash2, danger: true, action: () => void deletePlaylist(p) },
  ]
}

export type { Track }
