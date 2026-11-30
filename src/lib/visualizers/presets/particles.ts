import { defineVisualizer } from '../types'
import { alphaCache, parseRgb } from '../util'

/**
 * Particles: a drifting field of glowing motes. Bass pushes them outward from the centre,
 * treble makes them twinkle, every kick fires a radial burst. Fixed pool (struct of arrays),
 * so nothing is allocated while drawing. When idle it settles into slow floating dust.
 */

const TAU = Math.PI * 2
const POOL = 260
const BURST = 36
const MAX_COLS = 6

export default defineVisualizer({
  id: 'particles',
  name: 'Particles',
  description: 'A particle field that surges with the bass and bursts on every beat.',
  placement: 'backdrop',
  order: 12,
  create() {
    const cols: ReturnType<typeof alphaCache>[] = []
    for (let i = 0; i < MAX_COLS; i++) cols.push(alphaCache())

    const px = new Float32Array(POOL)
    const py = new Float32Array(POOL)
    const vx = new Float32Array(POOL)
    const vy = new Float32Array(POOL)
    const life = new Float32Array(POOL) // 1 -> 0, <= 0 means free
    const decay = new Float32Array(POOL) // life lost per second
    const size = new Float32Array(POOL)
    const tw = new Float32Array(POOL) // twinkle phase
    const ci = new Uint8Array(POOL)
    let cursor = 0
    let spawnAcc = 0
    let dark = true
    let gv = -1

    const rnd = Math.random

    function spawn(n: number, x: number, y: number, ax: number, ay: number, speed: number) {
      px[n] = x
      py[n] = y
      vx[n] = ax * speed
      vy[n] = ay * speed
      life[n] = 1
      decay[n] = 0.18 + rnd() * 0.32
      size[n] = 0.8 + rnd() * rnd() * 3.4
      tw[n] = rnd() * TAU
    }

    return {
      render(f, g, W, H) {
        const dt = Math.min(0.064, f.dt / 1000)
        const pal = f.colors.paletteRgb
        const nCols = Math.max(1, Math.min(MAX_COLS, pal.length))
        const calm = f.reducedMotion
        const scale = Math.max(0.5, Math.min(W, H) / 400)
        const cx = W / 2
        const cy = H / 2
        if (f.colors.version !== gv) {
          gv = f.colors.version
          const bg = parseRgb(f.colors.bg)
          dark = bg ? 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2] < 128 : true
        }

        // ---- spawning: ambient dust always, more with energy, bursts on beats
        const rate = (f.playing ? 14 + f.energy * 120 + f.treble * 60 : 6) * (f.mini ? 0.5 : 1) * (calm ? 0.4 : 1)
        spawnAcc += rate * dt
        while (spawnAcc >= 1) {
          spawnAcc -= 1
          const n = cursor
          if (life[n] > 0.25) { spawnAcc = 0; break } // pool saturated: never pop live particles
          cursor = (cursor + 1) % POOL
          const a = rnd() * TAU
          const rr = Math.sqrt(rnd())
          spawn(n, cx + Math.cos(a) * rr * W * 0.5, cy + Math.sin(a) * rr * H * 0.5, Math.cos(a), Math.sin(a), (6 + rnd() * 14) * scale)
          ci[n] = (rnd() * nCols) | 0
          decay[n] *= 0.6
        }
        if (f.beat && !calm) {
          const power = 70 + f.bass * 260
          for (let i = 0; i < BURST; i++) {
            const n = cursor
            cursor = (cursor + 1) % POOL
            const a = (i / BURST) * TAU + rnd() * 0.4
            spawn(n, cx, cy, Math.cos(a), Math.sin(a), power * (0.45 + rnd() * 0.7) * scale)
            ci[n] = (i + ((rnd() * 2) | 0)) % nCols
            size[n] *= 1.2
          }
        }

        // ---- integrate
        const push = (f.bass * 90 + f.beatPulse * (calm ? 0 : 140)) * scale
        const drag = Math.pow(0.42, dt)
        const sway = calm ? 0 : Math.sin(f.time * 0.4) * 6 * scale
        const reach = Math.max(1, W * 0.6)
        for (let i = 0; i < POOL; i++) {
          if (life[i] <= 0) continue
          life[i] -= decay[i] * dt
          if (life[i] <= 0) {
            life[i] = 0
            continue
          }
          const dx = px[i] - cx
          const dy = py[i] - cy
          const d = Math.sqrt(dx * dx + dy * dy) + 1
          const k = push * dt * 0.5 * (1 - Math.min(1, d / reach))
          vx[i] = vx[i] * drag + (dx / d) * k + sway * dt
          vy[i] = vy[i] * drag + (dy / d) * k - 3 * scale * dt
          px[i] += vx[i] * dt
          py[i] += vy[i] * dt
          if (px[i] < -20 || px[i] > W + 20 || py[i] < -20 || py[i] > H + 20) life[i] = 0
        }

        // ---- draw
        g.save()
        if (dark) g.globalCompositeOperation = 'lighter'
        const twAmp = 0.25 + f.treble * 0.75
        const sizeMul = (0.8 + f.energy * 0.8) * (f.mini ? 0.7 : 1) * Math.min(1.6, scale)
        for (let i = 0; i < POOL; i++) {
          const l = life[i]
          if (l <= 0) continue
          const fade = l < 0.3 ? l / 0.3 : l > 0.9 ? (1 - l) * 10 : 1
          const flick = calm ? 1 : 1 - twAmp * 0.5 * (0.5 + 0.5 * Math.sin(f.time * 6 + tw[i]))
          const a = fade * flick * (dark ? 0.85 : 0.6)
          const c = ci[i] % nCols
          const rgb = pal[c] ?? f.colors.accentRgb
          const s = size[i] * sizeMul
          g.fillStyle = cols[c](rgb, a)
          g.beginPath()
          g.arc(px[i], py[i], s, 0, TAU)
          g.fill()
          if (s > 2.2) {
            g.fillStyle = cols[c](rgb, a * 0.18)
            g.beginPath()
            g.arc(px[i], py[i], s * 3, 0, TAU)
            g.fill()
          }
        }
        g.restore()
      },
    }
  },
})
