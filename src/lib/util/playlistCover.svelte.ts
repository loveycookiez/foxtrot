import { ClipboardPaste, Disc3, ImageOff, FolderOpen, Link } from '@lucide/svelte'
import { playlists as api, errMsg, isTauri, type Playlist } from '../api'
import { playlistsStore } from '../stores/playlists.svelte'
import { playerStore } from '../stores/player.svelte'
import { toasts } from '../stores/toasts.svelte'
import { ui, type MenuItem } from '../stores/ui.svelte'

const IMG_EXT = /\.(png|jpe?g|webp|gif|bmp|avif|tiff?)$/i
const IMG_FILTER = [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp', 'avif', 'tif', 'tiff'] }]

/** Id of the playlist currently hovered by a drag that carries an image (drives the drop highlight). */
export const coverDrop = $state<{ target: number | null }>({ target: null })

/** Set (or clear with null) a playlist image: optimistic, with a toast and rollback on failure. */
export async function setPlaylistCover(p: Playlist, source: string | null): Promise<boolean> {
  const before = playlistsStore.get(p.id)?.coverPath ?? p.coverPath
  const previewable = source === null || /^(data:|https?:)/.test(source)
  if (previewable) playlistsStore.patchLocal(p.id, { coverPath: source })
  playlistsStore.busy.add(p.id)
  try {
    const saved = await api.setCover(p.id, source)
    playlistsStore.patchLocal(p.id, { coverPath: saved.coverPath, updatedAt: saved.updatedAt })
    toasts.success(source === null ? 'Playlist image removed' : 'Playlist image updated')
    return true
  } catch (e) {
    playlistsStore.patchLocal(p.id, { coverPath: before })
    toasts.error(`Image: ${errMsg(e)}`)
    return false
  } finally {
    playlistsStore.busy.delete(p.id)
  }
}

function readAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader()
    r.onload = () => resolve(String(r.result))
    r.onerror = () => reject(r.error ?? new Error('Could not read the image'))
    r.readAsDataURL(file)
  })
}

export async function chooseCoverFile(p: Playlist) {
  if (isTauri) {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const path = await open({ multiple: false, filters: IMG_FILTER })
    if (typeof path === 'string') await setPlaylistCover(p, path)
    return
  }
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = 'image/*'
  input.onchange = async () => {
    const f = input.files?.[0]
    if (f) await setPlaylistCover(p, await readAsDataUrl(f))
  }
  input.click()
}

export async function pasteCoverImage(p: Playlist) {
  try {
    if (navigator.clipboard?.read) {
      for (const item of await navigator.clipboard.read()) {
        const type = item.types.find((t) => t.startsWith('image/'))
        if (type) { await setPlaylistCover(p, await readAsDataUrl(await item.getType(type))); return }
      }
    }
    const text = (await navigator.clipboard.readText()).trim()
    if (/^https?:\/\/\S+$/i.test(text) || /^data:image\//i.test(text)) { await setPlaylistCover(p, text); return }
    toasts.info('No image on the clipboard')
  } catch (e) {
    toasts.error(`Paste failed: ${errMsg(e)}`)
  }
}

export async function coverFromUrl(p: Playlist) {
  const v = (await ui.prompt({ title: 'Image from URL', label: 'Image address (https://…)', confirmLabel: 'Use image' }))?.trim()
  if (!v) return
  if (!/^(https?:\/\/\S+|data:image\/)/i.test(v)) { toasts.error('That is not an image address'); return }
  await setPlaylistCover(p, v)
}

export async function useCurrentSongCover(p: Playlist) {
  const t = playerStore.current
  const src = t?.coverPath || t?.coverUrl
  if (!src) { toasts.info(t ? 'The current song has no cover' : 'Nothing is playing') ; return }
  await setPlaylistCover(p, src)
}

export const removePlaylistCover = (p: Playlist) => setPlaylistCover(p, null)

export function coverMenu(p: Playlist): MenuItem[] {
  return [
    { label: 'Choose file…', icon: FolderOpen, action: () => void chooseCoverFile(p) },
    { label: 'Paste image', icon: ClipboardPaste, action: () => void pasteCoverImage(p) },
    { label: 'From URL…', icon: Link, action: () => void coverFromUrl(p) },
    { label: 'Use cover of current song', icon: Disc3, action: () => void useCurrentSongCover(p) },
    { label: 'Remove image', icon: ImageOff, disabled: !p.coverPath, action: () => void removePlaylistCover(p) },
  ]
}

/** What a drag from the browser carries: an image file or an image URL. */
function sourceFromTransfer(dt: DataTransfer): Promise<string | null> | string | null {
  const file = Array.from(dt.files).find((f) => f.type.startsWith('image/'))
  if (file) return readAsDataUrl(file)
  const html = dt.getData('text/html')
  const m = html && /<img[^>]+src=["']([^"']+)["']/i.exec(html)
  if (m && /^(https?:|data:image\/)/i.test(m[1])) return m[1]
  const uri = (dt.getData('text/uri-list') || dt.getData('text/plain')).split(/\r?\n/).find((l) => /^(https?:\/\/|data:image\/)/i.test(l.trim()))
  return uri ? uri.trim() : null
}

function hasImage(dt: DataTransfer | null): boolean {
  if (!dt) return false
  const types = Array.from(dt.types)
  if (types.some((t) => t.startsWith('application/x-foxtrot'))) return false
  if (types.includes('Files')) return true
  return types.includes('text/uri-list') || types.includes('text/plain') || types.includes('text/html')
}

/** Svelte action: make an element a drop target for playlist images (HTML5 drag in the browser, files or image URLs). */
export function coverDropTarget(node: HTMLElement, getPlaylist: () => Playlist | undefined) {
  node.dataset.coverDrop = String(getPlaylist()?.id ?? '')
  let depth = 0
  const enter = (e: DragEvent) => {
    if (!hasImage(e.dataTransfer)) return
    e.preventDefault()
    depth++
    coverDrop.target = getPlaylist()?.id ?? null
  }
  const over = (e: DragEvent) => {
    if (!hasImage(e.dataTransfer)) return
    e.preventDefault()
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
  }
  const leave = () => {
    depth = Math.max(0, depth - 1)
    if (depth === 0 && coverDrop.target === getPlaylist()?.id) coverDrop.target = null
  }
  const drop = async (e: DragEvent) => {
    depth = 0
    const p = getPlaylist()
    if (!p || !e.dataTransfer || !hasImage(e.dataTransfer)) return
    const src = sourceFromTransfer(e.dataTransfer)
    if (!src) { coverDrop.target = null; return }
    e.preventDefault()
    e.stopPropagation()
    coverDrop.target = null
    try {
      const s = await src
      if (s) await setPlaylistCover(p, s)
    } catch (err) {
      toasts.error(`Image: ${errMsg(err)}`)
    }
  }
  node.addEventListener('dragenter', enter)
  node.addEventListener('dragover', over)
  node.addEventListener('dragleave', leave)
  node.addEventListener('drop', drop)
  return {
    update(g: () => Playlist | undefined) { getPlaylist = g; node.dataset.coverDrop = String(g()?.id ?? '') },
    destroy() {
      node.removeEventListener('dragenter', enter)
      node.removeEventListener('dragover', over)
      node.removeEventListener('dragleave', leave)
      node.removeEventListener('drop', drop)
    },
  }
}

let dropInit = false
/** Tauri swallows OS file drops (no HTML5 events), so listen to the webview drag-drop event and hit-test it. */
export async function initCoverFileDrop() {
  if (!isTauri || dropInit) return
  dropInit = true
  try {
    const { getCurrentWebview } = await import('@tauri-apps/api/webview')
    const at = (pos: { x: number; y: number }) => {
      const el = document.elementFromPoint(pos.x / window.devicePixelRatio, pos.y / window.devicePixelRatio)
      const id = (el?.closest('[data-cover-drop]') as HTMLElement | null)?.dataset.coverDrop
      return id ? Number(id) : null
    }
    await getCurrentWebview().onDragDropEvent((ev) => {
      const pl = ev.payload
      if (pl.type === 'leave') { coverDrop.target = null; return }
      if (pl.type === 'over' || pl.type === 'enter') { coverDrop.target = at(pl.position); return }
      if (pl.type === 'drop') {
        const id = at(pl.position)
        coverDrop.target = null
        if (id === null) return
        const p = playlistsStore.get(id)
        const path = pl.paths.find((x) => IMG_EXT.test(x))
        if (!p) return
        if (!path) { toasts.info('Drop an image file (png, jpg, webp…) to set the playlist image'); return }
        void setPlaylistCover(p, path)
      }
    })
  } catch (e) {
    console.warn('[cover-drop]', e)
  }
}
