<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'mosaic',
    name: 'Mosaic',
    description: 'A wall of your library covers slowly drifting, with the current cover big in front.',
    supportsLyrics: false,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 65,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsArt, Visualizer, coverSrc, gradientFor } from '../kit'
  import { lib } from '../../stores/library.svelte'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  const COLS = 6
  const MIN_PER_COL = 8
  const MAX_TILES = 60

  interface Tile { key: string; src: string | null; title: string }

  function rng(seed: number) {
    return () => {
      seed = (seed + 0x6d2b79f5) | 0
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296
    }
  }

  // One tile per album. Depends on the library only, so a track change never reshuffles the wall.
  const columns = $derived.by<Tile[][]>(() => {
    const seen = new Set<string>()
    const withArt: Tile[] = []
    const without: Tile[] = []
    for (const t of lib.tracks) {
      const key = `${t.albumArtist ?? t.artist}|${t.album ?? t.title}`
      if (seen.has(key)) continue
      seen.add(key)
      const src = coverSrc(t.coverPath)
      ;(src ? withArt : without).push({ key, src, title: t.album ?? t.title })
    }
    // Real covers first; gradient placeholders only when there are too few covers to fill a wall.
    let pool = withArt.length >= COLS ? withArt : [...withArt, ...without]
    if (pool.length === 0) pool = Array.from({ length: COLS * 3 }, (_, i) => ({ key: 'p' + i, src: null, title: 'Album ' + i }))
    const rand = rng(pool.length * 7919 + 13)
    for (let i = pool.length - 1; i > 0; i--) {
      const j = Math.floor(rand() * (i + 1))
      ;[pool[i], pool[j]] = [pool[j], pool[i]]
    }
    pool = pool.slice(0, MAX_TILES)
    const cols: Tile[][] = Array.from({ length: COLS }, () => [])
    pool.forEach((t, i) => cols[i % COLS].push(t))
    return cols.map((c, ci) => {
      const out: Tile[] = []
      for (let i = 0; out.length < Math.max(MIN_PER_COL, c.length); i++) out.push(c[i % c.length] ?? pool[(ci + i) % pool.length])
      return out
    })
  })

  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')
  const ring = $derived(fs.vizOn && fs.vizPlacement === 'ring')
  const anim = $derived(!fs.reducedMotion)
</script>

<div class="mo" class:paused={!fs.playing}>
  <div class="wall" aria-hidden="true">
    {#each columns as col, ci (ci)}
      <div class="col" class:run={anim} class:rev={ci % 2 === 1} style:--dur={`${150 + ci * 26}s`} style:--delay={`-${ci * 37}s`} style:--off={`${(ci % 3) * -9}%`}>
        {#each [0, 1] as copy (copy)}
          {#each col as t, i (`${copy}-${i}`)}
            <div class="tile">
              {#if t.src}
                <img src={t.src} alt="" loading="lazy" decoding="async" draggable="false" />
              {:else}
                <div class="ph" style:background={gradientFor(t.title)}></div>
              {/if}
            </div>
          {/each}
        {/each}
      </div>
    {/each}
  </div>
  <div class="scrim" aria-hidden="true"></div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    {#if fs.track}
      <div class="hero">
        {#key fs.track.id}
          <div class="art" class:enter={anim}><FsArt track={fs.track} ring={ring ? fs.vizStyle : null} radius={14} playing={fs.playing} /></div>
        {/key}
        <div class="meta">
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}{#if fs.track.album}<span> · {fs.track.album}</span>{/if}</p>
        </div>
      </div>
    {:else}
      <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="minimal" /></footer>
</div>

<style>
  .mo { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); overflow: hidden; --cs: min(42vh, 34vw); background: #08080b; }
  .wall { position: absolute; inset: -4% -3%; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: clamp(8px, 1.1vw, 18px); transform: rotate(-4deg) scale(1.12); opacity: 0.6; }
  .col { display: flex; flex-direction: column; will-change: transform; transform: translateY(var(--off)); }
  .col.run { animation: pan var(--dur) linear var(--delay) infinite; }
  .col.run.rev { animation-direction: reverse; }
  .paused .col.run { animation-play-state: paused; }
  .tile { padding-bottom: clamp(8px, 1.1vw, 18px); flex: none; }
  .tile img, .tile .ph { display: block; width: 100%; aspect-ratio: 1; object-fit: cover; border-radius: 6px; background: var(--surface-2); box-shadow: 0 6px 20px rgb(0 0 0 / 0.45); }

  .scrim { position: absolute; inset: 0; background:
    radial-gradient(ellipse 60% 55% at 50% 48%, rgb(6 6 10 / 0.88), rgb(6 6 10 / 0.35) 75%, transparent),
    linear-gradient(to bottom, rgb(6 6 10 / 0.55), transparent 22%, transparent 60%, rgb(6 6 10 / 0.9)); }
  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 22vh; z-index: 1; opacity: 0.5; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.3; mask-image: none; }

  .stage { position: relative; z-index: 2; flex: 1; min-height: 0; display: grid; place-items: center; padding: 0 var(--gut); }
  .hero { display: flex; flex-direction: column; align-items: center; gap: clamp(12px, 2.6vh, 30px); max-width: min(760px, 100%); text-align: center; }
  .art { position: relative; outline: 1px solid rgb(255 255 255 / 0.14); outline-offset: 10px; border-radius: 18px; box-shadow: 0 0 120px rgb(var(--accent-rgb) / 0.28); }
  .art.enter { animation: pop 700ms var(--ease) both; }
  .meta { min-width: 0; max-width: 100%; }
  .title { font-family: var(--font-display); font-size: clamp(22px, 3vw, 46px); font-weight: 700; line-height: 1.08; letter-spacing: -0.025em; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; text-shadow: 0 2px 24px rgb(0 0 0 / 0.6); }
  .artist { margin-top: 0.35em; font-size: clamp(14px, 1.5vw, 22px); color: var(--fs-fg-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .artist span { color: var(--fs-fg-3); }
  .nothing { display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }
  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 30px); }

  /* the column holds its tiles twice, so moving by half its height loops seamlessly */
  @keyframes pan { from { transform: translateY(0); } to { transform: translateY(-50%); } }
  @keyframes pop { from { opacity: 0; transform: scale(0.94); } to { opacity: 1; transform: none; } }
  @media (max-width: 700px) { .wall { grid-template-columns: repeat(4, minmax(0, 1fr)); } .col:nth-child(n + 5) { display: none; } }
</style>
