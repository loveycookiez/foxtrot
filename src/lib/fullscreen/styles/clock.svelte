<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'clock',
    name: 'Clock',
    description: 'Calm and minimal: a large clock and date over a slow ambient gradient. Good as a screensaver.',
    supportsLyrics: false,
    supportsVisualizer: false,
    order: 70,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls } from '../kit'
  import { Pause, Play } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  let now = $state(new Date())
  $effect(() => {
    const id = setInterval(() => (now = new Date()), 1000)
    return () => clearInterval(id)
  })

  const fmt = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' })
  const tp = $derived(fmt.formatToParts(now))
  const parts = $derived([
    tp.find((p) => p.type === 'hour')?.value ?? '--',
    tp.find((p) => p.type === 'minute')?.value ?? '--',
  ])
  const ampm = $derived(tp.find((p) => p.type === 'dayPeriod')?.value ?? '')
  const date = $derived(now.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' }))

  const c0 = $derived(fs.colors.palette[0] ?? fs.colors.accent)
  const c1 = $derived(fs.colors.palette[1] ?? fs.colors.accent)
  const c2 = $derived(fs.colors.palette[2] ?? fs.colors.palette[0] ?? fs.colors.accent)
</script>

<div class="ck" style:--c0={c0} style:--c1={c1} style:--c2={c2}>
  <div class="amb" class:still={fs.reducedMotion} aria-hidden="true">
    <i class="b b1"></i><i class="b b2"></i><i class="b b3"></i>
  </div>
  <div class="veil" aria-hidden="true"></div>

  <main class="stage">
    <div class="drift" class:still={fs.reducedMotion}>
      <time class="time" datetime={now.toISOString()}>
        <span>{parts[0]}</span><span class="colon" class:still={fs.reducedMotion}>:</span><span>{parts[1]}</span>{#if ampm}<small>{ampm}</small>{/if}
      </time>
      <p class="date">{date}</p>
    </div>
  </main>

  <section class="np" aria-live="polite">
    {#if fs.track}
      <span class="ico">{#if fs.playing}<Play size={14} fill="currentColor" />{:else}<Pause size={14} fill="currentColor" />{/if}</span>
      <span class="line"><b>{fs.track.title}</b><span class="dot">·</span>{fs.track.artist}</span>
    {:else}
      <span class="line dim">Nothing is playing</span>
    {/if}
  </section>
  <div class="thin" aria-hidden="true"><i style:transform={`scaleX(${Math.min(1, Math.max(0, fs.progress || 0))})`}></i></div>

  <footer class="bottom"><FsControls variant="minimal" showVolume={false} /></footer>
</div>

<style>
  .ck { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); overflow: hidden; background: #07070a; }
  .amb { position: absolute; inset: 0; opacity: 0.7; }
  .b { position: absolute; width: 60vmax; height: 60vmax; border-radius: 50%; will-change: transform; transition: background 4s ease; }
  .b1 { left: -15vmax; top: -20vmax; background: radial-gradient(circle, var(--c0), transparent 65%); animation: d1 70s ease-in-out infinite alternate; }
  .b2 { right: -20vmax; top: 10vmax; background: radial-gradient(circle, var(--c1), transparent 65%); animation: d2 90s ease-in-out infinite alternate; opacity: 0.8; }
  .b3 { left: 15vmax; bottom: -30vmax; background: radial-gradient(circle, var(--c2), transparent 65%); animation: d3 110s ease-in-out infinite alternate; opacity: 0.7; }
  .amb.still .b { animation: none; }
  .veil { position: absolute; inset: 0; background: radial-gradient(ellipse at center, rgb(6 6 10 / 0.25), rgb(6 6 10 / 0.8) 85%); }

  .stage { position: relative; z-index: 2; flex: 1; min-height: 0; display: grid; place-items: center; padding: 0 var(--gut); }
  /* a few pixels of slow drift keep a static screen from burning in */
  .drift { text-align: center; animation: wander 240s ease-in-out infinite alternate; }
  .drift.still { animation: none; }
  .time { display: inline-flex; align-items: baseline; justify-content: center; font-family: var(--font-display); font-weight: 200; font-size: min(26vw, 44vh); line-height: 0.95; letter-spacing: -0.04em; font-variant-numeric: tabular-nums; color: var(--fs-fg); text-shadow: 0 0 80px rgb(255 255 255 / 0.12); }
  .colon { margin: 0 0.02em; transform: translateY(-0.06em); animation: blink 2s ease-in-out infinite; }
  .colon.still { animation: none; opacity: 0.7; }
  .time small { font-size: 0.14em; font-weight: 400; letter-spacing: 0.08em; margin-left: 0.5em; color: var(--fs-fg-3); align-self: flex-start; margin-top: 0.9em; }
  .date { margin-top: clamp(4px, 1.5vh, 16px); font-size: clamp(16px, 2.4vw, 38px); font-weight: 300; letter-spacing: 0.18em; text-transform: uppercase; color: var(--fs-fg-2); }

  .np { position: relative; z-index: 2; display: flex; align-items: center; justify-content: center; gap: 10px; padding: 0 var(--gut) 14px; font-size: clamp(13px, 1.3vw, 19px); color: var(--fs-fg-2); min-width: 0; }
  .ico { display: grid; place-items: center; color: var(--fs-fg-3); }
  .line { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .line b { font-weight: 600; color: var(--fs-fg); }
  .dot { margin: 0 0.6em; opacity: 0.5; }
  .dim { color: var(--fs-fg-3); }
  .thin { position: relative; z-index: 2; height: 2px; margin: 0 auto 6px; width: min(360px, 60vw); background: var(--fs-track); overflow: hidden; border-radius: 2px; }
  .thin i { display: block; height: 100%; background: var(--fs-fg-2); transform-origin: left; transition: transform 400ms linear; }
  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 30px); }

  @keyframes d1 { to { transform: translate3d(22vmax, 14vmax, 0) scale(1.15); } }
  @keyframes d2 { to { transform: translate3d(-26vmax, 12vmax, 0) scale(0.9); } }
  @keyframes d3 { to { transform: translate3d(18vmax, -16vmax, 0) scale(1.2); } }
  @keyframes wander { from { transform: translate(-10px, -6px); } to { transform: translate(10px, 6px); } }
  @keyframes blink { 0%, 100% { opacity: 0.9; } 50% { opacity: 0.25; } }
  @media (prefers-reduced-motion: reduce) { .b, .thin i { transition: none; } }
</style>
