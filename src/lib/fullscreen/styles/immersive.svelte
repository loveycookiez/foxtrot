<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'immersive',
    name: 'Immersive',
    description: 'Drifting colour backdrop from the cover, big art, up next and a visualizer.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: true,
    order: 0,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, FsArt, Visualizer, gradientFor } from '../kit'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()
  const ring = $derived(fs.vizOn && fs.vizPlacement === 'ring')
  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')
</script>

<div class="im" class:lyr={fs.lyricsOn} class:ringed={ring}>
  <div class="bd" aria-hidden="true">
    <div class="cvbg" style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : gradientFor(fs.track?.title ?? 'x')}></div>
    <div class="hue"><i class="blob b1"></i><i class="blob b2"></i><i class="blob b3"></i></div>
    <div class="vig"></div>
    <div class="grain"></div>
  </div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'} class:dim={fs.lyricsOn}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    <section class="info">
      {#if fs.track}
        <FsArt track={fs.track} ring={ring ? fs.vizStyle : null} radius={24} playing={fs.playing} />
        <div class="meta">
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}</p>
          {#if fs.track.album && !fs.lyricsOn}<p class="album">{fs.track.album}</p>{/if}
        </div>
      {:else}
        <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
      {/if}
    </section>
    {#if fs.lyricsOn}
      <section class="lyr-col"><FsLyrics /></section>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="full" /></footer>
</div>

<style>
  .im { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); --cs: min(44vh, 36vw); }
  .im.lyr { --cs: min(32vh, 26vw); }
  .im.ringed { --cs: min(32vh, 28vw); }
  .im.ringed.lyr { --cs: min(26vh, 22vw); }

  .bd { position: absolute; inset: 0; overflow: hidden; z-index: 0; }
  .cvbg { position: absolute; inset: -12%; background-size: cover; background-position: center; filter: blur(90px) saturate(1.7) brightness(0.5); transform: scale(1.15); will-change: transform; animation: drift 46s ease-in-out infinite alternate; transition: background-image 800ms; }
  .hue { position: absolute; inset: 0; animation: hue 70s linear infinite alternate; }
  .blob { position: absolute; width: 62vmax; height: 62vmax; border-radius: 50%; mix-blend-mode: screen; opacity: 0.5; filter: blur(40px); will-change: transform; background: radial-gradient(circle at 50% 50%, rgb(var(--accent-rgb) / 0.95), transparent 66%); }
  .b1 { left: -20vmax; top: -24vmax; animation: f1 32s ease-in-out infinite alternate; }
  .b2 { right: -24vmax; top: 10vmax; opacity: 0.38; animation: f2 41s ease-in-out infinite alternate; background: radial-gradient(circle, rgb(var(--accent-rgb) / 0.9), transparent 66%); filter: blur(40px) hue-rotate(70deg); }
  .b3 { left: 10vmax; bottom: -34vmax; opacity: 0.4; animation: f3 37s ease-in-out infinite alternate; filter: blur(40px) hue-rotate(-60deg); }
  .vig { position: absolute; inset: 0; background: radial-gradient(ellipse at 50% 45%, transparent 35%, rgb(0 0 0 / 0.7) 100%); }
  .grain { position: absolute; inset: 0; opacity: 0.1; mix-blend-mode: overlay; background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='180' height='180'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .6 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>"); }
  @keyframes drift { to { transform: scale(1.3) translate3d(3%, -4%, 0); } }
  @keyframes hue { to { filter: hue-rotate(50deg); } }
  @keyframes f1 { to { transform: translate3d(32vmax, 18vmax, 0) scale(1.15); } }
  @keyframes f2 { to { transform: translate3d(-30vmax, 14vmax, 0) scale(0.9); } }
  @keyframes f3 { to { transform: translate3d(34vmax, -20vmax, 0) scale(1.2); } }

  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 30vh; z-index: 1; opacity: 0.8; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.55; mask-image: none; }
  .vizstrip.dim { opacity: 0.35; height: 22vh; }
  .vizstrip.backdrop.dim { height: auto; opacity: 0.3; }

  .stage { flex: 1; min-height: 0; min-width: 0; display: grid; grid-template-columns: minmax(0, 1fr); align-items: center; gap: clamp(20px, 4vw, 72px); padding: 0 var(--gut); position: relative; z-index: 2; }
  .lyr .stage { grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); }
  .info { display: flex; flex-direction: column; align-items: center; gap: clamp(10px, 2.4vh, 28px); min-width: 0; min-height: 0; text-align: center; }
  .meta { min-width: 0; max-width: 100%; }
  .title { font-family: var(--font-display); font-size: clamp(24px, 4.2vw, 68px); line-height: 1.08; letter-spacing: -0.025em; font-weight: 750; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; text-shadow: 0 2px 30px rgb(0 0 0 / 0.4); }
  .artist { font-size: clamp(15px, 2vw, 30px); color: var(--fs-fg-2); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .album { font-size: clamp(12px, 1.2vw, 18px); color: var(--fs-fg-3); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lyr .title { font-size: clamp(20px, 2.8vw, 44px); }
  .lyr-col { position: relative; z-index: 2; height: 100%; min-height: 0; min-width: 0; }
  .nothing { display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }

  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 32px); }

  @media (prefers-reduced-motion: reduce) { .cvbg, .hue, .blob { animation: none; } }
</style>
