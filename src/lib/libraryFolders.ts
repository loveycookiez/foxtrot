import { isTauri } from './api'
import { settings } from './stores/settings.svelte'
import { toasts } from './stores/toasts.svelte'

/** Pick one or more folders and add them to the library folders (the backend rescans on change). */
export async function addLibraryFolders(): Promise<void> {
  if (!isTauri) { toasts.info('The folder picker is available in the desktop app'); return }
  const { open } = await import('@tauri-apps/plugin-dialog')
  const d = await open({ directory: true, multiple: true })
  const picked = Array.isArray(d) ? d : typeof d === 'string' ? [d] : []
  if (!picked.length) return
  const have = settings.value.libraryFolders ?? []
  const lower = new Set(have.map((f) => f.toLowerCase()))
  const add = picked.filter((f) => !lower.has(f.toLowerCase()))
  if (add.length) settings.update({ libraryFolders: [...have, ...add] })
}

export function removeLibraryFolder(path: string) {
  settings.update({ libraryFolders: (settings.value.libraryFolders ?? []).filter((f) => f !== path) })
}
