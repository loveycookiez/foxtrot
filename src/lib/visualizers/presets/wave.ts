import { defineVisualizer } from '../types'
import { sample, alphaCache } from '../util'

const N = 48

export default defineVisualizer({
  id: 'wave',
  name: 'Wave',
  description: 'A smooth filled spectrum curve.',
  placement: 'strip',
  order: 1,
  create() {
    const col = alphaCache()
    const xs = new Float32Array(N)
    const ys = new Float32Array(N)
    let grad: CanvasGradient | null = null
    let gv = -1
    let gh = -1
    const curve = (g: CanvasRenderingContext2D) => {
      for (let j = 1; j < N; j++) g.quadraticCurveTo(xs[j - 1], ys[j - 1], (xs[j - 1] + xs[j]) / 2, (ys[j - 1] + ys[j]) / 2)
    }
    return {
      render(f, g, W, H) {
        for (let j = 0; j < N; j++) {
          const v = Math.pow(sample(f.bands, j, N), 0.85)
          xs[j] = (j / (N - 1)) * W
          ys[j] = H - 3 - v * (H - 10)
        }
        if (!grad || f.colors.version !== gv || H !== gh) {
          gv = f.colors.version
          gh = H
          grad = g.createLinearGradient(0, 0, 0, H)
          grad.addColorStop(0, col(f.colors.accentRgb, 0.85)); grad.addColorStop(1, col(f.colors.accentRgb, 0.05))
        }
        g.beginPath()
        g.moveTo(0, H)
        g.lineTo(xs[0], ys[0])
        curve(g)
        g.lineTo(W, ys[N - 1])
        g.lineTo(W, H)
        g.closePath()
        g.fillStyle = grad
        g.fill()
        g.lineWidth = 2.5
        g.strokeStyle = f.colors.accent
        g.lineJoin = 'round'
        g.beginPath()
        g.moveTo(xs[0], ys[0])
        curve(g)
        g.stroke()
      },
    }
  },
})
