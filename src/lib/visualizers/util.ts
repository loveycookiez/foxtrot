/**
 * Allocation-free drawing helpers for visualizer presets.
 */
import type { RGB } from './types'

/** Average of the bands that fall into slot `j` of `n` (over the first `span` bands). */
export function sample(arr: Float32Array, j: number, n: number, span = arr.length): number {
  const a = Math.floor((j / n) * span)
  const b = Math.max(a + 1, Math.floor(((j + 1) / n) * span))
  let s = 0
  for (let i = a; i < b; i++) s += arr[i]
  return s / (b - a)
}

/** Linear interpolation of the band curve at a fractional position 0..1. */
export function bandAt(arr: Float32Array, x: number): number {
  const f = Math.max(0, Math.min(1, x)) * (arr.length - 1)
  const i = Math.floor(f)
  const t = f - i
  return arr[i] + ((arr[Math.min(arr.length - 1, i + 1)] ?? 0) - arr[i]) * t
}

/** Adds a rounded-rectangle sub-path (call fill/stroke yourself). */
export function roundRect(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  r = Math.max(0, Math.min(r, w / 2, h / 2))
  g.beginPath()
  g.moveTo(x + r, y)
  g.arcTo(x + w, y, x + w, y + h, r)
  g.arcTo(x + w, y + h, x, y + h, r)
  g.arcTo(x, y + h, x, y, r)
  g.arcTo(x, y, x + w, y, r)
  g.closePath()
}

/**
 * Cached `rgba()` strings: `const a = alphaCache(); a(rgb, 0.5)`. Alpha is quantised to 1/100,
 * and the cache resets when the colour changes, so steady-state frames allocate nothing.
 */
export function alphaCache() {
  let r = -1, g = -1, b = -1
  let cache: string[] = []
  return (rgb: RGB, alpha: number): string => {
    if (rgb[0] !== r || rgb[1] !== g || rgb[2] !== b) { r = rgb[0]; g = rgb[1]; b = rgb[2]; cache = [] }
    const q = Math.max(0, Math.min(100, Math.round(alpha * 100)))
    return (cache[q] ??= `rgba(${r},${g},${b},${q / 100})`)
  }
}

/** Parse "r g b", "rgb(r g b)", "rgb(r, g, b)" or "#rrggbb" into numbers; null if unparseable. */
export function parseRgb(s: string): [number, number, number] | null {
  const t = s.trim()
  const hex = /^#([0-9a-f]{6})$/i.exec(t)
  if (hex) { const n = parseInt(hex[1], 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255] }
  const m = t.replace(/^rgba?\(|\)$/g, '').split(/[\s,/]+/).filter(Boolean).slice(0, 3).map(Number)
  return m.length === 3 && m.every((x) => Number.isFinite(x)) ? [m[0], m[1], m[2]] : null
}

/** Rotate the hue of an RGB colour by `deg` degrees. */
export function shiftHue(rgb: RGB, deg: number): [number, number, number] {
  const [r, g, b] = rgb.map((x) => x / 255)
  const max = Math.max(r, g, b), min = Math.min(r, g, b)
  const l = (max + min) / 2
  let h = 0, s = 0
  if (max !== min) {
    const d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4
    h /= 6
  }
  h = (((h + deg / 360) % 1) + 1) % 1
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
