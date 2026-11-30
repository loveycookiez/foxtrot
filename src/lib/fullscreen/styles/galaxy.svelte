<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'galaxy',
    name: 'Galaxy',
    description: 'Deep space: starfield and cover-tinted nebulae, the cover as a slowly turning planet with a beat-pulsing ring.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 60,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, Visualizer, Cover } from '../kit'
  import { useLyricSync } from './_shared/lyrics.svelte'
  import { spectrum } from '../../stores/spectrum.svelte'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()
  // svelte-ignore state_referenced_locally
  const lyr = useLyricSync(fs)

  const pal = $derived.by(() => {
    const p = fs.colors.palette
    const a = fs.colors.accent
    return [p[0] ?? a, p[1] ?? a, p[2] ?? p[0] ?? a]
  })
  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')

  // --- starfield (one canvas, preallocated typed arrays)
  let cv = $state<HTMLCanvasElement>()
  $effect(() => {
    const c = cv
    if (!c) return
    const g = c.getContext('2d')
    if (!g) return
    const N = 260
    const sx = new Float32Array(N), sy = new Float32Array(N), sz = new Float32Array(N), sp = new Float32Array(N)
    for (let i = 0; i < N; i++) { sx[i] = Math.random(); sy[i] = Math.random(); sz[i] = Math.random(); sp[i] = Math.random() * 6.28 }
    let w = 0, h = 0, dpr = 1, raf = 0, last = performance.now(), t = 0
    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 2)
      w = c.clientWidth; h = c.clientHeight
      c.width = Math.max(1, Math.round(w * dpr)); c.height = Math.max(1, Math.round(h * dpr))
    }
    const redrawStill = () => { resize(); if (fs.reducedMotion) draw(true) }
    const ro = new ResizeObserver(redrawStill)
    ro.observe(c)
    resize()
    const draw = (still: boolean) => {
      if (w < 1 || h < 1) return
      g.setTransform(dpr, 0, 0, dpr, 0, 0)
      g.clearRect(0, 0, w, h)
      g.fillStyle = '#fff'
      for (let i = 0; i < N; i++) {
        const z = sz[i]
        const drift = still ? 0 : t * (4 + z * 22)
        const x = (((sx[i] * w - drift) % w) + w) % w
        const tw = still ? 0.8 : 0.55 + 0.45 * Math.sin(t * (0.6 + z * 1.4) + sp[i])
        g.globalAlpha = (0.25 + z * 0.75) * tw
        const r = 0.4 + z * z * 1.5
        g.fillRect(x, sy[i] * h, r, r)
      }
      g.globalAlpha = 1
    }
    if (fs.reducedMotion) { draw(true); return () => ro.disconnect() }
    const loop = (now: number) => {
      const dt = Math.min(0.064, (now - last) / 1000)
      last = now
      if (fs.playing) t += dt * 1
      else t += dt * 0.25
      draw(false)
      raf = requestAnimationFrame(loop)
    }
    raf = requestAnimationFrame(loop)
    return () => { cancelAnimationFrame(raf); ro.disconnect() }
  })

  // --- ring pulses on beats (needs the spectrum feed, only while the visualizer is on)
  let ringEl = $state<HTMLElement>()
  $effect(() => {
    if (!fs.vizOn) return
    spectrum.acquire()
    return () => spectrum.release()
  })
  $effect(() => {
    const el = ringEl
    if (!el || fs.reducedMotion || !fs.vizOn) return
    let raf = 0, p = 0, prev = 0
    const loop = () => {
      const tg = spectrum.target
      let b = 0
      for (let i = 0; i < 5; i++) b += tg[i]
      b /= 5
      if (b - prev > 0.12 && fs.playing) p = 1
      prev = b * 0.5 + prev * 0.5
      p *= 0.93
      el.style.setProperty('--pulse', p.toFixed(3))
      raf = requestAnimationFrame(loop)
    }
    raf = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(raf)
  })

  const showLyr = $derived(fs.lyricsOn && lyr.status === 'synced' && !!lyr.lines)
  const prevL = $derived(lyr.lines && lyr.active > 0 ? lyr.lines[lyr.active - 1] : null)
  const curL = $derived(lyr.line)
  const nextL = $derived(lyr.upcoming)
</script>

<div class="gx" class:lyr={fs.lyricsOn}>
  <div class="space" aria-hidden="true">
    <i class="neb n1" style:--c={pal[0]}></i>
    <i class="neb n2" style:--c={pal[1]}></i>
    <i class="neb n3" style:--c={pal[2]}></i>
    <canvas bind:this={cv}></canvas>
    <div class="vig"></div>
  </div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    {#if fs.track}
      <section class="planet-col">
        <div class="planet" bind:this={ringEl} style:--glow={pal[0]} style:--glow2={pal[1]}>
          <i class="halo"></i>
          <i class="ring r1"></i>
          <i class="ring r2"></i>
          {#if fs.vizOn && fs.vizPlacement === 'ring'}<div class="vz"><Visualizer style={fs.vizStyle} /></div>{/if}
          <div class="orb" class:spin={fs.playing}>
            <div class="orb-art"><Cover path={fs.track.coverPath} title={fs.track.title} fill round radius={999} /></div>
          </div>
          <i class="shade"></i>
        </div>
        <div class="meta">
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}</p>
        </div>
      </section>

      {#if fs.lyricsOn}
        <section class="float">
          {#if showLyr}
            {#key curL?.i ?? -1}
              <div class="cluster">
                {#if prevL}<p class="l far a">{prevL.text || '·'}</p>{/if}
                <p class="l cur">{curL?.text || '·'}</p>
                {#if nextL}<p class="l far b">{nextL.text || '·'}</p>{/if}
              </div>
            {/key}
          {:else}
            <p class="hint">{lyr.status === 'loading' ? 'Scanning the signal…' : lyr.status === 'instrumental' ? 'Instrumental' : 'No synced lyrics for this track'}</p>
          {/if}
        </section>
      {/if}
    {:else}
      <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="full" /></footer>
</div>

<style>
  .gx { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); --ps: min(42vh, 34vw); background: #03030a; }
  .gx.lyr { --ps: min(34vh, 28vw); }

  .space { position: absolute; inset: 0; overflow: hidden; z-index: 0; background: radial-gradient(ellipse at 50% 120%, #10102a, #03030a 70%); }
  .space canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .neb { position: absolute; width: 80vmax; height: 80vmax; border-radius: 50%; filter: blur(70px); opacity: 0.38; mix-blend-mode: screen; will-change: transform; background: radial-gradient(circle, color-mix(in srgb, var(--c) 85%, transparent), transparent 62%); }
  .n1 { left: -30vmax; top: -34vmax; animation: nb1 90s ease-in-out infinite alternate; }
  .n2 { right: -34vmax; top: 0; opacity: 0.3; animation: nb2 120s ease-in-out infinite alternate; }
  .n3 { left: 8vmax; bottom: -50vmax; opacity: 0.32; animation: nb3 105s ease-in-out infinite alternate; }
  @keyframes nb1 { to { transform: translate3d(22vmax, 14vmax, 0) scale(1.15) rotate(30deg); } }
  @keyframes nb2 { to { transform: translate3d(-24vmax, 12vmax, 0) scale(0.9) rotate(-20deg); } }
  @keyframes nb3 { to { transform: translate3d(26vmax, -14vmax, 0) scale(1.2) rotate(18deg); } }
  .vig { position: absolute; inset: 0; background: radial-gradient(ellipse at 50% 45%, transparent 40%, rgb(0 0 0 / 0.65) 100%); }

  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 26vh; z-index: 1; opacity: 0.7; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.45; mask-image: none; }

  .stage { flex: 1; min-height: 0; min-width: 0; position: relative; z-index: 2; display: grid; grid-template-columns: minmax(0, 1fr); align-items: center; gap: clamp(16px, 4vw, 64px); padding: 0 var(--gut); }
  .lyr .stage { grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); }
  .planet-col { display: flex; flex-direction: column; align-items: center; gap: clamp(18px, 3.4vh, 40px); min-width: 0; }

  .planet { --pulse: 0; position: relative; width: var(--ps); height: var(--ps); flex: none; }
  .halo { position: absolute; inset: -22%; border-radius: 50%; background: radial-gradient(circle, color-mix(in srgb, var(--glow) 55%, transparent), transparent 66%); opacity: calc(0.45 + var(--pulse) * 0.5); transform: scale(calc(1 + var(--pulse) * 0.08)); }
  .ring { position: absolute; left: -26%; right: -26%; top: 50%; height: 0; border-radius: 50%; pointer-events: none; }
  .r1 { aspect-ratio: auto; height: 34%; margin-top: -17%; border: 2px solid color-mix(in srgb, var(--glow) 75%, white); box-shadow: 0 0 calc(18px + var(--pulse) * 40px) color-mix(in srgb, var(--glow) 80%, transparent), inset 0 0 18px color-mix(in srgb, var(--glow) 50%, transparent); opacity: calc(0.5 + var(--pulse) * 0.5); transform: rotate(-16deg) scale(calc(1 + var(--pulse) * 0.05)); }
  .r2 { height: 42%; margin-top: -21%; left: -38%; right: -38%; border: 1px solid color-mix(in srgb, var(--glow2) 70%, transparent); opacity: calc(0.25 + var(--pulse) * 0.4); transform: rotate(-16deg) scale(calc(1 + var(--pulse) * 0.08)); }
  .vz { position: absolute; inset: -30%; z-index: 0; }
  .orb { position: absolute; inset: 0; border-radius: 50%; overflow: hidden; z-index: 1; box-shadow: 0 0 60px color-mix(in srgb, var(--glow) 40%, transparent); }
  .orb-art { position: absolute; inset: 0; animation: rot 140s linear infinite; animation-play-state: paused; }
  .orb.spin .orb-art { animation-play-state: running; }
  @keyframes rot { to { transform: rotate(360deg); } }
  .shade { position: absolute; inset: 0; z-index: 2; border-radius: 50%; pointer-events: none; background: radial-gradient(circle at 30% 28%, rgb(255 255 255 / 0.22), transparent 38%), radial-gradient(circle at 72% 74%, transparent 36%, rgb(0 0 12 / 0.72) 78%); }

  .meta { text-align: center; min-width: 0; max-width: 100%; }
  .title { font-family: var(--font-display); font-size: clamp(22px, 3.6vw, 56px); line-height: 1.1; letter-spacing: -0.02em; font-weight: 750; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; text-shadow: 0 0 36px color-mix(in srgb, var(--glow) 55%, transparent); }
  .artist { font-size: clamp(14px, 1.8vw, 26px); color: var(--fs-fg-2); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; letter-spacing: 0.04em; }

  .float { position: relative; min-width: 0; height: 100%; display: grid; place-items: center; }
  .cluster { display: flex; flex-direction: column; gap: clamp(14px, 3vh, 34px); text-align: center; max-width: 100%; animation: arrive 700ms var(--ease) both; }
  .l { margin: 0; overflow-wrap: anywhere; }
  .cur { font-family: var(--font-display); font-weight: 750; font-size: clamp(24px, 3.4vw, 54px); line-height: 1.18; letter-spacing: -0.015em; text-shadow: 0 0 40px color-mix(in srgb, var(--accent) 60%, transparent), 0 2px 20px rgb(0 0 0 / 0.5); animation: bob 7s ease-in-out infinite alternate; }
  .far { font-size: clamp(14px, 1.7vw, 26px); color: var(--fs-fg-3); opacity: 0.7; }
  .far.a { animation: bob 9s ease-in-out infinite alternate-reverse; }
  .far.b { animation: bob 8s ease-in-out infinite alternate; }
  @keyframes bob { from { transform: translate3d(0, -5px, 0); } to { transform: translate3d(0, 5px, 0); } }
  @keyframes arrive { from { opacity: 0; transform: translate3d(0, 18px, 0) scale(0.98); } to { opacity: 1; transform: none; } }
  .hint { color: var(--fs-fg-3); font-size: clamp(14px, 1.4vw, 20px); }
  .nothing { display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }

  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 32px); }

  @media (prefers-reduced-motion: reduce) { .neb, .orb-art, .cur, .far, .cluster { animation: none; } }
</style>
