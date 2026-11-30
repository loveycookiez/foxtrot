import { defineVisualizer, type VizFrame } from '../types'
import { parseRgb } from '../util'

/**
 * Waterfall: a scrolling spectrogram. Each step writes the 64 bands as one column of an
 * ImageData ring buffer (bass at the bottom), mapped through a palette built from the cover
 * colours, then the ring is blitted (smoothed, in two pieces) so the newest slice is on the right.
 */

const COLS = 320 // time resolution of the ring
const ROWS = 64 // one row per band
const LUT = 256

export default defineVisualizer({
  id: 'waterfall',
  name: 'Waterfall',
  description: 'A scrolling spectrogram: time flows left, bass sits at the bottom, colour is loudness.',
  placement: 'strip',
  order: 13,
  create() {
    const off = document.createElement('canvas')
    off.width = COLS
    off.height = ROWS
    const octx = off.getContext('2d')!
    const img = octx.createImageData(COLS, ROWS)
    const px = new Uint32Array(img.data.buffer)
    const lut = new Uint32Array(LUT)
    let head = 0 // next column to write (= oldest column)
    let acc = 0
    let gv = -1
    let gw = -1
    let dark = true
    let dirty = false
    let fade: CanvasGradient | null = null

    const pack = (r: number, g: number, b: number, a: number) =>
      ((a & 255) << 24) | ((b & 255) << 16) | ((g & 255) << 8) | (r & 255)

    function buildLut(f: VizFrame) {
      const c = f.colors
      const pal = c.paletteRgb
      const a = c.accentRgb
      // stops: dim cool tone -> palette colours -> accent -> near white
      const stops: number[][] = []
      const p0 = pal[pal.length - 1] ?? c.accent2Rgb
      stops.push([p0[0], p0[1], p0[2]])
      for (let i = Math.min(pal.length, 4) - 1; i >= 1; i--) stops.push([pal[i][0], pal[i][1], pal[i][2]])
      stops.push([a[0], a[1], a[2]])
      stops.push([Math.min(255, a[0] + 110), Math.min(255, a[1] + 110), Math.min(255, a[2] + 110)])
      const n = stops.length - 1
      for (let i = 0; i < LUT; i++) {
        const t = i / (LUT - 1)
        const s = Math.min(n - 1, Math.floor(t * n))
        const u = t * n - s
        const A = stops[s]
        const B = stops[s + 1]
        const alpha = Math.min(255, Math.round(Math.pow(t, 0.7) * 300))
        lut[i] = pack(
          Math.round(A[0] + (B[0] - A[0]) * u),
          Math.round(A[1] + (B[1] - A[1]) * u),
          Math.round(A[2] + (B[2] - A[2]) * u),
          alpha,
        )
      }
    }

    function writeColumn(f: VizFrame, gain: number) {
      const x = head
      for (let r = 0; r < ROWS; r++) {
        let b = f.bands[r] ?? 0
        if (!f.playing) {
          // idle: faint slow ripples near the bass so the strip is never empty
          const k = 1 - r / ROWS
          b = Math.max(b, k * k * k * 0.32 * (0.5 + 0.5 * Math.sin(r * 0.5 - (f.reducedMotion ? 0 : f.time * 1.2))))
        }
        const v = Math.min(1, Math.pow(b, 0.8) * gain)
        px[(ROWS - 1 - r) * COLS + x] = lut[(v * (LUT - 1)) | 0]
      }
      head = (head + 1) % COLS
      dirty = true
    }

    return {
      render(f, g, W, H) {
        if (f.colors.version !== gv) {
          gv = f.colors.version
          buildLut(f)
          px.fill(0) // old columns would keep stale colours
          dirty = true
          const m = /(\d+)[\s,]+(\d+)[\s,]+(\d+)/.exec(f.colors.bg)
          dark = m ? 0.2126 * +m[1] + 0.7152 * +m[2] + 0.0722 * +m[3] < 128 : true
        }
        if (!fade || W !== gw) {
          gw = W
          fade = g.createLinearGradient(0, 0, W * 0.18, 0)
          fade.addColorStop(0, 'rgba(0,0,0,1)')
          fade.addColorStop(1, 'rgba(0,0,0,0)')
        }

        // columns per second; slower with reduced motion
        const cps = f.reducedMotion ? 22 : f.mini ? 40 : 56
        acc += (f.dt / 1000) * cps
        const gain = 1 + (f.reducedMotion ? 0 : f.beatPulse * 0.18)
        let n = 0
        while (acc >= 1 && n < 8) {
          acc -= 1
          n++
          writeColumn(f, gain)
        }
        if (acc >= 1) acc = 0
        if (dirty) {
          octx.putImageData(img, 0, 0)
          dirty = false
        }

        g.save()
        g.imageSmoothingEnabled = true
        g.imageSmoothingQuality = 'low'
        // sub-column offset keeps the scroll smooth between column writes
        const cw = W / (COLS - 1) // slight overscan so the right edge is always covered
        const shift = acc * cw
        const left = COLS - head // columns head..end (the older part)
        const wLeft = left * cw
        g.drawImage(off, head, 0, left, ROWS, -shift, 0, wLeft, H)
        if (head > 0) g.drawImage(off, 0, 0, head, ROWS, wLeft - shift, 0, head * cw, H)

        // fade the old edge out, faint frequency guides, bright leading edge
        g.globalCompositeOperation = 'destination-out'
        g.fillStyle = fade
        g.fillRect(0, 0, W * 0.18, H)
        g.globalCompositeOperation = 'source-over'

        if (!f.mini && H > 60) {
          g.fillStyle = dark ? 'rgba(255,255,255,0.05)' : 'rgba(0,0,0,0.07)'
          for (let i = 1; i < 4; i++) g.fillRect(0, Math.round((H * i) / 4), W, 1)
        }
        g.fillStyle = f.colors.accent
        g.globalAlpha = 0.35 + Math.min(0.5, f.energy)
        g.fillRect(W - 1.5, 0, 1.5, H)
        g.restore()
      },
      destroy() {
        off.width = 0
        off.height = 0
      },
    }
  },
})
