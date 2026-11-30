import { defineVisualizer } from '../types'
import { bandAt, alphaCache } from '../util'

/**
 * Blob: a liquid outline around the cover. Each point on the rim is a spring pulled outwards by
 * the band at that angle (mirrored, slowly rotating) plus a little organic wobble, so it jiggles
 * and settles like a drop of water. Three satellite droplets orbit it and follow the treble.
 */

const N = 72
const TAU = Math.PI * 2

export default defineVisualizer({
  id: 'blob',
  name: 'Blob',
  description: 'An organic liquid blob deformed by the bands, with a gradient fill.',
  placement: 'ring',
  order: 42,
  create() {
    const rad = new Float32Array(N).fill(1)
    const vel = new Float32Array(N)
    const px = new Float32Array(N)
    const py = new Float32Array(N)
    const fillC = alphaCache()
    const strokeC = alphaCache()
    const dropC = alphaCache()
    let grad: CanvasGradient | null = null
    let gv = -1
    let gw = -1
    let gh = -1

    return {
      render(f, g, W, H) {
        const cx = W / 2
        const cy = H / 2
        const half = Math.min(W, H) / 2
        const base = half * 0.66
        const amp = (half * 0.95 - base) / base
        if (!grad || f.colors.version !== gv || W !== gw || H !== gh) {
          gv = f.colors.version
          gw = W
          gh = H
          grad = g.createRadialGradient(cx, cy, base * 0.4, cx, cy, half)
          grad.addColorStop(0, fillC(f.colors.accentRgb, 0.16))
          grad.addColorStop(0.65, fillC(f.colors.accentRgb, 0.4))
          grad.addColorStop(1, fillC(f.colors.accent2Rgb, 0.55))
        }
        const t = f.reducedMotion ? 0 : f.time
        const dt = Math.min(0.05, f.dt / 1000)
        const rot = t * 0.12
        const wob = f.playing ? 1 : 0.7
        const half2 = N / 2
        for (let i = 0; i < N; i++) {
          const th = (i / N) * TAU
          const m = (i <= half2 ? i : N - i) / half2
          const b = f.playing ? bandAt(f.bands, m * 0.9) : 0
          const noise =
            (Math.sin(th * 3 + t * 0.9) * 0.04 + Math.sin(th * 5 - t * 0.6) * 0.025 + Math.sin(th * 2 + t * 0.4) * 0.05) * wob
          const tgt = 1 + noise + b * amp * 0.9 + f.beatPulse * 0.04
          const a = (tgt - rad[i]) * 170 - vel[i] * 13
          vel[i] += a * dt
          rad[i] += vel[i] * dt
        }
        for (let i = 0; i < N; i++) {
          const r = (rad[(i + N - 1) % N] + rad[i] * 2 + rad[(i + 1) % N]) * 0.25 * base
          const th = (i / N) * TAU + rot
          px[i] = cx + Math.cos(th) * r
          py[i] = cy + Math.sin(th) * r
        }
        g.beginPath()
        g.moveTo((px[N - 1] + px[0]) / 2, (py[N - 1] + py[0]) / 2)
        for (let i = 0; i < N; i++) {
          const j = (i + 1) % N
          g.quadraticCurveTo(px[i], py[i], (px[i] + px[j]) / 2, (py[i] + py[j]) / 2)
        }
        g.closePath()
        g.fillStyle = grad
        g.fill()
        g.lineJoin = 'round'
        g.strokeStyle = strokeC(f.colors.accentRgb, 0.18)
        g.lineWidth = 8
        g.stroke()
        g.strokeStyle = strokeC(f.colors.accentRgb, 0.9)
        g.lineWidth = 2
        g.stroke()

        // satellite droplets
        g.fillStyle = dropC(f.colors.accent2Rgb, 0.8)
        for (let k = 0; k < 3; k++) {
          const a = t * (0.35 + k * 0.17) + k * 2.1
          const d = base * (1.1 + f.bass * 0.2 + 0.05 * Math.sin(t * 0.8 + k * 3))
          const rr = Math.max(2, half * 0.035 * (1 + f.treble * 2.5 + f.beatPulse * 0.4) * (1 - k * 0.15))
          g.beginPath()
          g.arc(cx + Math.cos(a) * d, cy + Math.sin(a) * d, rr, 0, TAU)
          g.fill()
        }
      },
    }
  },
})
