import { collect } from '../util/registry'
import { layout, defaultLayout, normalize, type LayoutData } from '../stores/layout.svelte'
import { toasts } from '../stores/toasts.svelte'
import type { LayoutPreset } from './types'

export type { LayoutPreset, LayoutPresetData } from './types'
export { defineLayout } from './types'

export const layouts: LayoutPreset[] = collect<LayoutPreset>(
  'layouts',
  import.meta.glob('./presets/*.ts', { eager: true }),
  undefined,
  (p) => (!p.layout || typeof p.layout !== 'object' ? 'missing layout' : !p.icon ? 'missing icon' : null),
)

export function getLayout(id: string | null | undefined): LayoutPreset | undefined {
  return id ? layouts.find((l) => l.id === id) : undefined
}

/** Keys every preset controls: when a preset omits one, the classic default is used. */
export const STRUCTURAL_KEYS = [
  'sidebarSide', 'sidebarVisible', 'sidebarCollapsed', 'sidebarWidth', 'navStyle',
  'rightOpen', 'rightWidth', 'rightTab',
  'playerBar', 'playerBarPos', 'playerBarVariant',
  'contentMaxWidth', 'contentAlign', 'density', 'coverScale',
] as const satisfies readonly (keyof LayoutData)[]

/** The layout that applying `p` on top of `current` produces (pure; used for previews too). */
export function resolvePreset(p: LayoutPreset, current: LayoutData = layout.d): LayoutData {
  const def = defaultLayout() as unknown as Record<string, unknown>
  const base = { ...current } as unknown as Record<string, unknown>
  for (const k of STRUCTURAL_KEYS) base[k] = def[k]
  return normalize({ ...p.layout, preset: p.id }, base as unknown as LayoutData)
}

/** Apply a preset with an Undo toast. Returns false for an unknown id. */
export function applyLayout(id: string, opts: { silent?: boolean } = {}): boolean {
  const p = getLayout(id)
  if (!p) return false
  const before = JSON.parse(JSON.stringify(layout.d)) as LayoutData
  layout.replace(resolvePreset(p, before))
  if (!opts.silent) toasts.push('success', `Layout: ${p.name}`, 6000, { label: 'Undo', run: () => layout.replace(before) })
  return true
}
