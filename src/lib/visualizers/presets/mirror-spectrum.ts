import { defineVisualizer, type VizFrame } from '../types'
import { sample, alphaCache, parseRgb } from '../util'

/**
 * Mirror spectrum: bars grow out from the centre (bass in the middle, treble towards both
 * edges) over a glowing horizon line, with a soft glossy sheen and a fading reflection below.
 */

const MAX_HALF = 64

export default defineVisualizer({
  id: 'mirror-spectrum',
  name: 'Mirror spectrum',
  description: 'Symmetric bars from the centre over a glowing horizon, with a fading reflection.',
  placement: 'strip',
  order: 10,
  create() {
    const col = alphaCache()
    const capCol = alphaCache()
    const glowCol = alphaCache()
    const vals = new Float32Array(MAX_HALF)
    const pks = new Float32Array(MAX_HALF)
    const raw = new Float32Array(MAX_HALF)

    let barGrad: CanvasGradient | null = null
    let sheen: CanvasGradient | null = null
    let fade: CanvasGradient | null = null
    let horizon: CanvasGradient | null = null
    let glow: CanvasGradient | null = null
    let gv = -1, gw = -1, gh = -1
    let dark = true
    let textRgb: [number, number, number] = [243, 243, 248]
    let idleT = 0

    function rebuild(g: CanvasRenderingContext2D, f: VizFrame, W: number, H: number, yb: number) {
      gv = f.colors.version; gw = W; gh = H
      const c = f.colors
      const a = c.accentRgb
      const b = c.accent2Rgb
      const edge = c.paletteRgb[3] ?? c.paletteRgb[2] ?? b
      textRgb = parseRgb(c.text) ?? [243, 243, 248]
      const bg = parseRgb(c.bg)
      dark = bg ? 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2] < 128 : true

      barGrad = g.createLinearGradient(0, 0, W, 0)
      barGrad.addColorStop(0, col(edge, 0.9))
      barGrad.addColorStop(0.24, col(b, 0.95))
      barGrad.addColorStop(0.5, col(a, 1))
      barGrad.addColorStop(0.76, col(b, 0.95))
      barGrad.addColorStop(1, col(edge, 0.9))

      sheen = g.createLinearGradient(0, 0, 0, yb)
      sheen.addColorStop(0, 'rgba(255,255,255,0.28)')
      sheen.addColorStop(0.55, 'rgba(255,255,255,0.06)')
      sheen.addColorStop(1, 'rgba(0,0,0,0.12)')

      fade = g.createLinearGradient(0, yb, 0, H)
      fade.addColorStop(0, 'rgba(0,0,0,0.25)')
      fade.addColorStop(1, 'rgba(0,0,0,1)')

      horizon = g.createLinearGradient(0, 0, W, 0)
      horizon.addColorStop(0, col(b, 0))
      horizon.addColorStop(0.3, col(b, 0.5))
      horizon.addColorStop(0.5, col(a, 1))
      horizon.addColorStop(0.7, col(b, 0.5))
      horizon.addColorStop(1, col(b, 0))

      const r = Math.max(W, 1) * 0.5
      glow = g.createRadialGradient(0, 0, 0, 0, 0, r)
      glow.addColorStop(0, glowCol(a, 0.55))
      glow.addColorStop(0.35, glowCol(a, 0.18))
      glow.addColorStop(1, glowCol(a, 0))
    }

    /** Adds bars (rounded on the far end) to the current path. Top-growing from `yb`. */
    function barPath(g: CanvasRenderingContext2D, n: number, cx: number, yb: number, bw: number, gap: number, max: number) {
      const r = Math.min(bw / 2, 4)
      for (let j = 0; j < n; j++) {
        const h = Math.max(1.5, vals[j] * max)
        const off = gap / 2 + j * (bw + gap)
        const rr = Math.min(r, h / 2)
        // right bar then its mirror on the left
        for (let s = 0; s < 2; s++) {
          const x = s === 0 ? cx + off : cx - off - bw
          const top = yb - h
          g.moveTo(x, yb)
          g.lineTo(x, top + rr)
          g.arcTo(x, top, x + rr, top, rr)
          g.lineTo(x + bw - rr, top)
          g.arcTo(x + bw, top, x + bw, top + rr, rr)
          g.lineTo(x + bw, yb)
          g.closePath()
        }
      }
    }

    function render(f: VizFrame, g: CanvasRenderingContext2D, W: number, H: number) {
      const small = f.mini || H < 36
      const yb = small ? H - 1 : Math.round(H * 0.66)
      const max = yb - (small ? 1 : 3)
      const cx = W / 2
      const gap = small ? 1 : Math.max(2, Math.min(5, W / 360))
      const target = small ? 3 : W > 900 ? 10 : 7
      const n = Math.max(3, Math.min(MAX_HALF, Math.floor(cx / (target + gap))))
      const bw = Math.max(1, (cx - gap / 2 - gap * (n - 1)) / n)
      if (!barGrad || f.colors.version !== gv || W !== gw || H !== gh) rebuild(g, f, W, H, yb)

      // values: bands sampled per bar (skipping the near-empty very top bands), lightly smoothed
      for (let j = 0; j < n; j++) {
        raw[j] = Math.pow(sample(f.bands, j, n, 58), 0.85)
        pks[j] = sample(f.peaks, j, n, 58)
      }
      // gentle breathing when idle so the frame is never dead flat
      idleT = f.playing ? Math.max(0, idleT - f.dt / 600) : Math.min(1, idleT + f.dt / 900)
      const breathe = f.reducedMotion ? 0.5 : 0.5 + 0.5 * Math.sin(f.time * 1.3)
      for (let j = 0; j < n; j++) {
        const l = raw[j > 0 ? j - 1 : 0], r = raw[j < n - 1 ? j + 1 : j]
        const idle = idleT * 0.05 * (1 - j / n) * (0.6 + 0.4 * breathe)
        vals[j] = Math.max(raw[j] * 0.7 + (l + r) * 0.15, idle)
      }

      g.save()
      const lighter = dark ? 'lighter' : 'source-over'

      // ---- bars
      g.beginPath()
      barPath(g, n, cx, yb, bw, gap, max)
      g.fillStyle = barGrad!
      g.fill()

      // ---- peak caps (one path)
      if (!small) {
        g.beginPath()
        let any = false
        for (let j = 0; j < n; j++) {
          const h = vals[j] * max
          const pk = Math.min(max, pks[j] * max + 4)
          if (pk < h + 3) continue
          any = true
          const off = gap / 2 + j * (bw + gap)
          g.rect(cx + off, yb - pk - 2, bw, 2)
          g.rect(cx - off - bw, yb - pk - 2, bw, 2)
        }
        if (any) { g.fillStyle = capCol(textRgb, 0.75); g.fill() }

        // glossy sheen on the bars only
        g.globalCompositeOperation = 'source-atop'
        g.fillStyle = sheen!
        g.fillRect(0, 0, W, yb)
        g.globalCompositeOperation = 'source-over'

        // ---- reflection
        g.globalAlpha = dark ? 0.32 : 0.22
        g.setTransform(f.dpr, 0, 0, -f.dpr * 0.7, 0, (yb + 2) * f.dpr)
        g.translate(0, -yb)
        g.beginPath()
        barPath(g, n, cx, yb, bw, gap, max)
        g.fillStyle = barGrad!
        g.fill()
        g.setTransform(f.dpr, 0, 0, f.dpr, 0, 0)
        g.globalAlpha = 1
        g.globalCompositeOperation = 'destination-out'
        g.fillStyle = fade!
        g.fillRect(0, yb + 1, W, H - yb)
        g.globalCompositeOperation = 'source-over'

        // ---- beat glow, slid in behind the bars, centred on the horizon
        if (!small && glow) {
          const amt = f.reducedMotion ? f.bass * 0.35 : Math.min(1, f.bass * 0.35 + f.beatPulse * 0.55)
          if (amt > 0.01) {
            g.globalCompositeOperation = 'destination-over'
            g.globalAlpha = amt
            g.setTransform(f.dpr, 0, 0, f.dpr * Math.max(0.25, (H / W) * 1.6), cx * f.dpr, yb * f.dpr)
            g.fillStyle = glow
            g.fillRect(-W / 2, -W / 2, W, W)
            g.setTransform(f.dpr, 0, 0, f.dpr, 0, 0)
            g.globalAlpha = 1
            g.globalCompositeOperation = 'source-over'
          }
        }

        // ---- horizon line
        g.globalCompositeOperation = lighter
        g.globalAlpha = 0.45 + Math.min(0.55, f.energy * 1.4 + (f.reducedMotion ? 0 : f.beatPulse * 0.3))
        g.fillStyle = horizon!
        g.fillRect(0, yb, W, 1.5)
      }
      g.restore()
    }

    return { render }
  },
})
