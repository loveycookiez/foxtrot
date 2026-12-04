import type { ThemePreset } from './types'

/** Theme-specific checks on top of the shared id/duplicate checks: null when valid, else why not. */
export function validateTheme(t: ThemePreset): string | null {
  if (t.mode !== 'dark' && t.mode !== 'light') return 'mode must be "dark" or "light"'
  if (!t.tokens || typeof t.tokens !== 'object') return 'missing tokens'
  if (!t.preview) return 'missing preview colours'
  return null
}
