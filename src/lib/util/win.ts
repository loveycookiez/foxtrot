import { isTauri } from '../api'

export function windowLabel(): string {
  if (isTauri) {
    try {
      const m = (window as unknown as { __TAURI_INTERNALS__: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__
      return m.metadata?.currentWindow?.label ?? 'main'
    } catch { /* fall through */ }
    return 'main'
  }
  const q = new URLSearchParams(location.search)
  // browser mock: ?mini renders the mini player, ?overlay=<pluginId>[--name] a plugin overlay window
  if (q.get('overlay')) return 'overlay-' + q.get('overlay')
  return q.has('mini') ? 'mini' : 'main'
}

/** For an overlay window label ("overlay-<pluginId>" or "overlay-<pluginId>--<name>"), its parts. */
export function parseOverlayLabel(label: string): { pluginId: string; name: string } | null {
  if (!label.startsWith('overlay-')) return null
  const rest = label.slice(8)
  const i = rest.indexOf('--')
  return i < 0 ? { pluginId: rest, name: 'default' } : { pluginId: rest.slice(0, i), name: rest.slice(i + 2) || 'default' }
}

async function w() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  return getCurrentWindow()
}
export const win = {
  minimize: async () => isTauri && (await w()).minimize(),
  toggleMaximize: async () => isTauri && (await w()).toggleMaximize(),
  close: async () => isTauri && (await w()).close(),
}

export async function openExternal(url: string) {
  // Only plain web links: never javascript:, file:, or custom schemes.
  if (!/^https?:\/\//i.test(url)) return
  if (isTauri) {
    const { openUrl } = await import('@tauri-apps/plugin-opener')
    await openUrl(url)
  } else window.open(url, '_blank', 'noopener,noreferrer')
}
export async function openPath(path: string) {
  if (isTauri) {
    const { openPath } = await import('@tauri-apps/plugin-opener')
    await openPath(path)
  }
}
