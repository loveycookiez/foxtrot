import type { Component } from 'svelte'
import { collect } from '../util/registry'
import { layout, normalize, type LayoutData } from '../stores/layout.svelte'
import { getLayout, resolvePreset } from '../layouts/registry'
import { getTheme } from '../themes/registry'
import { toasts } from '../stores/toasts.svelte'
import type { Appearance, SkinComponents, WordKey } from './types'

export type { Appearance, SkinComponents, WordKey, NavItemProps, TrackRowProps } from './types'
export { defineAppearance } from './types'

export const DEFAULT_APPEARANCE = 'default'

/** Shape check on top of the shared id/duplicate checks: null when valid, else why not. */
export function validateAppearance(a: Appearance): string | null {
  if (!a.preview) return 'missing preview colours'
  if (a.layout !== undefined && typeof a.layout !== 'string') return 'layout must be a layout preset id'
  if (a.components !== undefined && (typeof a.components !== 'object' || a.components === null)) return 'components must be an object'
  if (a.css !== undefined && typeof a.css !== 'string') return 'css must be a string'
  return null
}

export const appearances: Appearance[] = collect<Appearance>(
  'appearances',
  import.meta.glob('./presets/*.ts', { eager: true }),
  undefined,
  validateAppearance,
)

export function getAppearance(id: string | null | undefined): Appearance | undefined {
  return id ? appearances.find((a) => a.id === id) : undefined
}

/** The appearance on screen (unknown ids, for example from a removed skin, fall back to the default). */
export function activeAppearance(): Appearance | undefined {
  return getAppearance(layout.d.appearance) ?? getAppearance(DEFAULT_APPEARANCE)
}

/** Replacement component for a surface, or the given default. Reactive: reads the layout store. */
export function skinComponent<K extends keyof SkinComponents>(key: K, fallback: NonNullable<SkinComponents[K]>): NonNullable<SkinComponents[K]> {
  return (activeAppearance()?.components?.[key] ?? fallback) as NonNullable<SkinComponents[K]>
}

/** A reworded text of the active skin, or the default. Reactive. */
export function word(key: WordKey, fallback: string): string {
  return activeAppearance()?.words?.[key] ?? fallback
}

/** A skin's icon for a navigation item, or the default. Reactive. */
export function navIcon(id: string, fallback: Component<any>): Component<any> {
  return activeAppearance()?.navIcons?.[id] ?? fallback
}

/** Track list row height for the active skin. Reactive. */
export function rowHeight(dense: boolean): number {
  const r = activeAppearance()?.rowHeight
  return r ? (dense ? r.compact : r.comfortable) : dense ? 34 : 48
}

/** The layout that applying `a` on top of `current` produces (pure). Unknown theme or layout ids are ignored. */
export function resolveAppearance(a: Appearance, current: LayoutData = layout.d): LayoutData {
  let next = resolvePreset(getLayout(a.layout ?? 'classic') ?? getLayout('classic')!, current)
  if (a.overrides) next = normalize(a.overrides, next)
  const dark = getTheme(a.themes?.dark)
  const light = getTheme(a.themes?.light)
  return {
    ...next,
    appearance: a.id,
    themeDark: dark && dark.mode === 'dark' ? dark.id : next.themeDark,
    themeLight: light && light.mode === 'light' ? light.id : next.themeLight,
  }
}

/** Apply an appearance with an Undo toast. Returns false for an unknown id. */
export function applyAppearance(id: string, opts: { silent?: boolean } = {}): boolean {
  const a = getAppearance(id)
  if (!a) return false
  const before = JSON.parse(JSON.stringify(layout.d)) as LayoutData
  layout.replace(resolveAppearance(a, before))
  if (!opts.silent) toasts.push('success', `Appearance: ${a.name}`, 6000, { label: 'Undo', run: () => layout.replace(before) })
  return true
}
