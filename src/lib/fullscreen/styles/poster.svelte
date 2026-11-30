<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'poster',
    name: 'Poster',
    description: 'A bold typographic poster: giant title, duotone cover tile, Swiss grid, colours from the cover.',
    supportsLyrics: false,
    supportsVisualizer: false,
    order: 60,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls } from '../kit'
  import TrackArt from '../../components/art/TrackArt.svelte'

  let { fs }: { fs: FsProps } = $props()

  const p0 = $derived(fs.colors.palette[0] ?? fs.colors.accent)
  const p1 = $derived(fs.colors.palette[1] ?? fs.colors.palette[0] ?? fs.colors.accent)
  const title = $derived(fs.track?.title ?? 'Nothing playing')
  // Scale the type to the length of the title so short ones are enormous and long ones still fit.
  // Fit by the longest word (no mid-word breaks) and by total area (long titles shrink to fit).
  const size = $derived.by(() => {
    const n = Math.max(1, title.length)
    const longest = Math.max(1, ...title.split(/\s+/).map((w) => w.length))
    const byWord = 58 / (0.62 * longest)
    const byArea = Math.sqrt(1500 / (0.61 * n))
    return Math.max(4.2, Math.min(18, byWord, byArea))
  })
  const pct = $derived(Math.round(Math.min(1, Math.max(0, fs.progress || 0)) * 100))
  const trackNo = $derived(fs.track?.trackNo ? String(fs.track.trackNo).padStart(2, '0') : '00')

  function mmss(ms: number): string {
    const s = Math.max(0, Math.floor(ms / 1000))
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
  }

  const facts = $derived.by<[string, string][]>(() => {
    const t = fs.track
    if (!t) return []
    const rows: [string, string | null | undefined][] = [
      ["Album", t.album],
      ["Year", t.year ? String(t.year) : null],
      ["Genre", t.genre],
      ["Format", t.format ? t.format.toUpperCase() : null],
    ]
    return rows.filter((r): r is [string, string] => !!r[1])
  })
</script>

<div class="po" style:--p0={p0} style:--p1={p1}>
  <div class="paper" aria-hidden="true"></div>

  <header class="rail">
    <span>Now {fs.playing ? 'playing' : 'paused'}</span>
    <span class="grow"></span>
    <span class="tn">No. {trackNo}</span>
    <span>{mmss(fs.position)} / {mmss(fs.duration)}</span>
  </header>

  <main class="grid">
    <section class="type">
      {#key fs.track?.id}
        <h1 class="title" class:enter={!fs.reducedMotion} style:font-size={`min(${size.toFixed(2)}vw, ${(size * 1.5).toFixed(2)}vh)`}>{title}</h1>
      {/key}
      {#if fs.track}<p class="artist">{fs.track.artist}</p>{/if}
    </section>

    <aside class="side">
      <div class="tile">
        {#if fs.coverUrl}
          <img src={fs.coverUrl} alt="" draggable="false" />
        {:else}
          <div class="ph"><TrackArt seed={title} /></div>
        {/if}
        <i class="tint"></i>
      </div>
      <dl class="facts">
        {#each facts as [k, v] (k)}
          <div><dt>{k}</dt><dd>{v}</dd></div>
        {/each}
      </dl>
      {#if fs.next}
        <p class="next"><span>Next</span>{fs.next.title}</p>
      {/if}
    </aside>
  </main>

  <div class="bar" aria-hidden="true"><i style:width={`${pct}%`}></i></div>
  <footer class="bottom"><FsControls variant="minimal" /></footer>
</div>

<style>
  .po {
    position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top);
    --ink: #f4f1ea;
    background-color: color-mix(in srgb, var(--p0) 34%, #09090c);
    transition: background-color 900ms var(--ease);
    overflow: hidden;
  }
  .paper {
    position: absolute; inset: 0; pointer-events: none; opacity: 0.5; mix-blend-mode: soft-light;
    background-image:
      radial-gradient(circle at 1px 1px, rgb(255 255 255 / 0.5) 0.6px, transparent 0.8px);
    background-size: 5px 5px;
  }
  .rail {
    position: relative; z-index: 2; display: flex; gap: 28px; align-items: baseline;
    margin: 0 var(--gut); padding: 8px 0 10px; border-bottom: 2px solid var(--ink);
    font: 600 12px/1 var(--font-mono, monospace); letter-spacing: 0.14em; text-transform: uppercase; color: var(--ink);
  }
  .grow { flex: 1; }
  .tn { color: var(--p1); filter: brightness(1.6) saturate(1.2); }

  .grid {
    position: relative; z-index: 2; flex: 1; min-height: 0; margin: 0 var(--gut);
    display: grid; grid-template-columns: repeat(12, minmax(0, 1fr)); column-gap: clamp(12px, 1.6vw, 28px);
    padding: clamp(10px, 2.5vh, 28px) 0;
  }
  .type { grid-column: 1 / span 8; min-width: 0; min-height: 0; display: flex; flex-direction: column; justify-content: flex-end; }
  .title {
    font-family: var(--font-display); font-weight: 900; text-transform: uppercase; color: var(--ink);
    line-height: 0.86; letter-spacing: -0.045em; overflow-wrap: anywhere; hyphens: none;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 5; line-clamp: 5; overflow: hidden;
    margin-left: -0.04em; text-wrap: balance;
  }
  .title.enter { animation: rise 700ms var(--ease) both; }
  .artist {
    margin-top: clamp(10px, 2vh, 22px); padding-top: clamp(8px, 1.4vh, 16px); border-top: 2px solid var(--ink);
    font-family: var(--font-display); font-weight: 700; font-size: clamp(16px, 2.6vw, 44px); letter-spacing: -0.02em;
    text-transform: uppercase; color: color-mix(in srgb, var(--p0) 55%, #fff); white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }

  .side { grid-column: 9 / span 4; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: clamp(8px, 1.6vh, 18px); justify-content: flex-end; }
  .tile {
    position: relative; width: min(100%, 44vh); aspect-ratio: 1; align-self: flex-end; overflow: hidden; isolation: isolate;
    background: color-mix(in srgb, var(--p0) 80%, #fff); border-radius: 2px;
    box-shadow: 10px 10px 0 color-mix(in srgb, var(--p1) 70%, #000);
  }
  .tile img, .tile .ph { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; filter: grayscale(1) contrast(1.25); mix-blend-mode: multiply; }
  .tile .ph { display: grid; place-items: center; color: rgb(255 255 255 / 0.7); }
  /* the dark end of the duotone: lifts the blacks to a deep tint of the second colour */
  .tint { position: absolute; inset: 0; background: color-mix(in srgb, var(--p1) 38%, #05050a); mix-blend-mode: lighten; pointer-events: none; }

  .facts { width: min(100%, 44vh); align-self: flex-end; margin-top: 6px; font: 600 12px/1.2 var(--font-mono, monospace); letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink); }
  .facts div { display: flex; gap: 12px; justify-content: space-between; padding: 6px 0; border-top: 1px solid rgb(244 241 234 / 0.45); }
  .facts dt { opacity: 0.6; flex: none; }
  .facts dd { margin: 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: right; }
  .next { width: min(100%, 44vh); align-self: flex-end; font-size: 13px; font-weight: 600; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; border-top: 2px solid var(--ink); padding-top: 8px; }
  .next span { margin-right: 10px; font: 600 11px var(--font-mono, monospace); letter-spacing: 0.14em; text-transform: uppercase; opacity: 0.6; }

  .bar { position: relative; z-index: 2; height: 6px; margin: 0 var(--gut); background: rgb(244 241 234 / 0.2); }
  .bar i { display: block; height: 100%; background: var(--ink); transition: width 400ms linear; }
  .bottom { position: relative; z-index: 3; padding: 6px var(--gut) clamp(14px, 3vh, 30px); }

  @keyframes rise { from { opacity: 0; transform: translateY(5%); } to { opacity: 1; transform: none; } }
  @media (max-width: 760px) {
    .type { grid-column: 1 / -1; }
    .side { display: none; }
  }
  @media (prefers-reduced-motion: reduce) { .po, .bar i { transition: none; } }
</style>
