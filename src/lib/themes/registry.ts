import { collect } from '../util/registry'
import type { ThemePreset } from './types'

export type { ThemePreset, ThemeTokens, TokenName, ThemeFonts } from './types'
export { defineTheme } from './types'

/** Default dark and light presets (always present). */
export const DEFAULT_DARK = 'foxfire'
export const DEFAULT_LIGHT = 'daylight'

export const themes: ThemePreset[] = collect<ThemePreset>(
  'themes',
  import.meta.glob('./presets/*.ts', { eager: true }),
  undefined,
  (t) => (t.mode !== 'dark' && t.mode !== 'light' ? 'mode must be "dark" or "light"' : !t.tokens || typeof t.tokens !== 'object' ? 'missing tokens' : !t.preview ? 'missing preview colours' : null),
)

const byId = new Map(themes.map((t) => [t.id, t]))

export function getTheme(id: string | null | undefined): ThemePreset | undefined {
  return id ? byId.get(id) : undefined
}

/** Resolve an id to a preset of the wanted mode, falling back to the built-in default. */
export function themeOrDefault(id: string | null | undefined, mode: 'dark' | 'light'): ThemePreset {
  const t = getTheme(id)
  if (t && t.mode === mode) return t
  return byId.get(mode === 'dark' ? DEFAULT_DARK : DEFAULT_LIGHT) ?? themes.find((x) => x.mode === mode) ?? themes[0]
}
