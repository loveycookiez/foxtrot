<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'karaoke',
    name: 'Karaoke',
    description: 'Lyrics first: a big active line with a sweeping highlight, neighbours dimmed, glow behind.',
    supportsLyrics: false,
    supportsVisualizer: true,
    defaultVisualizer: true,
    order: 32,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, Visualizer, Cover, gradientFor } from '../kit'
  import { useLyricSync } from './_shared/lyrics.svelte'
  import { Music, Mic2 } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  // svelte-ignore state_referenced_locally
  const lyr = useLyricSync(fs, { smooth: true })

  // --- scrolling: translate the line column so the active line sits at the vertical centre
  let view: HTMLElement | undefined = $state()
  let col: HTMLDivElement | undefined = $state()
  let shift = $state(0)
  let viewH = $state(0)
  $effect(() => {
    // re-measure when the active line, the lines or the viewport size change
    const a = lyr.active
    lyr.lines
    viewH
    if (!col) return
    const el = col.querySelector<HTMLElement>(`[data-i="${Math.max(0, a)}"]`)
    if (el) shift = el.offsetTop + el.offsetHeight / 2
  })

  // --- per-word sweep for the active line
  const words = $derived.by(() => {
    const text = lyr.line?.text ?? ''
    const parts = text.split(/\s+/).filter(Boolean)
    const total = parts.reduce((n, w) => n + w.length + 1, 0) || 1
    let acc = 0
    return parts.map((w) => {
      const a = acc / total
      acc += w.length + 1
      return { w, a, b: (acc - 0.5) / total }
    })
  })
  const sweep = $derived(fs.reducedMotion && lyr.line ? (lyr.sweep > 0.02 ? 1 : 0) : lyr.sweep)
  const wp = (a: number, b: number) => Math.min(1, Math.max(0, (sweep - a) / Math.max(0.0001, b - a)))

  const plain = $derived(lyr.plain ? lyr.plain.split(/\r?\n/).map((s) => s.trim()).filter(Boolean) : [])
  const showViz = $derived(fs.vizOn)
</script>

<div class="ko">
  <div class="bd" aria-hidden="true">
    <div class="cvbg" style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : gradientFor(fs.track?.title ?? 'x')}></div>
    <div class="glow" class:beat={fs.playing && !fs.reducedMotion}></div>
    <div class="vig"></div>
  </div>

  {#if showViz}
    <div class="viz" class:backdrop={fs.vizPlacement === 'backdrop'} aria-hidden="true"><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <!-- small cover and title in the corner -->
  <header class="corner">
    {#if fs.track}
      <div class="cv"><Cover path={fs.track.coverPath} title={fs.track.title} fill radius={10} /></div>
      <div class="ct">
        <p class="t">{fs.track.title}</p>
        <p class="a">{fs.track.artist}</p>
      </div>
    {/if}
  </header>

  <main class="stage" bind:this={view} bind:clientHeight={viewH}>
    {#if !fs.track}
      <div class="msg"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
    {:else if lyr.status === 'synced' && lyr.lines}
      <div class="col" bind:this={col} style:transform="translate3d(0, {viewH / 2 - shift}px, 0)">
        {#each lyr.lines as l (l.i)}
          {@const d = Math.abs(l.i - Math.max(0, lyr.active))}
          <div class="ln" class:act={l.i === lyr.active} class:past={l.i < lyr.active} class:empty={!l.text} data-i={l.i} style:--d={Math.min(d, 4)}>
            {#if l.i === lyr.active && words.length}
              <span class="ws">{#each words as w}<span class="w" style:--p={wp(w.a, w.b)}>{w.w}</span>{' '}{/each}</span>
            {:else if l.text}
              {l.text}
            {:else}
              <span class="note">&#9835;</span>
            {/if}
          </div>
        {/each}
      </div>
      {#if lyr.active < 0}
        <div class="intro"><Mic2 size={30} strokeWidth={1.5} /></div>
      {/if}
    {:else if lyr.status === 'plain'}
      <div class="plain">
        {#each plain as s}<p>{s}</p>{/each}
      </div>
    {:else if lyr.status === 'loading'}
      <div class="msg"><Mic2 size={44} strokeWidth={1.3} /><p>Finding lyrics...</p></div>
    {:else}
      <div class="msg">
        <Mic2 size={44} strokeWidth={1.3} />
        <h1>{fs.track.title}</h1>
        <p>{lyr.status === 'instrumental' ? 'Instrumental' : 'No lyrics for this track'}</p>
      </div>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="minimal" /></footer>
</div>

<style>
  .ko { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); }

  .bd { position: absolute; inset: 0; overflow: hidden; background: #08070c; z-index: 0; }
  .cvbg { position: absolute; inset: -10%; background-size: cover; background-position: center; filter: blur(90px) saturate(1.6) brightness(0.3); transform: scale(1.1); transition: background-image 800ms; }
  .glow { position: absolute; left: 50%; top: 50%; width: 90vmax; height: 60vmax; transform: translate(-50%, -50%); background: radial-gradient(ellipse at center, rgb(var(--accent-rgb) / 0.3), transparent 62%); }
  .glow.beat { animation: breathe 5s ease-in-out infinite alternate; }
  @keyframes breathe { from { opacity: 0.55; transform: translate(-50%, -50%) scale(0.92); } to { opacity: 1; transform: translate(-50%, -50%) scale(1.06); } }
  .vig { position: absolute; inset: 0; background: radial-gradient(ellipse at 50% 50%, transparent 40%, rgb(0 0 0 / 0.65) 100%); }

  .viz { position: absolute; left: 0; right: 0; bottom: 0; height: 55vh; z-index: 1; opacity: 0.5; pointer-events: none; mix-blend-mode: screen; mask-image: linear-gradient(to top, #000 30%, transparent); }
  .viz.backdrop { top: 0; height: auto; mask-image: none; opacity: 0.4; }

  .corner { position: absolute; left: var(--gut); top: calc(var(--fs-top) + 6px); z-index: 3; display: flex; align-items: center; gap: 12px; max-width: min(34vw, 420px); pointer-events: none; }
  .cv { width: clamp(40px, 4.4vw, 64px); flex: none; border-radius: 10px; box-shadow: 0 8px 24px rgb(0 0 0 / 0.5); }
  .ct { min-width: 0; line-height: 1.25; }
  .t { font-weight: 700; font-size: clamp(12px, 1.05vw, 16px); color: var(--fs-fg); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .a { font-size: clamp(11px, 0.9vw, 14px); color: var(--fs-fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .stage { flex: 1; min-height: 0; position: relative; z-index: 2; overflow: hidden; padding: 0 clamp(16px, 8vw, 160px);
    -webkit-mask-image: linear-gradient(to bottom, transparent 0, #000 16%, #000 84%, transparent 100%); mask-image: linear-gradient(to bottom, transparent 0, #000 16%, #000 84%, transparent 100%); }
  .col { position: absolute; left: clamp(16px, 8vw, 160px); right: clamp(16px, 8vw, 160px); top: 0; transition: transform 650ms cubic-bezier(0.3, 0.8, 0.25, 1); will-change: transform; }

  .ln {
    font-family: var(--font-display); font-weight: 750; text-align: center; letter-spacing: -0.02em; line-height: 1.18;
    font-size: clamp(22px, 3.3vw, 54px); padding: 0.32em 8%; color: var(--fs-fg);
    opacity: calc(0.62 - var(--d) * 0.14); filter: blur(calc(var(--d) * 0.7px));
    transform: scale(0.94); transform-origin: center; transition: opacity 500ms, transform 600ms cubic-bezier(0.3, 0.8, 0.25, 1), filter 500ms;
    overflow-wrap: anywhere;
  }
  .ln.act { opacity: 1; filter: none; transform: scale(1.22); padding-block: 0.5em; }
  .ln.empty { min-height: 1.4em; }
  .note { opacity: 0.5; }

  .ws { text-wrap: balance; }
  .w {
    --dim: rgb(255 255 255 / 0.34);
    background: linear-gradient(90deg, var(--fs-fg) 0 calc(var(--p) * 100%), var(--dim) calc(var(--p) * 100% + 0.5%) 100%);
    -webkit-background-clip: text; background-clip: text; color: transparent; -webkit-text-fill-color: transparent;
    text-shadow: none;
    filter: drop-shadow(0 0 calc(var(--p) * 14px) rgb(var(--accent-rgb) / calc(var(--p) * 0.75)));
  }

  .intro { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); color: var(--fs-fg-3); animation: breathe 2.4s ease-in-out infinite alternate; }

  .plain { position: absolute; inset: 0; overflow-y: auto; padding: 18vh 0; text-align: center; scrollbar-width: none; }
  .plain p { font-size: clamp(16px, 1.8vw, 28px); line-height: 1.5; color: var(--fs-fg-2); }
  .msg { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 14px; color: var(--fs-fg-3); text-align: center; }
  .msg h1 { font-family: var(--font-display); font-size: clamp(26px, 4vw, 64px); color: var(--fs-fg); letter-spacing: -0.02em; }
  .msg p { font-size: clamp(14px, 1.4vw, 22px); }

  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(12px, 2.6vh, 28px); }

  @media (prefers-reduced-motion: reduce) {
    .glow.beat, .intro { animation: none; }
    .col, .ln { transition: none; }
    .ln { filter: none; }
  }
</style>
