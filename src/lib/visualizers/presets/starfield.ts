import { defineVisualizer, type VizFrame } from '../types'
import { alphaCache, parseRgb } from '../util'

/**
 * Starfield: warp-speed stars flying out of the centre. Speed follows the energy, streaks
 * lengthen with speed and every kick flashes the core. Calm drifting stars when paused.
 */

const N = 240
const NEAR = 0.3
const MID = 0.62

export default defineVisualizer({
  id: 'starfield',
  name: 'Starfield',
  description: 'Warp-speed stars: speed follows the energy and the core flashes on beats.',
  placement: 'backdrop',
  order: 41,
  create() {
    const sx = new Float32Array(N)
    const sy = new Float32Array(N)
    const sz = new Float32Array(N)
    const farC = alphaCache()
    const midC = alphaCache()
    const nearC = alphaCache()
    const flashC = alphaCache()
    let textRgb: [number, number, number] = [255, 255, 255]
    let spd = 0.05
    let flash: CanvasGradient | null = null
    let gv = -1
    let gw = -1
    let gh = -1

    function spawn(i: number, deep: boolean) {
      const a = Math.random() * Math.PI * 2
      const d = 0.05 + Math.random() * 0.95
      sx[i] = Math.cos(a) * d
      sy[i] = Math.sin(a) * d
      sz[i] = deep ? 0.05 + Math.random() * 0.95 : 0.9 + Math.random() * 0.1
    }
    for (let i = 0; i < N; i++) spawn(i, true)

    function pass(g: CanvasRenderingContext2D, W: number, H: number, lo: number, hi: number, trail: number, lw: number) {
      const cx = W / 2
      const cy = H / 2
      const sc = Math.max(W, H) * 0.25
      g.lineWidth = lw
      g.beginPath()
      for (let i = 0; i < N; i++) {
        const z = sz[i]
        if (z < lo || z >= hi) continue
        const zt = Math.min(1.2, z + trail)
        g.moveTo(cx + (sx[i] / zt) * sc, cy + (sy[i] / zt) * sc)
        g.lineTo(cx + (sx[i] / z) * sc, cy + (sy[i] / z) * sc)
      }
      g.stroke()
    }

    function update(f: VizFrame, W: number, H: number) {
      const target = f.reducedMotion ? 0.02 : f.playing ? 0.12 + f.energy * 1.5 + f.bass * 0.6 + f.beatPulse * 0.7 : 0.05
      spd += (target - spd) * Math.min(1, f.dt * 0.006)
      const step = spd * (f.dt / 1000)
      const sc = Math.max(W, H) * 0.25
      const lim = Math.max(W, H) / 2 + 20
      for (let i = 0; i < N; i++) {
        sz[i] -= step * (0.35 + (1 - sz[i]) * 0.9)
        const z = sz[i]
        if (z <= 0.03) { spawn(i, false); continue }
        const x = (sx[i] / z) * sc
        const y = (sy[i] / z) * sc
        if (x > lim || x < -lim || y > lim || y < -lim) spawn(i, false)
      }
    }

    return {
      render(f, g, W, H) {
        if (f.colors.version !== gv || W !== gw || H !== gh) {
          gv = f.colors.version
          gw = W
          gh = H
          textRgb = parseRgb(f.colors.text) ?? [255, 255, 255]
          const a = f.colors.accentRgb
          flash = g.createRadialGradient(W / 2, H / 2, 0, W / 2, H / 2, Math.max(W, H) * 0.45)
          flash.addColorStop(0, flashC(a, 0.9))
          flash.addColorStop(0.3, flashC(a, 0.25))
          flash.addColorStop(1, flashC(a, 0))
        }
        update(f, W, H)
        const streak = f.reducedMotion ? 0.002 : 0.004 + spd * 0.09
        g.lineCap = 'round'
        g.strokeStyle = farC(textRgb, 0.45)
        pass(g, W, H, MID, 2, streak * 0.5, 1)
        g.strokeStyle = midC(f.colors.accent2Rgb, 0.8)
        pass(g, W, H, NEAR, MID, streak * 0.8, 1.5)
        g.strokeStyle = nearC(textRgb, 0.95)
        pass(g, W, H, 0, NEAR, streak * 1.2, 2.2)
        const glowA = f.reducedMotion ? 0.08 * f.energy : Math.min(1, f.beatPulse * 0.7 + f.bass * 0.25)
        if (glowA > 0.01 && flash) {
          g.globalAlpha = glowA
          g.fillStyle = flash
          g.fillRect(0, 0, W, H)
          g.globalAlpha = 1
        }
      },
    }
  },
})
