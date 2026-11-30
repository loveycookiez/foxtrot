<script lang="ts">
  import { onMount } from 'svelte'
  import type { createGoals } from './state.svelte'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'

  let { goals }: { goals: ReturnType<typeof createGoals> } = $props()

  interface P { x: number; y: number; vx: number; vy: number; r: number; vr: number; w: number; h: number; c: string; life: number }

  let canvas = $state<HTMLCanvasElement>()
  let parts: P[] = []
  let raf = 0
  let last = 0
  let seen = 0
  const reduced = prefersReducedMotion()
  const COLORS = ['#ff6b6b', '#ffd166', '#06d6a0', '#4cc9f0', '#c77dff', '#ff9f1c']

  function size() {
    if (!canvas) return 1
    const dpr = Math.min(2, window.devicePixelRatio || 1)
    canvas.width = Math.round(window.innerWidth * dpr)
    canvas.height = Math.round(window.innerHeight * dpr)
    return dpr
  }

  function spawn() {
    const W = window.innerWidth
    const H = window.innerHeight
    for (let side = 0; side < 2; side++) {
      const fromLeft = side === 0
      for (let i = 0; i < 70; i++) {
        const a = (fromLeft ? -60 : -120) * Math.PI / 180 + (Math.random() - 0.5) * 0.9
        const sp = 700 + Math.random() * 700
        parts.push({
          x: fromLeft ? W * 0.12 : W * 0.88, y: H * 0.9,
          vx: Math.cos(a) * sp, vy: Math.sin(a) * sp,
          r: Math.random() * 6.28, vr: (Math.random() - 0.5) * 12,
          w: 6 + Math.random() * 6, h: 3 + Math.random() * 5,
          c: COLORS[(Math.random() * COLORS.length) | 0], life: 2.4 + Math.random() * 1.2,
        })
      }
    }
    if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame) }
  }

  function frame(t: number) {
    raf = 0
    const cv = canvas
    const g = cv?.getContext('2d')
    if (!cv || !g) { parts = []; return }
    const dt = Math.min(0.05, (t - last) / 1000)
    last = t
    const dpr = cv.width / Math.max(1, window.innerWidth)
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    g.clearRect(0, 0, window.innerWidth, window.innerHeight)
    const H = window.innerHeight
    let n = 0
    for (const p of parts) {
      p.life -= dt
      if (p.life <= 0 || p.y > H + 40) continue
      p.vy += 1500 * dt
      p.vx *= 1 - 1.4 * dt
      p.vy *= 1 - 0.6 * dt
      p.x += p.vx * dt
      p.y += p.vy * dt
      p.r += p.vr * dt
      g.save()
      g.translate(p.x, p.y)
      g.rotate(p.r)
      g.globalAlpha = Math.min(1, p.life * 1.5)
      g.fillStyle = p.c
      g.fillRect(-p.w / 2, -p.h / 2, p.w, p.h * Math.abs(Math.cos(p.r * 1.7)) + 1)
      g.restore()
      parts[n++] = p
    }
    parts.length = n
    if (n) raf = requestAnimationFrame(frame)
    else g.clearRect(0, 0, window.innerWidth, window.innerHeight)
  }

  // Burst once per celebration; never when the user prefers reduced motion.
  $effect(() => {
    const b = goals.burst
    if (b === seen) return
    seen = b
    if (reduced || !canvas) return
    size()
    spawn()
  })

  onMount(() => {
    seen = goals.burst
    const onResize = () => { if (parts.length) size() }
    window.addEventListener('resize', onResize)
    return () => {
      window.removeEventListener('resize', onResize)
      cancelAnimationFrame(raf)
      raf = 0
      parts = []
    }
  })
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { position: fixed; inset: 0; width: 100vw; height: 100vh; pointer-events: none; z-index: 1100; }
</style>
