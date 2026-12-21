/**
 * Layout presets. One file per preset in `src/lib/layouts/presets/<id>.ts`, default-exporting
 * `defineLayout({...})`. Discovered automatically. See docs/EXTENDING.md > Layouts.
 */
import type { Component } from 'svelte'
import type { LayoutData } from '../stores/layout.svelte'

/** The parts of LayoutData a preset may set (personal choices like theme/plugins are excluded). */
export type LayoutPresetData = Partial<Omit<LayoutData, 'v' | 'preset' | 'appearance' | 'themeDark' | 'themeLight' | 'plugins' | 'pluginSettings'>>

export interface LayoutPreset {
  /** Unique, kebab-case. Used in `?layout=<id>` and the palette ("Layout: <name>"). */
  id: string
  name: string
  description: string
  /** A lucide icon component (import { Columns3 } from '@lucide/svelte'). */
  icon: Component<any>
  /**
   * What the preset changes. Structural keys it leaves out (see STRUCTURAL_KEYS) are reset to
   * the classic defaults when applied, so presets never inherit each other's quirks; list keys
   * it leaves out (homeWidgets, columns, navOrder) keep the user's arrangement.
   */
  layout: LayoutPresetData
  order?: number
  tags?: string[]
}

export function defineLayout(p: LayoutPreset): LayoutPreset {
  return p
}
