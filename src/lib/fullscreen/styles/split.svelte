<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'split',
    name: 'Split',
    description: 'Magazine split screen: full-height cover on the left, big type, lyrics and the up-next list on the right.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 80,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, Visualizer, Cover, gradientFor } from '../kit'
  import { playerStore } from '../../stores/player.svelte'
  import { fmtTime } from '../../util/format'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  const upNext = $derived.by(() => {
    const q = playerStore.s.queue
    const i = playerStore.s.queueIndex
    if (!q.length) return []
    const start = i == null ? 0 : i + 1
    return q.slice(start, start + 6)
  })
  const strip = $derived(fs.vizOn && fs.vizPlacement === 'strip')
</script>

<div class="sp" class:lyr={fs.lyricsOn}>
  <aside class="left" aria-hidden="true">
    <div class="img" style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : gradientFor(fs.track?.title ?? 'x')}></div>
    <div class="edge"></div>
    {#if fs.vizOn && fs.vizPlacement !== 'strip'}
      <div class="lviz"><Visualizer style={fs.vizStyle} /></div>
    {/if}
  </aside>

  <main class="right">
    {#if fs.track}
      <header class="head">
        <p class="kicker"><i class="dot" class:on={fs.playing}></i>{fs.playing ? 'Now playing' : 'Paused'}{#if fs.track.year} <span>/ {fs.track.year}</span>{/if}</p>
        <h1 class="title">{fs.track.title}</h1>
        <p class="artist">{fs.track.artist}</p>
        {#if fs.track.album}<p class="album">{fs.track.album}</p>{/if}
      </header>

      <div class="body">
        {#if fs.lyricsOn}
          <section class="lyrics"><FsLyrics /></section>
        {/if}
        {#if upNext.length}
          <section class="next">
            <h2>Up next</h2>
            <ol>
              {#each upNext as t, i (t.id + ':' + i)}
                <li>
                  <span class="n">{String(i + 1).padStart(2, '0')}</span>
                  <span class="cv"><Cover path={t.coverPath} title={t.title} fill radius={4} /></span>
                  <span class="tx"><b>{t.title}</b><em>{t.artist}</em></span>
                  <span class="d">{fmtTime(t.durationMs)}</span>
                </li>
              {/each}
            </ol>
          </section>
        {/if}
      </div>
    {:else}
      <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
    {/if}

    <footer class="bottom"><FsControls variant="full" showNext={false} /></footer>
  </main>

  {#if strip}
    <div class="vizstrip"><Visualizer style={fs.vizStyle} /></div>
  {/if}
</div>

<style>
  .sp { position: absolute; inset: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); background: #0a0a0e; }
  .left { position: relative; overflow: hidden; min-width: 0; }
  .img { position: absolute; inset: 0; background-size: cover; background-position: center; transform: scale(1.02); transition: background-image 600ms; will-change: transform; animation: kb 60s ease-in-out infinite alternate; }
  @keyframes kb { to { transform: scale(1.12) translate3d(-1.5%, 1%, 0); } }
  .edge { position: absolute; inset: 0; background: linear-gradient(to right, transparent 70%, rgb(10 10 14 / 0.6)), linear-gradient(to bottom, rgb(0 0 0 / 0.35), transparent 22%); }
  .lviz { position: absolute; inset: 0; opacity: 0.55; pointer-events: none; mix-blend-mode: screen; }

  .right { position: relative; z-index: 2; min-width: 0; min-height: 0; display: flex; flex-direction: column; padding: calc(var(--fs-top) + 2vh) var(--gut) 0 clamp(24px, 3.4vw, 64px); background: linear-gradient(135deg, rgb(var(--accent-rgb) / 0.12), transparent 55%), #0a0a0e; }
  .head { flex: none; min-width: 0; }
  .kicker { display: flex; align-items: center; gap: 0.6em; font-size: clamp(11px, 1vw, 14px); letter-spacing: 0.22em; text-transform: uppercase; color: var(--accent); font-weight: 650; }
  .kicker span { color: var(--fs-fg-3); letter-spacing: 0.12em; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--fs-fg-3); }
  .dot.on { background: var(--accent); box-shadow: 0 0 10px var(--accent); animation: blink 1.6s ease-in-out infinite; }
  @keyframes blink { 50% { opacity: 0.45; } }
  .title { font-family: var(--font-display); font-size: clamp(30px, 5.2vw, 88px); line-height: 1.02; letter-spacing: -0.035em; font-weight: 800; margin-top: 0.25em; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .lyr .title { font-size: clamp(26px, 3.6vw, 60px); -webkit-line-clamp: 2; line-clamp: 2; }
  .artist { font-size: clamp(16px, 2.2vw, 34px); color: var(--fs-fg); margin-top: 0.35em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
  .album { font-size: clamp(12px, 1.2vw, 18px); color: var(--fs-fg-3); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-style: italic; }

  .body { flex: 1; min-height: 0; min-width: 0; display: flex; gap: clamp(16px, 2.4vw, 40px); margin-top: clamp(10px, 2.4vh, 28px); }
  .lyrics { flex: 1.3; min-width: 0; min-height: 0; border-left: 2px solid rgb(var(--accent-rgb) / 0.5); padding-left: clamp(8px, 1.2vw, 20px); text-align: left; }
  .next { flex: 1; min-width: 0; min-height: 0; overflow: hidden; align-self: flex-end; max-height: 100%; }
  .lyr .next { flex: 0.9; }
  .next h2 { font-size: clamp(11px, 0.9vw, 13px); letter-spacing: 0.22em; text-transform: uppercase; color: var(--fs-fg-3); font-weight: 650; padding-bottom: 8px; border-bottom: 1px solid var(--fs-chip); margin-bottom: 4px; }
  ol { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 2.2em 2.4em minmax(0, 1fr) auto; align-items: center; gap: 10px; padding: 6px 0; border-bottom: 1px solid var(--fs-chip); min-width: 0; }
  .n { font-family: var(--font-mono); font-size: 12px; color: var(--fs-fg-3); }
  .cv { width: 2.4em; height: 2.4em; display: block; }
  .tx { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .tx b { font-weight: 600; font-size: clamp(12px, 1.05vw, 15px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx em { font-style: normal; font-size: clamp(11px, 0.9vw, 13px); color: var(--fs-fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .d { font-size: 12px; color: var(--fs-fg-3); font-variant-numeric: tabular-nums; }
  .nothing { margin: auto; display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }

  .bottom { flex: none; position: relative; z-index: 3; padding: clamp(8px, 1.6vh, 18px) 0 clamp(14px, 3vh, 32px); margin-top: auto; }

  .vizstrip { position: absolute; left: 50%; right: 0; bottom: 0; height: 22vh; z-index: 1; opacity: 0.5; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }

  @media (max-width: 760px) { .sp { grid-template-columns: 1fr; } .left { display: none; } .right { padding-left: var(--gut); } .next { display: none; } }
  @media (prefers-reduced-motion: reduce) { .img, .dot.on { animation: none; } }
</style>
