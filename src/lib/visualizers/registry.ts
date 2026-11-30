import { collect } from '../util/registry'
import type { VisualizerPreset } from './types'

export type { VisualizerPreset, VizFrame, VizColors, VizContext, VizInstance, RGB } from './types'
export { defineVisualizer } from './types'

export const visualizers: VisualizerPreset[] = collect<VisualizerPreset>(
  'visualizers',
  import.meta.glob('./presets/*.ts', { eager: true }),
  undefined,
  (p) => (typeof p.create !== 'function' ? 'missing create()' : null),
)

/** Presets shown in pickers and the fullscreen V cycle. */
export const pickableVisualizers = visualizers.filter((v) => !v.hidden)

export const DEFAULT_VIZ = 'bars'

export function getVisualizer(id: string | null | undefined): VisualizerPreset | undefined {
  return id ? visualizers.find((v) => v.id === id) : undefined
}

/** Resolve an id, falling back to the default (or the first available preset). */
export function visualizerOrDefault(id: string | null | undefined): VisualizerPreset {
  return getVisualizer(id) ?? getVisualizer(DEFAULT_VIZ) ?? visualizers[0]
}
