/**
 * Theme presets. One file per preset in `src/lib/themes/presets/<id>.ts`, default-exporting
 * `defineTheme({...})`. The registry discovers them automatically (import.meta.glob).
 * See docs/EXTENDING.md > Themes for the full token reference.
 */
import type { FontKey } from './fonts'

/** Every design token the app reads. Values are plain CSS values. */
export type TokenName =
  // accent
  | '--accent-rgb' | '--accent-2' | '--on-accent'
  // background layers
  | '--bg' | '--bg-2' | '--bg-3' | '--app-bg' | '--app-glow'
  // surfaces
  | '--panel' | '--surface' | '--surface-2' | '--surface-3' | '--hover' | '--menu-bg' | '--scrim' | '--tooltip-bg'
  | '--border' | '--border-strong'
  // chrome regions
  | '--titlebar-bg' | '--titlebar-border' | '--sidebar-bg' | '--sidebar-border' | '--sidebar-active-bg' | '--sidebar-active-fg'
  | '--rightpanel-bg' | '--playerbar-bg' | '--playerbar-border' | '--card-bg' | '--card-border' | '--input-bg'
  | '--play-bg' | '--play-fg' | '--close-hover'
  // text
  | '--text' | '--text-2' | '--text-3'
  // status
  | '--danger' | '--success' | '--warn' | '--on-danger'
  // shape
  | '--radius-scale' | '--radius-xs' | '--radius-sm' | '--radius' | '--radius-md' | '--radius-lg' | '--radius-xl' | '--radius-pill'
  | '--radius-btn' | '--radius-cover' | '--border-w'
  // depth
  | '--shadow' | '--shadow-sm' | '--shadow-lg' | '--shadow-cover' | '--cover-shadow' | '--blur' | '--blur-strong' | '--saturate'
  // type (prefer `fonts` for families; these are for sizes/weights or raw stacks)
  | '--font-ui' | '--font-display' | '--font-mono' | '--font-size' | '--line-height'
  | '--heading-weight' | '--display-weight' | '--heading-tracking' | '--display-tracking'
  | '--label-transform' | '--label-tracking' | '--font-features'
  // spacing (layouts control density; themes may still nudge these)
  | '--sp-1' | '--sp-2' | '--sp-3' | '--sp-4' | '--sp-5' | '--sp-6' | '--page-pad-y' | '--page-pad-x' | '--page-max'
  | '--titlebar-h'
  // controls
  | '--focus-ring' | '--scrollbar-size' | '--scrollbar-thumb' | '--scrollbar-thumb-hover'
  | '--slider-track' | '--slider-thumb' | '--switch-off' | '--switch-knob'
  // motion
  | '--ease' | '--t'

/** Known tokens are autocompleted; any other custom property (`--my-thing`) is allowed too. */
export type ThemeTokens = Partial<Record<TokenName, string>> & { [k: `--${string}`]: string }

export interface ThemeFonts {
  /** Body / UI text. */
  ui?: FontKey
  /** Page titles, headings, big fullscreen titles. */
  display?: FontKey
  /** Code, tokens, timestamps where monospace is wanted. */
  mono?: FontKey
}

export interface ThemePreset {
  /** Unique, kebab-case. Used in `data-theme`, URLs (`?theme=<id>`) and settings. */
  id: string
  name: string
  /** One sentence for the gallery card. */
  description: string
  /** Dark or light (sets `color-scheme`, `data-mode` and the slot it fills for "System"). */
  mode: 'dark' | 'light'
  /**
   * CSS custom properties applied under `:root[data-theme="<id>"]`. Anything not given falls
   * back to the base tokens in src/app.css (the Foxfire dark look), so a light theme must set
   * at least the colour tokens.
   */
  tokens: ThemeTokens
  /** Font keys from src/lib/themes/fonts.ts. Loaded lazily only when the theme is applied. */
  fonts?: ThemeFonts
  /**
   * Accent behaviour. 'user' (default): the Settings accent applies (Auto = from the cover art,
   * falling back to this theme's `--accent-rgb`). 'fixed': always use the theme's `--accent-rgb`.
   */
  accent?: 'user' | 'fixed'
  /**
   * Extra CSS for deeper overhauls. Every rule MUST be scoped under `:root[data-theme="<id>"]`;
   * write `{root}` and it is replaced with exactly that selector. Injected into a dedicated
   * <style> element only while the theme is active.
   */
  extraCss?: string
  /** Colours for the gallery preview card (no CSS parsing needed). */
  preview: { bg: string; surface: string; text: string; accent: string }
  /** Optional sort key in the gallery (lower first); ties sort by name. */
  order?: number
  /** Free-form tags shown on the card, e.g. ['retro', 'high contrast']. */
  tags?: string[]
}

/** Identity helper that gives full type-checking/autocomplete for a preset file. */
export function defineTheme(t: ThemePreset): ThemePreset {
  return t
}
