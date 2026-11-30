import { convertFileSrc } from '@tauri-apps/api/core'
import { isTauri } from '../api'
import { hash } from './format'

export function coverSrc(path: string | null | undefined): string | null {
  if (!path) return null
  if (/^(https?:|data:|blob:)/.test(path)) return path
  return isTauri ? convertFileSrc(path) : null
}

const TINTS = [
  'color-mix(in srgb, var(--accent) 9%, var(--bg-3))',
  'color-mix(in srgb, var(--text) 8%, var(--bg-3))',
  'color-mix(in srgb, var(--accent) 16%, var(--bg-2))',
]

/** Calm, theme-tinted flat fill for a missing cover (valid for background and background-image). */
export function gradientFor(seed: string): string {
  const c = TINTS[hash(seed || '?') % TINTS.length]
  return `linear-gradient(${c}, ${c})`
}

/** A muted theme-tinted colour for a seed (no rainbow hues). */
export function hueColor(seed: string): string {
  return TINTS[hash(seed || '?') % TINTS.length]
}

/** The app's default accent (ember, same as `--accent-rgb` in app.css), as "r g b". */
export const DEFAULT_ACCENT_RGB = '242 106 40'

/** Insert with a size cap (oldest entries go first) so a long session over a big library cannot grow the cache forever. */
function capSet<V>(m: Map<string, V>, k: string, v: V, max = 300) {
  m.set(k, v)
  if (m.size > max) m.delete(m.keys().next().value as string)
}

const accentCache = new Map<string, string>()

/**
 * Extract a vibrant dominant colour (as "r g b") from an image URL.
 * Resolves null when there is no image or it cannot be read (callers then keep the theme accent).
 */
export async function extractAccent(url: string | null): Promise<string | null> {
  const fb = () => null
  if (!url) return fb()
  const cached = accentCache.get(url)
  if (cached) return cached
  try {
    const img = new Image()
    img.crossOrigin = 'anonymous'
    img.src = url
    await img.decode()
    const c = document.createElement('canvas')
    c.width = c.height = 24
    const ctx = c.getContext('2d', { willReadFrequently: true })!
    ctx.drawImage(img, 0, 0, 24, 24)
    const d = ctx.getImageData(0, 0, 24, 24).data
    let best = 0
    let bestRgb: [number, number, number] = [242, 106, 40]
    for (let i = 0; i < d.length; i += 4) {
      const [r, g, b] = [d[i], d[i + 1], d[i + 2]]
      const max = Math.max(r, g, b)
      const min = Math.min(r, g, b)
      const sat = max === 0 ? 0 : (max - min) / max
      const light = (max + min) / 510
      const score = sat * (1 - Math.abs(light - 0.55) * 1.2)
      if (score > best) { best = score; bestRgb = [r, g, b] }
    }
    // normalize lightness for contrast
    const [h, s, l] = rgbToHsl(...bestRgb)
    const out = hslToRgb(h, Math.max(0.55, s), Math.min(0.66, Math.max(0.5, l))).join(' ')
    capSet(accentCache, url, out)
    return out
  } catch {
    return fb()
  }
}

export function hexToRgb(hex: string): string | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) return null
  const n = parseInt(m[1], 16)
  return `${(n >> 16) & 255} ${(n >> 8) & 255} ${n & 255}`
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255; g /= 255; b /= 255
  const max = Math.max(r, g, b), min = Math.min(r, g, b)
  let h = 0, s = 0
  const l = (max + min) / 2
  if (max !== min) {
    const d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0)
    else if (max === g) h = (b - r) / d + 2
    else h = (r - g) / d + 4
    h /= 6
  }
  return [h, s, l]
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const f = (p: number, q: number, t: number) => {
    if (t < 0) t += 1
    if (t > 1) t -= 1
    if (t < 1 / 6) return p + (q - p) * 6 * t
    if (t < 1 / 2) return q
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6
    return p
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s
  const p = 2 * l - q
  return [Math.round(f(p, q, h + 1 / 3) * 255), Math.round(f(p, q, h) * 255), Math.round(f(p, q, h - 1 / 3) * 255)]
}

const paletteCache = new Map<string, string[]>()

/**
 * Up to `n` distinct, reasonably vibrant colours from an image, as CSS `rgb(r g b)` strings,
 * most prominent first. Resolves [] when the image cannot be read.
 */
export async function extractPalette(url: string | null, n = 5): Promise<string[]> {
  if (!url) return []
  const key = url + '|' + n
  const cached = paletteCache.get(key)
  if (cached) return cached
  try {
    const img = new Image()
    img.crossOrigin = 'anonymous'
    img.src = url
    await img.decode()
    const S = 32
    const c = document.createElement('canvas')
    c.width = c.height = S
    const ctx = c.getContext('2d', { willReadFrequently: true })!
    ctx.drawImage(img, 0, 0, S, S)
    const d = ctx.getImageData(0, 0, S, S).data
    // bucket by hue (12) x lightness (3); weight by saturation so greys rarely win
    const buckets = new Map<number, { w: number; r: number; g: number; b: number }>()
    for (let i = 0; i < d.length; i += 4) {
      const [h, s, l] = rgbToHsl(d[i], d[i + 1], d[i + 2])
      if (l < 0.08 || l > 0.95) continue
      const k = Math.floor(h * 12) * 3 + Math.min(2, Math.floor(l * 3))
      const w = 0.15 + s
      const bk = buckets.get(k) ?? { w: 0, r: 0, g: 0, b: 0 }
      bk.w += w; bk.r += d[i] * w; bk.g += d[i + 1] * w; bk.b += d[i + 2] * w
      buckets.set(k, bk)
    }
    const out = [...buckets.values()].sort((a, b) => b.w - a.w).slice(0, n).map((bk) => {
      const [h, s, l] = rgbToHsl(bk.r / bk.w, bk.g / bk.w, bk.b / bk.w)
      const [r, g, b] = hslToRgb(h, Math.max(0.45, s), Math.min(0.7, Math.max(0.42, l)))
      return `rgb(${r} ${g} ${b})`
    })
    capSet(paletteCache, key, out)
    return out
  } catch {
    return []
  }
}
