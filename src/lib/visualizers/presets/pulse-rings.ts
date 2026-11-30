import { defineVisualizer, type VizFrame } from '../types'
import { sample, alphaCache, parseRgb } from '../util'

/**
 * Pulse rings: around the cover art, concentric tracks of radial band segments (bass on the
 * inner track, treble on the outer) slowly counter-rotate like a dial, while every kick sends a
 * ring rippling outward. A soft halo breathes with the bass.
 */

const TAU = Math.PI * 2
const POOL = 12
const MAX_TRACKS = 4

export default defineVisualizer({
  id: 'pulse-rings',
  name: 'Pulse rings',
  description: 'Concentric band tracks around the cover with rings that ripple out on every beat.',
  placement: 'ring',
  order: 11,
  create() {
    const trackCols = [alphaCache(), alphaCache(), alphaCache(), alphaCache()]
    const ringCol = alphaCache()
    const guideCol = alphaCache()

    // beat ring pool (struct of arrays, never reallocated)
    const rR = new Float32Array(POOL) // radius as a fraction 0..1 of the free space
    const rLife = new Float32Array(POOL) // 1 → 0
    const rSpeed = new Float32Array(POOL)
    const rCol = new Uint8Array(POOL)
    let next = 0
    let colorTurn = 0
    // per-track slow rotation
    const rot = new Float32Array(MAX_TRACKS)

    let halo: CanvasGradient | null = null
    let gv = -1, gw = -1, gh = -1
    let dark = true
    let textRgb: [number, number, number] = [243, 243, 248]

    function rebuild(g: CanvasRenderingContext2D, f: VizFrame, W: number, H: number, cx: number, cy: number, r0: number, half: number) {
      gv = f.colors.version; gw = W; gh = H
      const bg = parseRgb(f.colors.bg)
      dark = bg ? 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2] < 128 : true
      textRgb = parseRgb(f.colors.text) ?? [243, 243, 248]
      const a = f.colors.accentRgb
      halo = g.createRadialGradient(cx, cy, r0 * 0.9, cx, cy, half)
      halo.addColorStop(0, ringCol(a, 0.55))
      halo.addColorStop(0.35, ringCol(a, 0.16))
      halo.addColorStop(1, ringCol(a, 0))
    }

    return {
      render(f, g, W, H) {
        const cx = W / 2
        const cy = H / 2
        const half = Math.min(W, H) / 2
        // the views place the cover in the middle 62.5% of the square (inset: -30%)
        const r0 = half * 0.64
        const space = half - r0 - 2
        if (space < 4) return
        if (!halo || f.colors.version !== gv || W !== gw || H !== gh) rebuild(g, f, W, H, cx, cy, r0, half)
        const pal = f.colors.paletteRgb
        const dt = f.dt / 1000
        const calm = f.reducedMotion

        g.save()

        // ---- halo breathing with the bass
        const haloAmt = calm ? 0.25 + f.bass * 0.35 : 0.2 + f.bass * 0.45 + f.beatPulse * 0.35
        g.globalAlpha = Math.min(1, haloAmt)
        g.fillStyle = halo!
        g.beginPath()
        g.arc(cx, cy, half, 0, TAU)
        g.arc(cx, cy, r0 * 0.9, 0, TAU, true)
        g.fill()
        g.globalAlpha = 1

        // ---- concentric radial-band tracks
        const tracks = Math.max(1, Math.min(MAX_TRACKS, Math.floor(space / 9)))
        const inner = r0 + Math.max(3, space * 0.08)
        const outer = half - Math.max(2, space * 0.12)
        const pitch = (outer - inner) / tracks
        const thick = pitch * 0.72
        const bandsPer = Math.floor(60 / tracks)
        const comp = dark ? 'lighter' : 'source-over'
        for (let k = 0; k < tracks; k++) {
          // more segments on outer tracks so they keep a similar arc length
          const segs = Math.max(12, Math.min(64, Math.round(((inner + pitch * k) * TAU) / Math.max(6, thick * 1.6)) & ~1))
          const halfSegs = segs / 2
          const base = inner + pitch * k
          if (!calm) rot[k] += dt * (k % 2 === 0 ? 0.05 : -0.035) * (0.4 + f.energy * 1.6)
          const step = TAU / segs
          const gapA = Math.min(step * 0.3, 2.5 / base)
          const rgb = pal[k % Math.max(1, pal.length)] ?? f.colors.accentRgb
          // faint guide ring
          g.strokeStyle = guideCol(textRgb, dark ? 0.06 : 0.1)
          g.lineWidth = 1
          g.beginPath()
          g.arc(cx, cy, base, 0, TAU)
          g.stroke()
          // segments: one filled path per track, mirrored left/right (lowest band at the bottom)
          g.beginPath()
          for (let s = 0; s < segs; s++) {
            const m = s < halfSegs ? s : segs - 1 - s
            const v = Math.pow(sample(f.bands, m, halfSegs, bandsPer) * 0.35 + sample(f.bands, m, halfSegs, bandsPer) * 0 + sampleRange(f.bands, k * bandsPer, bandsPer, m, halfSegs) * 0.65, 0.9)
            const len = 1.2 + v * thick
            const a0 = Math.PI / 2 + s * step + rot[k] + gapA / 2
            const a1 = a0 + step - gapA
            g.moveTo(cx + Math.cos(a0) * base, cy + Math.sin(a0) * base)
            g.arc(cx, cy, base + len, a0, a1)
            g.arc(cx, cy, base, a1, a0, true)
            g.closePath()
          }
          g.globalCompositeOperation = comp
          g.fillStyle = trackCols[k](rgb, 0.55 + Math.min(0.45, f.energy * 0.8))
          g.fill()
          g.globalCompositeOperation = 'source-over'
        }

        // ---- beat rings
        if (f.beat && !calm) {
          rR[next] = 0
          rLife[next] = 1
          rSpeed[next] = 0.55 + f.bass * 0.9
          rCol[next] = colorTurn++ % Math.max(1, pal.length)
          next = (next + 1) % POOL
        }
        g.globalCompositeOperation = comp
        for (let i = 0; i < POOL; i++) {
          if (rLife[i] <= 0) continue
          rR[i] += dt * rSpeed[i] * (1.15 - rR[i] * 0.6)
          rLife[i] -= dt * 1.1
          if (rLife[i] <= 0 || rR[i] >= 1) { rLife[i] = 0; continue }
          const r = r0 + rR[i] * (half - r0)
          const e = rLife[i] * (1 - rR[i])
          g.strokeStyle = ringCol(pal[rCol[i]] ?? f.colors.accentRgb, Math.min(1, e * 1.2))
          g.lineWidth = Math.max(0.8, (1 - rR[i]) * Math.max(2, space * 0.09))
          g.beginPath()
          g.arc(cx, cy, r, 0, TAU)
          g.stroke()
        }
        g.globalCompositeOperation = 'source-over'

        // ---- crisp rim hugging the cover, brightening with energy
        g.strokeStyle = ringCol(f.colors.accentRgb, 0.35 + Math.min(0.6, f.energy + (calm ? 0 : f.beatPulse * 0.4)))
        g.lineWidth = Math.max(1, space * 0.035)
        g.beginPath()
        g.arc(cx, cy, r0 + 1, 0, TAU)
        g.stroke()

        g.restore()
      },
    }
  },
})

/** Average of `arr[start .. start+len)` split into `n` slots, slot `j`. Allocation-free. */
function sampleRange(arr: Float32Array, start: number, len: number, j: number, n: number): number {
  const a = start + Math.floor((j / n) * len)
  const b = Math.max(a + 1, start + Math.floor(((j + 1) / n) * len))
  let s = 0
  for (let i = a; i < b; i++) s += arr[i] ?? 0
  return s / (b - a)
}
