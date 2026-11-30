import { defineVisualizer } from '../types'
import { bandAt, alphaCache, parseRgb } from '../util'

/**
 * Aurora: layered translucent curtains drifting across the stage. Each ribbon's height follows
 * the spectrum (bass swells in the middle, treble at the edges), blended additively so the
 * overlaps glow. At rest the ribbons keep a slow, low sway.
 */

const R = 4 // ribbons
const N = 44 // points per ribbon edge

export default defineVisualizer({
  id: 'aurora',
  name: 'Aurora',
  description: 'Flowing translucent ribbons whose height follows the bands.',
  placement: 'backdrop',
  order: 40,
  create() {
    const env = new Float32Array(R * N)
    const top = new Float32Array(N)
    const bot = new Float32Array(N)
    const cols = [alphaCache(), alphaCache(), alphaCache(), alphaCache()]
    const grads: (CanvasGradient | null)[] = [null, null, null, null]
    let gv = -1
    let gh = -1
    let glow = 0
    let light = false

    return {
      render(f, g, W, H) {
        if (f.colors.version !== gv || H !== gh) {
          gv = f.colors.version
          gh = H
          const b = parseRgb(f.colors.bg)
          light = !!b && 0.299 * b[0] + 0.587 * b[1] + 0.114 * b[2] > 150
          for (let r = 0; r < R; r++) {
            const pal = f.colors.paletteRgb
            const rgb = pal[r % pal.length] ?? f.colors.accentRgb
            const gr = g.createLinearGradient(0, H * 0.05, 0, H)
            gr.addColorStop(0, cols[r](rgb, 0))
            gr.addColorStop(0.3, cols[r](rgb, 0.5))
            gr.addColorStop(0.65, cols[r](rgb, 0.16))
            gr.addColorStop(1, cols[r](rgb, 0))
            grads[r] = gr
          }
        }
        const t = f.reducedMotion ? 0 : f.time
        const k = Math.min(1, f.dt * 0.012)
        glow += (f.energy - glow) * k
        const sway = f.playing ? 1 : 0.6
        const prev = g.globalCompositeOperation
        g.globalCompositeOperation = light ? 'source-over' : 'lighter'
        for (let r = 0; r < R; r++) {
          const base = H * (0.66 - r * 0.075)
          const amp = H * (0.42 - r * 0.04)
          const thick = H * (0.2 + r * 0.04)
          const fr = 1.1 + r * 0.45
          const sp = 0.35 + r * 0.13
          for (let i = 0; i < N; i++) {
            const x = i / (N - 1)
            const u = Math.min(1, Math.pow(1 - Math.abs(2 * x - 1), 1.2) * 0.8 + r * 0.07)
            const target = f.playing ? bandAt(f.bands, u) : 0.06 + 0.04 * Math.sin(t * 0.5 + x * 5 + r)
            env[r * N + i] += (target - env[r * N + i]) * k
            const e = env[r * N + i]
            const wave =
              Math.sin(x * Math.PI * 2 * fr + t * sp + r * 2.1) * H * 0.045 * sway +
              Math.sin(x * Math.PI * 2 * fr * 2.3 - t * sp * 1.4) * H * 0.018
            const y = base + wave - e * amp
            top[i] = y
            bot[i] = y + thick * (0.7 + e * 0.9)
          }
          g.fillStyle = grads[r]!
          g.beginPath()
          g.moveTo(0, top[0])
          for (let i = 1; i < N; i++) g.lineTo((i / (N - 1)) * W, top[i])
          for (let i = N - 1; i >= 0; i--) g.lineTo((i / (N - 1)) * W, bot[i])
          g.closePath()
          g.globalAlpha = 0.55 + Math.min(0.45, glow * 0.8 + f.beatPulse * 0.2)
          g.fill()
        }
        g.globalAlpha = 1
        g.globalCompositeOperation = prev
      },
    }
  },
})
