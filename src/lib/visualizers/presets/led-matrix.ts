import { defineVisualizer } from '../types'
import { sample, alphaCache, parseRgb } from '../util'

/**
 * LED matrix: a retro dot-matrix display. Columns light bottom-up in three zones (accent,
 * companion, hot), a bright dot holds each column's peak for a moment before dropping, and
 * unlit dots stay faintly visible like real hardware. Paused, a comet scans the bottom row.
 */

const MAX_COLS = 64

export default defineVisualizer({
  id: 'led-matrix',
  name: 'LED matrix',
  description: 'Dot-matrix LED columns with peak hold, like retro hardware.',
  placement: 'strip',
  order: 44,
  create() {
    const lvl = new Float32Array(MAX_COLS)
    const hold = new Float32Array(MAX_COLS)
    const holdT = new Float32Array(MAX_COLS)
    const offC = alphaCache()
    const loC = alphaCache()
    const midC = alphaCache()
    const hiC = alphaCache()
    const pkC = alphaCache()
    let textRgb: [number, number, number] = [240, 240, 240]
    let gv = -1

    return {
      render(f, g, W, H) {
        const cell0 = f.mini ? 4 : Math.max(5, Math.min(18, H / 14))
        const cell = Math.max(cell0, W / MAX_COLS)
        const rows = Math.max(2, Math.floor(H / cell))
        const cols = Math.max(1, Math.min(MAX_COLS, Math.floor(W / cell)))
        const ox = (W - cols * cell) / 2
        const oy = H - rows * cell
        const d = Math.max(1.5, cell * 0.74)
        const pad = (cell - d) / 2
        if (f.colors.version !== gv) {
          gv = f.colors.version
          textRgb = parseRgb(f.colors.text) ?? textRgb
        }

        const dtS = f.dt / 1000
        const scan = !f.playing && !f.reducedMotion ? (f.time * 16) % cols : -1
        const zMid = Math.floor(rows * 0.6)
        const zHot = Math.floor(rows * 0.85)
        for (let j = 0; j < cols; j++) {
          let v = f.playing ? sample(f.bands, j, cols) * rows * 1.02 : 0
          if (scan >= 0) {
            let dd = scan - j
            if (dd < 0) dd += cols
            v = Math.max(v, 1 + 2.5 * Math.max(0, 1 - dd / 7))
          } else if (!f.playing) {
            v = 1
          }
          lvl[j] = v
          if (v >= hold[j]) {
            hold[j] = v
            holdT[j] = 0.45
          } else if (holdT[j] > 0) {
            holdT[j] -= dtS
          } else {
            hold[j] = Math.max(v, hold[j] - rows * 0.9 * dtS)
          }
        }

        // unlit dots, one path
        g.fillStyle = offC(textRgb, 0.07)
        g.beginPath()
        for (let j = 0; j < cols; j++) {
          const n = Math.round(lvl[j])
          const x = ox + j * cell + pad
          for (let r = n; r < rows; r++) g.rect(x, oy + (rows - 1 - r) * cell + pad, d, d)
        }
        g.fill()

        // lit dots by zone
        for (let z = 0; z < 3; z++) {
          const r0 = z === 0 ? 0 : z === 1 ? zMid : zHot
          const r1 = z === 0 ? zMid : z === 1 ? zHot : rows
          g.fillStyle = z === 0 ? loC(f.colors.accentRgb, 0.95) : z === 1 ? midC(f.colors.accent2Rgb, 0.95) : hiC(f.colors.paletteRgb[2] ?? f.colors.accent2Rgb, 1)
          g.beginPath()
          for (let j = 0; j < cols; j++) {
            const n = Math.min(r1, Math.round(lvl[j]))
            const x = ox + j * cell + pad
            for (let r = r0; r < n; r++) g.rect(x, oy + (rows - 1 - r) * cell + pad, d, d)
          }
          g.fill()
        }

        // peak-hold dots
        g.fillStyle = pkC(textRgb, 0.95)
        g.beginPath()
        for (let j = 0; j < cols; j++) {
          const p = Math.min(rows - 1, Math.round(hold[j]))
          if (p > Math.round(lvl[j]) && p > 0) g.rect(ox + j * cell + pad, oy + (rows - 1 - p) * cell + pad, d, d)
        }
        g.fill()
      },
    }
  },
})
