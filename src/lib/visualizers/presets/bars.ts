import { defineVisualizer } from '../types'
import { sample, roundRect, alphaCache } from '../util'

export default defineVisualizer({
  id: 'bars',
  name: 'Bars',
  description: 'Mirrored rounded bars with falling peak caps.',
  placement: 'strip',
  order: 0,
  create() {
    const col = alphaCache()
    let grad: CanvasGradient | null = null
    let gv = -1
    let gh = -1
    return {
      render(f, g, W, H) {
        const gap = Math.max(3, W / 160)
        const n = Math.max(8, Math.min(f.bands.length, Math.floor(W / (gap + 9))))
        const bw = (W - gap * (n - 1)) / n
        const mid = H / 2
        const max = mid - 4
        if (!grad || f.colors.version !== gv || H !== gh) {
          gv = f.colors.version
          gh = H
          const rgb = f.colors.accentRgb
          grad = g.createLinearGradient(0, 0, 0, H)
          grad.addColorStop(0, col(rgb, 0.95)); grad.addColorStop(0.5, col(rgb, 0.55)); grad.addColorStop(1, col(rgb, 0.95))
        }
        for (let j = 0; j < n; j++) {
          const v = Math.pow(sample(f.bands, j, n), 0.9)
          const h = Math.max(2, v * max)
          const x = j * (bw + gap)
          g.fillStyle = grad
          roundRect(g, x, mid - h, bw, h * 2, bw / 2)
          g.fill()
          const pk = Math.min(max, sample(f.peaks, j, n) * max + 5)
          if (pk > h + 3) {
            g.fillStyle = col(f.colors.accentRgb, 0.9)
            roundRect(g, x, mid - pk - 2, bw, 3, 1.5); g.fill()
            roundRect(g, x, mid + pk - 1, bw, 3, 1.5); g.fill()
          }
        }
      },
    }
  },
})
