<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'vinyl',
    name: 'Vinyl',
    description: 'A spinning record with the cover as its label and a tonearm that tracks the song.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 30,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, Visualizer, Cover, gradientFor } from '../kit'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  const ring = $derived(fs.vizOn && fs.vizPlacement === 'ring')
  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')

  // Record: the angle is driven here (not by a CSS animation) so it can ease up to and down from speed.
  let rec: HTMLDivElement | undefined = $state()
  let angle = 0
  let speed = 0 // deg/s, eased
  const SPIN = 96

  $effect(() => {
    const el = rec
    if (!el) return
    if (fs.reducedMotion) { el.style.transform = 'rotate(0deg)'; return }
    const target = fs.playing ? SPIN : 0
    let raf = 0
    let last = performance.now()
    const tick = (now: number) => {
      const dt = Math.min(0.064, (now - last) / 1000)
      last = now
      // heavy platter: ~0.9 s time constant
      speed += (target - speed) * (1 - Math.exp(-dt / 0.9))
      if (target === 0 && speed < 0.4) { speed = 0; return }
      angle = (angle + speed * dt) % 360
      el.style.transform = `rotate(${angle.toFixed(2)}deg)`
      raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })

  // Tonearm: rests off the record when stopped, sweeps outer to inner groove with progress.
  const armDeg = $derived(fs.track && (fs.playing || fs.position > 0) ? 16 + fs.progress * 21 : -4)
</script>

<div class="vy" class:lyr={fs.lyricsOn}>
  <div class="bd" aria-hidden="true">
    <div class="cvbg" style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : gradientFor(fs.track?.title ?? 'x')}></div>
    <div class="warm"></div>
    <div class="vig"></div>
  </div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    <section class="left">
      {#if fs.track}
        <div class="deck">
          {#if ring}<div class="rv"><Visualizer style={fs.vizStyle} /></div>{/if}
          <div class="plinth"></div>
          <div class="rec" bind:this={rec}>
            <div class="grooves"></div>
            <div class="label">
              <Cover path={fs.track.coverPath} title={fs.track.title} fill round />
              <i class="hole"></i>
            </div>
          </div>
          <div class="sheen"></div>
          <div class="arm" style:transform="rotate({armDeg}deg)">
            <i class="base"></i>
            <i class="bar"></i>
            <i class="head"></i>
          </div>
        </div>
      {:else}
        <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
      {/if}
    </section>

    <section class="right">
      {#if fs.track}
        <div class="meta">
          <p class="side">{fs.playing ? 'Side A' : 'Paused'}{fs.track.year ? ` · ${fs.track.year}` : ''}</p>
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}</p>
          {#if fs.track.album}<p class="album">{fs.track.album}</p>{/if}
        </div>
      {/if}
      {#if fs.lyricsOn}
        <div class="lyr-col"><FsLyrics /></div>
      {/if}
    </section>
  </main>

  <footer class="bottom"><FsControls variant="full" /></footer>
</div>

<style>
  .vy {
    position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top);
    --ps: min(62vh, 40vw); --warm: 255 176 96;
  }
  .vy.lyr { --ps: min(50vh, 34vw); }

  .bd { position: absolute; inset: 0; overflow: hidden; z-index: 0; background: #0d0907; }
  .cvbg { position: absolute; inset: -10%; background-size: cover; background-position: center; filter: blur(80px) saturate(1.2) brightness(0.32) sepia(0.35); transform: scale(1.1); transition: background-image 800ms; }
  .warm {
    position: absolute; inset: 0;
    background:
      radial-gradient(ellipse 60% 70% at 30% 42%, rgb(var(--warm) / 0.26), transparent 70%),
      radial-gradient(ellipse 50% 40% at 85% 0%, rgb(var(--warm) / 0.14), transparent 70%);
  }
  .vig { position: absolute; inset: 0; background: radial-gradient(ellipse at 40% 50%, transparent 30%, rgb(0 0 0 / 0.72) 100%); }

  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 26vh; z-index: 1; opacity: 0.6; pointer-events: none; mask-image: linear-gradient(to top, #000 50%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.4; mask-image: none; }

  .stage { flex: 1; min-height: 0; min-width: 0; position: relative; z-index: 2; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); align-items: center; gap: clamp(16px, 3vw, 56px); padding: 0 var(--gut); }
  .left { display: grid; place-items: center; min-width: 0; min-height: 0; padding-right: 6vmin; }
  .right { display: flex; flex-direction: column; justify-content: center; gap: clamp(8px, 2vh, 24px); min-width: 0; min-height: 0; height: 100%; padding: 2vh 0; }
  .lyr .right { justify-content: flex-start; }

  /* deck */
  .deck { position: relative; width: var(--ps); height: var(--ps); }
  .rv { position: absolute; inset: -22%; z-index: 0; opacity: 0.8; pointer-events: none; }
  .plinth { position: absolute; inset: -3%; border-radius: 50%; background: radial-gradient(circle at 35% 30%, #2a211b, #0f0b09 70%); box-shadow: 0 40px 90px rgb(0 0 0 / 0.65), 0 0 0 1px rgb(255 220 180 / 0.06), inset 0 0 0 2px rgb(0 0 0 / 0.5); }
  .rec { position: absolute; inset: 0; border-radius: 50%; will-change: transform; background: radial-gradient(circle, #1a1a1c, #070708 80%); box-shadow: 0 0 0 1px rgb(255 255 255 / 0.05); }
  .grooves {
    position: absolute; inset: 0; border-radius: 50%;
    background:
      repeating-radial-gradient(circle at 50% 50%, rgb(255 255 255 / 0) 0 2px, rgb(255 255 255 / 0.045) 2.5px 3px),
      repeating-radial-gradient(circle at 50% 50%, rgb(0 0 0 / 0) 0 7px, rgb(0 0 0 / 0.35) 8px 9px);
    -webkit-mask-image: radial-gradient(circle, transparent 0 20%, #000 21% 97%, transparent 98%);
    mask-image: radial-gradient(circle, transparent 0 20%, #000 21% 97%, transparent 98%);
  }
  .label { position: absolute; left: 33%; top: 33%; width: 34%; height: 34%; border-radius: 50%; overflow: hidden; box-shadow: 0 0 0 3px #0b0b0c, 0 0 0 4px rgb(255 255 255 / 0.06); }
  .hole { position: absolute; left: 50%; top: 50%; width: 6%; height: 6%; transform: translate(-50%, -50%); border-radius: 50%; background: #0c0a09; box-shadow: 0 0 0 2px rgb(255 255 255 / 0.18), inset 0 1px 2px rgb(0 0 0 / 0.8); }
  /* light reflection: stays still while the record turns */
  .sheen {
    position: absolute; inset: 0; border-radius: 50%; pointer-events: none; mix-blend-mode: screen;
    background: conic-gradient(from 20deg, transparent 0 8%, rgb(var(--warm) / 0.2) 14%, transparent 22% 55%, rgb(var(--warm) / 0.14) 64%, transparent 72%);
    -webkit-mask-image: radial-gradient(circle, transparent 0 33%, #000 34%);
    mask-image: radial-gradient(circle, transparent 0 33%, #000 34%);
  }

  /* tonearm: the pivot sits outside the top-right of the record and the arm hangs down from it */
  .arm { position: absolute; left: calc(104% - 1px); top: 6%; width: 2px; height: 0; transform-origin: 0 0; transition: transform 1100ms cubic-bezier(0.45, 0, 0.2, 1); z-index: 3; filter: drop-shadow(6px 10px 8px rgb(0 0 0 / 0.5)); }
  .arm .base { position: absolute; left: -2.4vmin; top: -2.4vmin; width: 4.8vmin; height: 4.8vmin; border-radius: 50%; background: radial-gradient(circle at 35% 30%, #d9cfc4, #6c635a 70%); box-shadow: 0 0 0 0.6vmin #1b1613; }
  .arm .bar { position: absolute; left: -0.55vmin; top: 0; width: 1.1vmin; height: calc(var(--ps) * 0.78); border-radius: 1vmin; background: linear-gradient(90deg, #e9e1d8, #8d857c 55%, #cfc6bb); }
  .arm .head { position: absolute; left: -1.4vmin; top: calc(var(--ps) * 0.78 - 0.6vmin); width: 2.8vmin; height: 4.4vmin; border-radius: 0.5vmin; background: linear-gradient(90deg, #2a2420, #0e0b0a); box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12); transform: rotate(-4deg); }

  /* meta */
  .meta { min-width: 0; }
  .side { font-size: clamp(10px, 0.9vw, 13px); letter-spacing: 0.22em; text-transform: uppercase; color: rgb(var(--warm) / 0.85); font-weight: 700; margin-bottom: 0.8em; }
  .title { font-family: var(--font-display); font-size: clamp(26px, 4.2vw, 68px); line-height: 1.04; letter-spacing: -0.025em; font-weight: 750; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; text-shadow: 0 2px 30px rgb(0 0 0 / 0.5); }
  .artist { font-size: clamp(15px, 2vw, 30px); color: var(--fs-fg-2); margin-top: 0.35em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .album { font-size: clamp(12px, 1.2vw, 18px); color: var(--fs-fg-3); margin-top: 0.3em; font-style: italic; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lyr .title { font-size: clamp(20px, 2.6vw, 40px); -webkit-line-clamp: 2; line-clamp: 2; }
  .lyr .artist { font-size: clamp(13px, 1.4vw, 20px); }
  .lyr .album { display: none; }
  .lyr-col { flex: 1; min-height: 0; position: relative; }
  .nothing { display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }

  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 32px); }

  @media (max-aspect-ratio: 1/1) {
    .vy { --ps: min(40vh, 66vw); }
    .stage { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); gap: 8px; }
    .left { padding-right: 8vmin; }
    .right { text-align: center; height: auto; }
  }
  @media (prefers-reduced-motion: reduce) { .arm { transition: none; } }
</style>
