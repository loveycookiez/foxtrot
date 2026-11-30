import type { Component } from 'svelte'
import { collect } from '../util/registry'
import type { FsProps, FsStyleMeta, FsStyleModule } from './types'

export type { FsProps, FsStyleMeta } from './types'

export interface FsStyle extends FsStyleMeta {
  component: Component<{ fs: FsProps }>
}

export const fsStyles: FsStyle[] = collect<FsStyle>(
  'fullscreen',
  import.meta.glob('./styles/*.svelte', { eager: true }),
  (mod) => {
    const m = mod as unknown as Partial<FsStyleModule>
    if (!m.meta || !m.default) return undefined
    return { ...m.meta, component: m.default }
  },
)

export const DEFAULT_FS = 'immersive'

export function getFsStyle(id: string | null | undefined): FsStyle | undefined {
  return id ? fsStyles.find((s) => s.id === id) : undefined
}
export function fsStyleOrDefault(id: string | null | undefined): FsStyle {
  return getFsStyle(id) ?? getFsStyle(DEFAULT_FS) ?? fsStyles[0]
}
