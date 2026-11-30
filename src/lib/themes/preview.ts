import { FONTS, loadFont } from './fonts'
import type { ThemePreset } from './types'

/**
 * Inline style string that applies a theme's tokens to one element. Put it on an element with
 * class "theme-scope" (which re-declares every derived token) to preview the theme in a subtree.
 */
export function themeScopeStyle(t: ThemePreset): string {
  const parts: string[] = []
  for (const [k, v] of Object.entries(t.tokens)) if (k.startsWith('--') && typeof v === 'string') parts.push(`${k}: ${v}`)
  if (t.fonts?.ui) parts.push(`--font-ui: ${FONTS[t.fonts.ui].stack}`)
  if (t.fonts?.display) parts.push(`--font-display: ${FONTS[t.fonts.display].stack}`)
  if (t.fonts?.mono) parts.push(`--font-mono: ${FONTS[t.fonts.mono].stack}`)
  parts.push(`color-scheme: ${t.mode}`)
  return parts.join('; ')
}

/** Load the fonts a theme uses (for previews). */
export function loadThemeFonts(t: ThemePreset) {
  for (const k of Object.values(t.fonts ?? {})) if (k) void loadFont(k)
}
