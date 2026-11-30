/**
 * Applies the active theme preset to the document: `data-theme` / `data-mode` on <html>, the
 * preset's tokens + font stacks + extraCss in one managed <style>, lazy font loading, a short
 * cross-fade, and the accent colour (user choice, auto-from-cover, or theme-fixed).
 * Works the same in the main, mini and overlay windows (each calls `startThemeManager()`).
 */
import { settings } from '../stores/settings.svelte'
import { layout } from '../stores/layout.svelte'
import { playerStore } from '../stores/player.svelte'
import { coverSrc, extractAccent, extractPalette, hexToRgb } from '../util/cover'
import { themes, getTheme, themeOrDefault } from './registry'
import { FONTS, loadFont } from './fonts'
import type { ThemePreset } from './types'

const STYLE_ID = 'foxtrot-theme'

function cssFor(t: ThemePreset): string {
  const sel = `:root[data-theme="${t.id}"]`
  const vars: string[] = []
  for (const [k, v] of Object.entries(t.tokens)) if (k.startsWith('--') && typeof v === 'string') vars.push(`  ${k}: ${v};`)
  if (t.fonts?.ui) vars.push(`  --font-ui: ${FONTS[t.fonts.ui]?.stack};`)
  if (t.fonts?.display) vars.push(`  --font-display: ${FONTS[t.fonts.display]?.stack};`)
  if (t.fonts?.mono) vars.push(`  --font-mono: ${FONTS[t.fonts.mono]?.stack};`)
  vars.push(`  color-scheme: ${t.mode};`)
  const extra = t.extraCss ? '\n' + t.extraCss.split('{root}').join(sel) : ''
  return `${sel} {\n${vars.join('\n')}\n}${extra}`
}

class ThemeManager {
  /** OS preference (prefers-color-scheme: dark). */
  systemDark = $state(true)
  /** Temporary override (gallery hover preview, or ?theme= in the browser mock). */
  previewId = $state<string | null>(null)
  /** Colours extracted from the current cover (empty when none); used by visualizers. */
  palette = $state<string[]>([])
  /** The accent currently in effect, as an "r g b" triplet (same as --accent-rgb). */
  accentRgb = $state('242 106 40')

  readonly all = themes

  /** 'dark' | 'light' after resolving settings.theme === 'system'. */
  get mode(): 'dark' | 'light' {
    const th = settings.value.theme
    return th === 'system' ? (this.systemDark ? 'dark' : 'light') : th === 'light' ? 'light' : 'dark'
  }
  get darkId() { return themeOrDefault(layout.d.themeDark, 'dark').id }
  get lightId() { return themeOrDefault(layout.d.themeLight, 'light').id }
  /** The preset currently on screen. */
  get active(): ThemePreset {
    const p = getTheme(this.previewId)
    if (p) return p
    return this.mode === 'dark' ? themeOrDefault(layout.d.themeDark, 'dark') : themeOrDefault(layout.d.themeLight, 'light')
  }

  /**
   * Make `id` the active theme: it becomes the preset for its mode, and settings.theme switches
   * to that mode (unless it is "system", where the pairing slot is updated instead).
   */
  apply(id: string) {
    const t = getTheme(id)
    if (!t) return false
    layout.set(t.mode === 'dark' ? { themeDark: t.id } : { themeLight: t.id })
    if (settings.value.theme !== 'system' && settings.value.theme !== t.mode) settings.update({ theme: t.mode })
    return true
  }
  /** Set the preset used for one mode without switching modes (System pairing). */
  setPair(mode: 'dark' | 'light', id: string) {
    const t = getTheme(id)
    if (!t || t.mode !== mode) return
    layout.set(mode === 'dark' ? { themeDark: id } : { themeLight: id })
  }
  preview(id: string | null) { this.previewId = id }
}

export const themeManager = new ThemeManager()

/** Call once from a root component's script (it registers effects). */
export function startThemeManager() {
  const root = document.documentElement
  let style = document.getElementById(STYLE_ID) as HTMLStyleElement | null
  if (!style) {
    style = document.createElement('style')
    style.id = STYLE_ID
    document.head.appendChild(style)
  }
  const mq = window.matchMedia('(prefers-color-scheme: dark)')
  themeManager.systemDark = mq.matches
  const onMq = (e: MediaQueryListEvent) => (themeManager.systemDark = e.matches)
  mq.addEventListener('change', onMq)

  let lastId = ''
  let fadeTimer: ReturnType<typeof setTimeout> | undefined
  $effect(() => {
    const t = themeManager.active
    if (t.id === lastId) return
    const first = !lastId
    lastId = t.id
    for (const k of Object.values(t.fonts ?? {})) if (k) void loadFont(k)
    if (!first && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      root.classList.add('theme-switching')
      clearTimeout(fadeTimer)
      fadeTimer = setTimeout(() => root.classList.remove('theme-switching'), 450)
    }
    style!.textContent = cssFor(t)
    root.dataset.theme = t.id
    root.dataset.mode = t.mode
  })

  // density + content width come from the layout but are applied as root tokens here, so the
  // mini and overlay windows get them too
  $effect(() => {
    root.dataset.density = layout.compact ? 'compact' : 'comfortable'
    root.style.setProperty('--cover-scale', String(layout.d.coverScale))
    root.style.setProperty('--page-max', layout.d.contentMaxWidth > 0 ? layout.d.contentMaxWidth + 'px' : 'none')
    root.style.setProperty('--page-ml', layout.d.contentAlign === 'start' ? '0' : 'auto')
    const v = layout.d.playerBarVariant
    if (v === 'compact') root.style.setProperty('--player-h', '64px')
    else root.style.removeProperty('--player-h')
    root.style.setProperty('--toast-bottom', layout.d.playerBarPos === 'top' ? '20px' : v === 'floating' ? 'calc(var(--player-h) + 40px)' : 'calc(var(--player-h) + 20px)')
  })

  // accent: user hex > auto (cover) > theme default. Themes with accent 'fixed' always win.
  const setAccent = (rgb: string | null) => {
    if (rgb) {
      root.style.setProperty('--accent-rgb', rgb)
      // keep label text readable on a user/cover accent (the theme's --on-accent assumes its own accent)
      const [r, g, b] = rgb.split(" ").map(Number)
      const lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255
      root.style.setProperty('--on-accent', lum > 0.55 ? '#0b0b12' : '#ffffff')
    } else {
      root.style.removeProperty('--accent-rgb')
      root.style.removeProperty('--on-accent')
    }
    themeManager.accentRgb = rgb ?? (getComputedStyle(root).getPropertyValue('--accent-rgb').trim() || '242 106 40')
  }
  // a $derived compares by value: player state events (same cover) no longer re-run the extraction effects
  const cover = $derived(coverSrc(playerStore.current?.coverPath))
  $effect(() => {
    const t = themeManager.active
    const acc = settings.value.accentColor
    const url = cover
    let cancelled = false
    if (t.accent === 'fixed') { setAccent(null); return }
    if (acc && acc !== 'auto') { setAccent(hexToRgb(acc)); return }
    void extractAccent(url).then((rgb) => { if (!cancelled) setAccent(rgb) })
    return () => { cancelled = true }
  })

  $effect(() => {
    const url = cover
    let cancelled = false
    void extractPalette(url, 5).then((p) => { if (!cancelled) themeManager.palette = p })
    return () => { cancelled = true }
  })

  $effect(() => () => { mq.removeEventListener('change', onMq); clearTimeout(fadeTimer) })
}
