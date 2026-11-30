import { isTauri } from '../api'
import { ui } from '../stores/ui.svelte'
import { layout } from '../stores/layout.svelte'
import { toasts } from '../stores/toasts.svelte'
import { fsStyles, fsStyleOrDefault } from './registry'
import { pickableVisualizers, getVisualizer } from '../visualizers/registry'

export { fsStyles, getFsStyle, fsStyleOrDefault, type FsStyle } from './registry'
export type { FsProps, FsStyleMeta } from './types'

/** Enter or leave the dedicated fullscreen player (real OS fullscreen under Tauri). */
export async function setFullscreen(on: boolean) {
  if (ui.fullscreen === on) return
  ui.fullscreen = on
  if (!isTauri) {
    // in the browser mock, best effort real fullscreen (may be refused without a gesture)
    try { if (on) await document.documentElement.requestFullscreen?.(); else if (document.fullscreenElement) await document.exitFullscreen() } catch { /* ignore */ }
    return
  }
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().setFullscreen(on)
  } catch (e) {
    toasts.error('Fullscreen failed: ' + String(e))
  }
}
export const toggleFullscreen = () => setFullscreen(!ui.fullscreen)

/** Whether the visualizer is currently showing in the active fullscreen style. */
export function fsVizOn(): boolean {
  const st = fsStyleOrDefault(layout.d.fsStyle)
  return st.supportsVisualizer && layout.d.vizEnabled && (layout.d.fsViz[st.id] ?? !!st.defaultVisualizer)
}

/** A short label the fullscreen host shows briefly after a keyboard toggle. */
export const fsHud = { text: '', at: 0, listeners: new Set<(t: string) => void>() }
function hud(text: string) { fsHud.text = text; fsHud.at = performance.now(); fsHud.listeners.forEach((l) => l(text)) }

export const fsToggles = {
  lyrics: () => {
    const st = fsStyleOrDefault(layout.d.fsStyle)
    if (!st.supportsLyrics) { hud(`${st.name} has no lyrics view`); return }
    layout.set({ fsLyrics: !layout.d.fsLyrics })
    hud(layout.d.fsLyrics ? 'Lyrics on' : 'Lyrics off')
  },
  /** Simple on/off for the visualizer in the current style. */
  vizOnOff: () => {
    const st = fsStyleOrDefault(layout.d.fsStyle)
    if (!st.supportsVisualizer) { hud(`${st.name} has no visualizer`); return }
    const on = !fsVizOn()
    layout.set({ fsViz: { ...layout.d.fsViz, [st.id]: on }, ...(on ? { vizEnabled: true } : {}) })
    hud(on ? `Visualizer: ${getVisualizer(layout.d.vizStyle)?.name ?? layout.d.vizStyle}` : 'Visualizer off')
  },
  /** V key: off -> first preset -> ... -> last preset -> off. */
  viz: () => {
    const st = fsStyleOrDefault(layout.d.fsStyle)
    if (!st.supportsVisualizer) { hud(`${st.name} has no visualizer`); return }
    const list = pickableVisualizers.map((v) => v.id)
    if (!list.length) return
    const fsViz = { ...layout.d.fsViz }
    if (!fsVizOn()) {
      fsViz[st.id] = true
      layout.set({ fsViz, vizEnabled: true, vizStyle: list[0] })
      hud(`Visualizer: ${pickableVisualizers[0].name}`)
      return
    }
    const i = list.indexOf(layout.d.vizStyle)
    if (i < 0 || i >= list.length - 1) {
      fsViz[st.id] = false
      layout.set({ fsViz })
      hud('Visualizer off')
    } else {
      layout.set({ vizStyle: list[i + 1] })
      hud(`Visualizer: ${pickableVisualizers[i + 1].name}`)
    }
  },
  /** T key: next fullscreen style. */
  style: () => {
    if (!fsStyles.length) return
    const i = fsStyles.findIndex((s) => s.id === fsStyleOrDefault(layout.d.fsStyle).id)
    const next = fsStyles[(i + 1) % fsStyles.length]
    layout.set({ fsStyle: next.id })
    hud(next.name)
  },
  setStyle: (id: string) => {
    const st = fsStyles.find((s) => s.id === id)
    if (st) { layout.set({ fsStyle: st.id }); hud(st.name) }
  },
}
