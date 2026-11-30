import { defineVisualizer } from '../types'
import { sample, alphaCache } from '../util'

export default defineVisualizer({
  id: 'radial',
  name: 'Radial',
  description: 'A slowly turning ring of spokes around the cover art.',
  placement: 'ring',
  order: 2,
  create() {
    const col = alphaCache()
    return {
      render(f, g, W, H) {
        const cx = W / 2
        const cy = H / 2
        const half = Math.min(W, H) / 2
        const r0 = half * 0.62
        const reach = half - r0 - 3
        const n = 96
        const spin = f.reducedMotion ? 0 : (f.time * 1000) / 90000
        g.lineCap = 'round'
        g.lineWidth = Math.max(2.5, ((Math.PI * 2 * r0) / n) * 0.5)
        for (let j = 0; j < n; j++) {
          // mirror so the ring is left/right symmetric: bass at the bottom, treble at the top
          const k = j < n / 2 ? j : n - 1 - j
          const v = Math.pow(sample(f.bands, k, n / 2), 0.9)
          const a = (j / n) * Math.PI * 2 + Math.PI / 2 + spin
          const len = 3 + v * reach
          g.strokeStyle = col(f.colors.accentRgb, 0.45 + v * 0.55)
          g.beginPath()
          g.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0)
          g.lineTo(cx + Math.cos(a) * (r0 + len), cy + Math.sin(a) * (r0 + len))
          g.stroke()
        }
      },
    }
  },
})
