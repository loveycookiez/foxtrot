<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'cinema',
    name: 'Cinema',
    description: 'Letterboxed widescreen: a huge blurred cover, film credits and lyrics as subtitles.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: true,
    order: 31,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, Visualizer, gradientFor } from '../kit'
  import { useLyricSync } from './_shared/lyrics.svelte'

  let { fs }: { fs: FsProps } = $props()

  // svelte-ignore state_referenced_locally
  const lyr = useLyricSync(fs)
  const strip = $derived(fs.vizOn)

  const tc = (ms: number) => {
    const s = Number.isFinite(ms) ? Math.max(0, Math.floor(ms / 1000)) : 0
    const p = (n: number) => String(n).padStart(2, '0')
    return `${p(Math.floor(s / 3600))}:${p(Math.floor((s % 3600) / 60))}:${p(s % 60)}`
  }

  const subtitle = $derived(fs.lyricsOn && lyr.status === 'synced' && lyr.line && lyr.line.text ? lyr.line : null)
  const subLines = $derived(subtitle ? subtitle.text.split(/\s*\/\s*|\n/).filter(Boolean).slice(0, 2) : [])
</script>

<div class="cn">
  <!-- the frame is the 2.39:1 area between the black bars -->
  <div class="frame">
    <div class="art" aria-hidden="true">
      {#key fs.track?.id}
        <div class="pic" class:still={fs.reducedMotion} style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : gradientFor(fs.track?.title ?? 'x')}></div>
      {/key}
      <div class="tint"></div>
      <div class="shade"></div>
      <div class="vig"></div>
      {#if !fs.reducedMotion}<div class="grain"></div>{/if}
    </div>

    {#if fs.track}
      <div class="tcode" aria-hidden="true">
        <i class="rec" class:on={fs.playing}></i>
        <span>{tc(fs.position)}</span><span class="sl">/</span><span>{tc(fs.duration)}</span>
      </div>

      {#key fs.track.id}
        <section class="credits" class:still={fs.reducedMotion}>
          <p class="kicker">{fs.playing ? 'Now playing' : 'Paused'}</p>
          <h1 class="title">{fs.track.title}</h1>
          <p class="by">
            <span class="dim">a song by</span> {fs.track.artist}
          </p>
          {#if fs.track.album || fs.track.year}
            <p class="meta">{[fs.track.album, fs.track.year].filter(Boolean).join('  ·  ')}</p>
          {/if}
        </section>
      {/key}
    {/if}

    {#if subtitle}
      <div class="subs" aria-live="off">
        {#key subtitle.i}
          <p class="sub" class:still={fs.reducedMotion}>
            {#each subLines as l}<span>{l}</span>{/each}
          </p>
        {/key}
      </div>
    {/if}

    {#if strip}
      <div class="band"><Visualizer style={fs.vizStyle} /></div>
    {/if}
  </div>

  <div class="bar top" aria-hidden="true"></div>
  <div class="bar bot"><div class="ctl"><FsControls variant="full" /></div></div>
</div>

<style>
  .cn {
    position: absolute; inset: 0; background: #000; overflow: hidden;
    /* bar height so the visible frame is 2.39:1 (never negative) */
    --bar: max(0px, calc((100vh - 100vw / 2.39) / 2));
  }
  .frame { position: absolute; left: 0; right: 0; top: var(--bar); bottom: var(--bar); overflow: hidden; container-type: size; }
  .bar { position: absolute; left: 0; right: 0; background: #000; z-index: 4; }
  .bar.top { top: 0; height: var(--bar); }
  .bar.bot { bottom: 0; height: var(--bar); }
  .ctl { position: absolute; left: 0; right: 0; bottom: 0; padding: 28px var(--gut) clamp(10px, 2vh, 24px); background: linear-gradient(to top, #000 55%, transparent); }
  /* with no letterbox space (very wide windows) the controls float over the frame bottom */
  @media (min-aspect-ratio: 239/100) { .bar.bot { height: 0; overflow: visible; } }

  .art { position: absolute; inset: 0; overflow: hidden; background: #050505; }
  .pic { position: absolute; inset: -6%; background-size: cover; background-position: center; filter: blur(34px) saturate(1.25) brightness(0.72); transform: scale(1.12); animation: push 60s ease-in-out infinite alternate, fadein 1.2s ease both; will-change: transform; }
  .pic.still { animation: none; }
  .tint { position: absolute; inset: 0; background: linear-gradient(110deg, rgb(var(--accent-rgb) / 0.22), transparent 55%); mix-blend-mode: soft-light; }
  .shade { position: absolute; inset: 0; background: linear-gradient(to top, rgb(0 0 0 / 0.82), rgb(0 0 0 / 0.1) 55%, rgb(0 0 0 / 0.45)), linear-gradient(to right, rgb(0 0 0 / 0.6), transparent 60%); }
  .vig { position: absolute; inset: 0; box-shadow: inset 0 0 18vmin rgb(0 0 0 / 0.75); }
  .grain { position: absolute; inset: -50%; opacity: 0.16; mix-blend-mode: overlay; pointer-events: none; will-change: transform; animation: grain 0.9s steps(6) infinite; background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='200' height='200'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .7 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>"); }
  @keyframes push { to { transform: scale(1.26) translate3d(-2%, 1.5%, 0); } }
  @keyframes fadein { from { opacity: 0; } }
  @keyframes grain {
    0% { transform: translate3d(0, 0, 0); } 17% { transform: translate3d(-4%, 3%, 0); } 33% { transform: translate3d(3%, -5%, 0); }
    50% { transform: translate3d(-6%, -2%, 0); } 67% { transform: translate3d(5%, 4%, 0); } 83% { transform: translate3d(-2%, 6%, 0); } 100% { transform: translate3d(0, 0, 0); }
  }

  .tcode { position: absolute; top: max(8px, calc(var(--fs-top) - var(--bar) + 4px)); right: var(--gut); z-index: 2; display: flex; align-items: center; gap: 0.5em; font-family: var(--font-mono); font-size: clamp(10px, 1vw, 14px); letter-spacing: 0.12em; color: var(--fs-fg-2); text-shadow: 0 1px 8px rgb(0 0 0 / 0.7); font-variant-numeric: tabular-nums; }
  .tcode .sl { color: var(--fs-fg-3); }
  .rec { width: 0.7em; height: 0.7em; border-radius: 50%; background: var(--fs-fg-3); }
  .rec.on { background: #ff4a3d; box-shadow: 0 0 10px #ff4a3d; animation: blink 2.2s ease-in-out infinite; }
  @keyframes blink { 50% { opacity: 0.35; } }

  /* credits, lower-left */
  .credits { position: absolute; left: var(--gut); bottom: 17cqh; max-width: min(62%, 1100px); z-index: 2; animation: roll 1.4s cubic-bezier(0.2, 0.7, 0.2, 1) both; }
  .credits.still { animation: none; }
  @keyframes roll { from { opacity: 0; transform: translate3d(0, 14px, 0); letter-spacing: 0.12em; } }
  .kicker { font-size: clamp(9px, 0.85vw, 13px); letter-spacing: 0.42em; text-transform: uppercase; color: color-mix(in srgb, var(--accent) 65%, #fff); font-weight: 700; margin-bottom: 1.1em; text-shadow: 0 1px 10px rgb(0 0 0 / 0.7); }
  .title { font-family: var(--font-display); font-weight: 300; font-size: clamp(26px, 6.2cqw, 104px); line-height: 1; letter-spacing: 0.08em; text-transform: uppercase; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; text-shadow: 0 4px 40px rgb(0 0 0 / 0.6); }
  .by { margin-top: 1.1em; font-size: clamp(11px, 1.35cqw, 22px); letter-spacing: 0.26em; text-transform: uppercase; color: var(--fs-fg); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dim { color: var(--fs-fg-3); letter-spacing: 0.18em; margin-right: 0.5em; font-weight: 400; }
  .meta { margin-top: 0.7em; font-size: clamp(9px, 0.95cqw, 15px); letter-spacing: 0.2em; text-transform: uppercase; color: var(--fs-fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  /* subtitles, centred at the bottom */
  .subs { position: absolute; left: 10%; right: 10%; bottom: 7.5cqh; display: flex; justify-content: center; z-index: 3; pointer-events: none; }
  .sub { display: flex; flex-direction: column; align-items: center; gap: 0.15em; text-align: center; font-family: var(--font-ui); font-size: clamp(14px, 2.5cqw, 38px); line-height: 1.25; font-weight: 600; color: #fff; animation: subin 220ms ease-out both; }
  .sub.still { animation: none; }
  .sub span { padding: 0.08em 0.5em; background: rgb(0 0 0 / 0.55); border-radius: 0.2em; box-decoration-break: clone; text-shadow: 0 1px 2px #000, 0 0 10px rgb(0 0 0 / 0.8); }
  @keyframes subin { from { opacity: 0; } }

  /* visualizer as a thin band at the bottom edge of the frame */
  .band { position: absolute; left: 0; right: 0; bottom: 0; height: 6.5cqh; min-height: 22px; z-index: 2; opacity: 0.75; pointer-events: none; mask-image: linear-gradient(to right, transparent, #000 12%, #000 88%, transparent); -webkit-mask-image: linear-gradient(to right, transparent, #000 12%, #000 88%, transparent); }

  @media (prefers-reduced-motion: reduce) { .pic, .grain, .credits, .rec.on { animation: none; } }
</style>
