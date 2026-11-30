/**
 * Fonts available to themes. A theme references a font by key (`fonts: { ui: 'outfit' }`);
 * the manager imports the @fontsource CSS lazily, only when a theme using it is applied.
 *
 * Keys:
 *   inter          Inter Variable (default UI font, always loaded)
 *   system         Segoe UI Variable / system-ui (no download)
 *   jetbrains-mono JetBrains Mono Variable (monospace, techy)
 *   space-grotesk  Space Grotesk Variable (geometric grotesk, display)
 *   fraunces       Fraunces Variable (soft serif, editorial display)
 *   outfit         Outfit Variable (round geometric sans)
 *   press-start-2p Press Start 2P (8-bit pixel font; use small sizes, display only)
 *   noto-sans-jp   Noto Sans JP Variable (Japanese + Latin)
 *   serif          Georgia / Cambria (system serif, no download)
 *   mono           Cascadia Code / Consolas (system monospace, no download)
 */
export type FontKey =
  | 'inter' | 'system' | 'jetbrains-mono' | 'space-grotesk' | 'fraunces' | 'outfit' | 'press-start-2p' | 'noto-sans-jp' | 'serif' | 'mono'

export interface FontDef {
  label: string
  /** Full CSS font-family stack. */
  stack: string
  /** Lazy loader for the font CSS (undefined = system font or always loaded). */
  load?: () => Promise<unknown>
}

const SANS = '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif'

export const FONTS: Record<FontKey, FontDef> = {
  inter: { label: 'Inter', stack: `"Inter Variable", ${SANS}` },
  system: { label: 'System (Segoe UI)', stack: SANS },
  'jetbrains-mono': { label: 'JetBrains Mono', stack: '"JetBrains Mono Variable", ui-monospace, Consolas, monospace', load: () => import('@fontsource-variable/jetbrains-mono') },
  'space-grotesk': { label: 'Space Grotesk', stack: `"Space Grotesk Variable", ${SANS}`, load: () => import('@fontsource-variable/space-grotesk') },
  fraunces: { label: 'Fraunces', stack: '"Fraunces Variable", Georgia, Cambria, serif', load: () => import('@fontsource-variable/fraunces') },
  outfit: { label: 'Outfit', stack: `"Outfit Variable", ${SANS}`, load: () => import('@fontsource-variable/outfit') },
  'press-start-2p': { label: 'Press Start 2P', stack: '"Press Start 2P", ui-monospace, Consolas, monospace', load: () => import('@fontsource/press-start-2p') },
  'noto-sans-jp': { label: 'Noto Sans JP', stack: `"Noto Sans JP Variable", ${SANS}`, load: () => import('@fontsource-variable/noto-sans-jp') },
  serif: { label: 'System serif', stack: 'Georgia, Cambria, "Times New Roman", serif' },
  mono: { label: 'System mono', stack: 'ui-monospace, "Cascadia Code", Consolas, monospace' },
}

const loaded = new Map<FontKey, Promise<void>>()

/** Load a font's CSS once. Never throws (a missing font just falls back down the stack). */
export function loadFont(key: FontKey): Promise<void> {
  const def = FONTS[key]
  if (!def?.load) return Promise.resolve()
  let p = loaded.get(key)
  if (!p) {
    p = def.load().then(() => undefined, (e) => console.warn('[themes] font failed to load', key, e))
    loaded.set(key, p)
  }
  return p
}

export function fontStack(key: FontKey | undefined): string | undefined {
  return key ? FONTS[key]?.stack : undefined
}
