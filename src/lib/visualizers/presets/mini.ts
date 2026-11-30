import { defineVisualizer } from '../types'
import { sample, roundRect } from '../util'

/** The tiny bars next to the title in the player bar (`<Visualizer mini />`). */
export default defineVisualizer({
  id: 'mini',
  name: 'Mini bars',
  description: 'Six tiny bouncing bars for small slots.',
  hidden: true,
  order: 999,
  create() {
    return {
      render(f, g, W, H) {
        const n = 6
        const gap = 2
        const bw = (W - gap * (n - 1)) / n
        g.fillStyle = f.colors.accent
        for (let j = 0; j < n; j++) {
          const v = sample(f.bands, j, n, 40)
          const h = Math.max(2, Math.min(1, v * 1.25) * (H - 1))
          roundRect(g, j * (bw + gap), H - h, bw, h, bw / 2)
          g.fill()
        }
      },
    }
  },
})
