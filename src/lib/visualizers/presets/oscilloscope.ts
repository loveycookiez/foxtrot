import { defineVisualizer } from '../types'
import { alphaCache, parseRgb } from '../util'

/**
 * Oscilloscope: a glowing phosphor line. A waveform is synthesised from the spectrum: each
 * group of bands drives one travelling sine (bass = long slow swells, treble = fine ripple),
 * summed, soft-clipped and tapered at the ends. Phases keep moving, so it reads like a live
 * waveform; when nothing plays it relaxes into a quiet, slowly breathing sine.
 */

const TAU = Math.PI * 2
const K = 22 // components
const MAXP = 360 // max points across the line

export default defineVisualizer({
  id: 'oscilloscope',
  name: 'Oscilloscope',
  description: 'A smooth glowing waveform synthesised from the spectrum, with drifting phase.',
  placement: 'strip',
  order: 14,
  create() {
    const trace = alphaCache()
    const glowA = alphaCache()
    const grid = alphaCache()
    const second = alphaCache()
    const ys = new Float32Array(MAXP + 1)
    const ys2 = new Float32Array(MAXP + 1)
    const amp = new Float32Array(K)
    const freq = new Float32Array(K) // radians across the full width
    const speed = new Float32Array(K)
    const phase = new Float32Array(K)
    const phase2 = new Float32Array(K)
    for (let k = 0; k < K; k++) {
      freq[k] = TAU * (0.9 + k * 0.62 + (k % 3) * 0.13)
      speed[k] = (k % 2 ? -1 : 1) * (0.7 + k * 0.33)
      phase[k] = k * 1.7
      phase2[k] = k * 2.3 + 1
    }
    let lineGrad: CanvasGradient | null = null
    let gv = -1
    let gw = -1
    let dark = true
    let textRgb: [number, number, number] = [243, 243, 248]
    let idle = 1

    function fill(out: Float32Array, ph: Float32Array, n: number, taper: number) {
      for (let i = 0; i <= n; i++) {
        const x = i / n
        let s = 0
        for (let k = 0; k < K; k++) s += amp[k] * Math.sin(freq[k] * x + ph[k])
        const v = s * 0.55
        const clipped = (v / (1 + Math.abs(v))) * 1.7
        const env = Math.pow(Math.sin(Math.PI * x), taper)
        out[i] = Math.max(-1, Math.min(1, clipped)) * env
      }
    }

    return {
      render(f, g, W, H) {
        const cy = H / 2
        const small = f.mini || H < 40
        const dt = f.dt / 1000
        const calm = f.reducedMotion
        if (!lineGrad || f.colors.version !== gv || W !== gw) {
          gv = f.colors.version
          gw = W
          const c = f.colors
          lineGrad = g.createLinearGradient(0, 0, W, 0)
          lineGrad.addColorStop(0, trace(c.accent2Rgb, 0))
          lineGrad.addColorStop(0.12, trace(c.accent2Rgb, 0.9))
          lineGrad.addColorStop(0.5, trace(c.accentRgb, 1))
          lineGrad.addColorStop(0.88, trace(c.accent2Rgb, 0.9))
          lineGrad.addColorStop(1, trace(c.accent2Rgb, 0))
          const bg = parseRgb(c.bg)
          dark = bg ? 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2] < 128 : true
          textRgb = parseRgb(c.text) ?? [243, 243, 248]
        }

        // amplitudes from band groups (skipping the nearly-empty top bands), tilted so highs stay fine
        idle += ((f.playing ? 0 : 1) - idle) * Math.min(1, dt * 2.5)
        for (let k = 0; k < K; k++) {
          let s = 0
          const a = Math.floor((k / K) * 58)
          const b = Math.max(a + 1, Math.floor(((k + 1) / K) * 58))
          for (let i = a; i < b; i++) s += f.bands[i]
          s /= b - a
          const tilt = 1 / (1 + k * 0.1)
          const idleAmp = k === 0 ? 0.32 : k === 1 ? 0.12 : 0
          const breathe = calm ? 1 : 0.75 + 0.25 * Math.sin(f.time * 0.9 + k)
          const target = s * tilt * 1.5 + idle * idleAmp * breathe
          amp[k] += (target - amp[k]) * Math.min(1, dt * 18)
          const sp = speed[k] * (0.25 + f.energy * 1.5 + idle * 0.15) * (calm ? 0.2 : 1)
          phase[k] += sp * dt
          phase2[k] += sp * dt * 0.8 + (calm ? 0 : dt * 0.4)
        }

        const n = Math.max(24, Math.min(MAXP, Math.round(W / (small ? 5 : 3))))
        const swing = (H / 2) * (small ? 0.85 : 0.72)
        fill(ys, phase, n, 0.7)
        if (!small) fill(ys2, phase2, n, 1)

        g.save()
        g.lineJoin = 'round'
        g.lineCap = 'round'

        if (!small) {
          // graticule
          g.fillStyle = grid(textRgb, dark ? 0.05 : 0.08)
          g.fillRect(0, Math.round(cy), W, 1)
          for (let i = 1; i < 8; i++) g.fillRect(Math.round((W * i) / 8), cy - 3, 1, 6)
          // ghost trace, offset in phase, palette colour
          g.globalCompositeOperation = dark ? 'lighter' : 'source-over'
          g.strokeStyle = second(f.colors.paletteRgb[2] ?? f.colors.accent2Rgb, 0.28)
          g.lineWidth = 1.2
          g.beginPath()
          for (let i = 0; i <= n; i++) {
            const x = (i / n) * W
            const y = cy + ys2[i] * swing * 0.7
            if (i === 0) g.moveTo(x, y)
            else g.lineTo(x, y)
          }
          g.stroke()
        }

        // main trace: one path stroked wide-dim to thin-bright for a phosphor glow
        g.globalCompositeOperation = dark ? 'lighter' : 'source-over'
        g.beginPath()
        for (let i = 0; i <= n; i++) {
          const x = (i / n) * W
          const y = cy - ys[i] * swing
          if (i === 0) g.moveTo(x, y)
          else g.lineTo(x, y)
        }
        const boost = 1 + (calm ? 0 : f.beatPulse * 0.6)
        const base = small ? 1 : Math.max(1.5, Math.min(3, H / 60))
        if (!small) {
          g.strokeStyle = glowA(f.colors.accentRgb, dark ? 0.09 : 0.06)
          g.lineWidth = base * 9 * boost
          g.stroke()
          g.strokeStyle = glowA(f.colors.accentRgb, dark ? 0.16 : 0.1)
          g.lineWidth = base * 4.5 * boost
          g.stroke()
        }
        g.strokeStyle = lineGrad!
        g.lineWidth = base * (small ? 1 : 1.3)
        g.stroke()
        g.restore()
      },
    }
  },
})
