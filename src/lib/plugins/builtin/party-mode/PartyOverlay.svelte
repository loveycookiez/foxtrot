<script lang="ts">
  import { X, PartyPopper, Ban } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import type { Rx } from '../shared/rx.svelte'
  import type { PartyView } from '../party-mode'
  import Cover from '../../../components/Cover.svelte'
  import { fmtTime } from '../../../util/format'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'

  let { api, view, upNext, stop, hide }: {
    api: PluginApi
    view: Rx<PartyView>
    upNext: number
    stop: () => void
    hide: () => void
  } = $props()

  const reduced = prefersReducedMotion()
  const track = $derived(api.player.current)
  const queue = $derived(api.player.queue)
  const idx = $derived(api.player.state.queueIndex)
  const next = $derived.by(() => {
    const q = queue
    const i = idx
    if (i === null || i < 0) return []
    return q.slice(i + 1, i + 1 + upNext)
  })
  const progress = $derived(api.player.duration > 0 ? Math.min(1, api.player.position / api.player.duration) : 0)

  // ---- confetti
  let canvas = $state<HTMLCanvasElement>()
  interface P { x: number; y: number; vx: number; vy: number; w: number; h: number; r: number; vr: number; c: string; life: number }
  let parts: P[] = []
  let raf = 0
  let lastT = 0

  function palette(): string[] {
    let rgb = '255 107 53'
    try { rgb = getComputedStyle(document.documentElement).getPropertyValue('--accent-rgb').trim() || rgb } catch { /* ignore */ }
    const base = [`rgb(${rgb.split(/[s,]+/).filter(Boolean).join(" ")})`, "rgb(255 255 255)"]
    for (const h of [330, 50, 190, 140, 270]) base.push(`hsl(${h} 85% 62%)`)
    return base
  }

  function burst() {
    if (reduced || !canvas) return
    const W = canvas.width, H = canvas.height
    const cols = palette()
    const n = 110
    for (let i = 0; i < n; i++) {
      const fromLeft = i % 2 === 0
      const ang = (fromLeft ? -Math.PI / 3 : (-2 * Math.PI) / 3) + (Math.random() - 0.5) * 0.9
      const sp = (900 + Math.random() * 900) * (H / 900)
      parts.push({
        x: fromLeft ? W * 0.04 : W * 0.96, y: H * 0.92,
        vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp,
        w: 6 + Math.random() * 7, h: 3 + Math.random() * 5,
        r: Math.random() * 6.28, vr: (Math.random() - 0.5) * 14,
        c: cols[(Math.random() * cols.length) | 0], life: 1,
      })
    }
    if (!raf) { lastT = performance.now(); raf = requestAnimationFrame(frame) }
  }

  function frame(t: number) {
    raf = 0
    const cv = canvas
    const g = cv?.getContext('2d')
    if (!cv || !g) { parts = []; return }
    const dt = Math.min(0.05, (t - lastT) / 1000)
    lastT = t
    g.clearRect(0, 0, cv.width, cv.height)
    const grav = 1500 * (cv.height / 900)
    let keep = 0
    for (let i = 0; i < parts.length; i++) {
      const p = parts[i]
      p.vy += grav * dt
      p.vx *= 1 - 1.4 * dt
      p.vy *= 1 - 0.6 * dt
      p.x += p.vx * dt; p.y += p.vy * dt; p.r += p.vr * dt
      p.life -= dt * 0.38
      if (p.life <= 0 || p.y > cv.height + 30) continue
      g.save()
      g.globalAlpha = Math.min(1, p.life * 1.6)
      g.translate(p.x, p.y); g.rotate(p.r)
      g.fillStyle = p.c
      g.fillRect(-p.w / 2, -p.h / 2, p.w, p.h * Math.abs(Math.cos(p.r * 1.7)) + 1)
      g.restore()
      parts[keep++] = p
    }
    parts.length = keep
    if (parts.length) raf = requestAnimationFrame(frame)
    else g.clearRect(0, 0, cv.width, cv.height)
  }

  let lastBurst = -1
  $effect(() => {
    const b = view.value.burst
    if (lastBurst < 0) { lastBurst = b; return }
    if (b !== lastBurst) { lastBurst = b; burst() }
  })

  function size() {
    if (!canvas) return
    canvas.width = window.innerWidth
    canvas.height = window.innerHeight
  }
  $effect(() => {
    if (!canvas) return
    size()
    window.addEventListener('resize', size)
    return () => { window.removeEventListener('resize', size); if (raf) cancelAnimationFrame(raf); raf = 0; parts = [] }
  })

  $effect(() => {
    if (!view.value.big) return
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); hide() } }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  })
</script>

{#if view.value.on}
  {#if !reduced}<canvas class="confetti" bind:this={canvas} aria-hidden="true"></canvas>{/if}

  {#if view.value.big}
    <div class="party" role="dialog" aria-label="Party mode">
      <div class="glow" aria-hidden="true"></div>
      <header>
        <span class="tag"><PartyPopper size={16} /> Party mode</span>
        <span class="lock"><Ban size={13} /> Skip back locked</span>
        <span class="sp"></span>
        <button class="x" onclick={hide} title="Close the big-screen view (Esc)" aria-label="Close"><X size={20} /></button>
        <button class="x end" onclick={stop} title="End party mode">End party</button>
      </header>

      <main>
        {#key track?.id}
          <section class="now" class:still={reduced}>
            <div class="art"><Cover path={track?.coverPath ?? null} title={track?.title ?? ''} fill radius={22} /></div>
            <div class="meta">
              <div class="label">Now playing</div>
              <h1>{track?.title ?? 'Nothing playing'}</h1>
              <h2>{track?.artist ?? ''}</h2>
              {#if track?.album}<p class="alb">{track.album}</p>{/if}
              <div class="prog"><i style:width="{progress * 100}%"></i></div>
              <div class="times"><span>{fmtTime(api.player.position)}</span><span>{fmtTime(api.player.duration)}</span></div>
            </div>
          </section>
        {/key}

        <aside>
          <div class="label">Up next</div>
          {#if next.length}
            <ol>
              {#each next as t, i (t.id + ':' + i)}
                <li style:--i={i}>
                  <span class="n">{i + 1}</span>
                  <Cover path={t.coverPath} title={t.title} size={52} radius={10} />
                  <div class="tx"><b>{t.title}</b><span>{t.artist}</span></div>
                </li>
              {/each}
            </ol>
          {:else}
            <p class="empty">The queue is empty. Add songs and keep the party going.</p>
          {/if}
        </aside>
      </main>
    </div>
  {/if}
{/if}

<style>
  .confetti { position: fixed; inset: 0; width: 100vw; height: 100vh; z-index: 1100; pointer-events: none; }
  .party { position: fixed; inset: var(--titlebar-h, 0px) 0 0 0; z-index: 850; display: flex; flex-direction: column; padding: clamp(18px, 3vw, 44px); background: var(--bg); color: var(--text); overflow: hidden; animation: fade 320ms var(--ease, ease) both; }
  .glow { position: absolute; inset: -20%; background: radial-gradient(40% 40% at 25% 35%, rgb(var(--accent-rgb) / 0.34), transparent 70%), radial-gradient(35% 35% at 80% 75%, rgb(var(--accent-rgb) / 0.2), transparent 70%); will-change: transform; animation: drift 14s ease-in-out infinite alternate; pointer-events: none; }
  header { position: relative; display: flex; align-items: center; gap: 12px; }
  .tag { display: inline-flex; align-items: center; gap: 7px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; font-size: 13px; color: var(--accent); }
  .lock { display: inline-flex; align-items: center; gap: 5px; font-size: 12px; color: var(--text-3); padding: 3px 9px; border-radius: var(--radius-pill); background: var(--surface); }
  .sp { flex: 1; }
  .x { height: 36px; min-width: 36px; padding: 0 10px; display: inline-grid; place-items: center; border-radius: var(--radius-pill); background: var(--surface-2); color: var(--text); border: 0; cursor: pointer; font-weight: 600; font-size: 13px; }
  .x:hover { background: var(--hover); }
  .x.end { color: var(--danger); }
  main { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(280px, 0.75fr); gap: clamp(20px, 4vw, 64px); align-items: center; }
  .now { display: flex; align-items: center; gap: clamp(20px, 3vw, 48px); min-width: 0; animation: rise 520ms var(--ease, ease) both; }
  .now.still { animation: none; }
  .art { flex: none; width: clamp(180px, 30vw, 460px); filter: drop-shadow(0 24px 60px rgb(0 0 0 / 0.45)); }
  .meta { min-width: 0; flex: 1; }
  .label { font-size: 12px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; color: var(--text-3); margin-bottom: 10px; }
  h1 { margin: 0; font-family: var(--font-display); font-weight: var(--display-weight, 750); font-size: clamp(28px, 4.6vw, 76px); line-height: 1.05; letter-spacing: var(--display-tracking, -0.02em); overflow-wrap: anywhere; }
  h2 { margin: 10px 0 0; font-size: clamp(18px, 2.2vw, 34px); font-weight: 600; color: var(--accent); }
  .alb { margin: 6px 0 0; color: var(--text-2); font-size: clamp(14px, 1.3vw, 20px); }
  .prog { margin-top: clamp(18px, 3vh, 36px); height: 6px; border-radius: 6px; background: var(--surface-2); overflow: hidden; max-width: 560px; }
  .prog i { display: block; height: 100%; background: var(--accent); border-radius: 6px; }
  .times { display: flex; justify-content: space-between; max-width: 560px; margin-top: 6px; font-size: 13px; color: var(--text-3); font-variant-numeric: tabular-nums; }
  aside { min-width: 0; padding: clamp(14px, 2vw, 26px); border-radius: var(--radius-xl); background: var(--panel); border: var(--border-w, 1px) solid var(--border); backdrop-filter: blur(var(--blur, 24px)); }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
  li { display: flex; align-items: center; gap: 12px; min-width: 0; animation: slide 420ms var(--ease, ease) both; animation-delay: calc(var(--i) * 60ms); }
  .n { width: 18px; text-align: center; color: var(--text-3); font-weight: 700; font-variant-numeric: tabular-nums; }
  .tx { display: flex; flex-direction: column; min-width: 0; }
  .tx b { font-size: clamp(14px, 1.4vw, 20px); font-weight: 650; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tx span { color: var(--text-2); font-size: clamp(12px, 1.1vw, 15px); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { color: var(--text-3); margin: 0; }
  @keyframes fade { from { opacity: 0; } }
  @keyframes rise { from { opacity: 0; transform: translateY(18px) scale(0.985); } }
  @keyframes slide { from { opacity: 0; transform: translateX(16px); } }
  @keyframes drift { to { transform: translate(4%, -3%) scale(1.08); } }
  @media (max-width: 900px) { main { grid-template-columns: 1fr; align-content: center; } .now { flex-direction: column; text-align: center; } }
  @media (prefers-reduced-motion: reduce) { .party, .now, li, .glow { animation: none; } }
</style>
