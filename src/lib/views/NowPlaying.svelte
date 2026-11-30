<script lang="ts">
  import Cover from '../components/Cover.svelte'
  import LyricsView from '../components/LyricsView.svelte'
  import Empty from '../components/Empty.svelte'
  import Visualizer from '../components/Visualizer.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { router, nav } from '../stores/router.svelte'
  import { layout } from '../stores/layout.svelte'
  import { coverSrc, gradientFor } from '../util/cover'
  import { toggleFavorite } from '../actions'
  import { toggleFullscreen } from '../fullscreen'
  import { ui } from '../stores/ui.svelte'
  import { getVisualizer } from '../visualizers/registry'
  import { ChevronDown, Heart, Pencil, Music, Maximize, Search } from '@lucide/svelte'

  const t = $derived(p.current)
  const bg = $derived(coverSrc(t?.coverPath))
  const viz = $derived(layout.d.vizEnabled)
  const placement = $derived(getVisualizer(layout.d.vizStyle)?.placement ?? 'strip')
  /** 'ring' visualizers are drawn around a round cover. */
  const radial = $derived(viz && placement === 'ring')
  const backdrop = $derived(viz && placement === 'backdrop')
</script>

<div class="np">
  <div class="bg" style:background-image={bg ? `url("${bg}")` : gradientFor(t?.title ?? 'x')}></div>
  <div class="veil"></div>
  {#if backdrop && t}<div class="vbd" aria-hidden="true"><Visualizer style={layout.d.vizStyle} /></div>{/if}
  <button class="icon-btn back" onclick={() => router.back()} aria-label="Close now playing" title="Back"><ChevronDown size={22} /></button>
  <div class="tools">
    <button class="icon-btn" onclick={() => (ui.lyricsSearch = true)} disabled={!t} aria-label="Search lyrics" title="Search lyrics"><Search size={18} /></button>
    <button class="icon-btn" onclick={() => void toggleFullscreen()} aria-label="Fullscreen player" title="Fullscreen (F)"><Maximize size={18} /></button>
  </div>
  {#if !t}
    <div class="z"><Empty icon={Music} title="Nothing is playing" text="Pick a song from your library to see it here." /></div>
  {:else}
    <div class="grid z">
      <div class="left">
        <div class="cw" class:radial>
          {#if radial}<div class="rv"><Visualizer style={layout.d.vizStyle} /></div>{/if}
          <div class="art" class:pulse={p.playing}><Cover path={t.coverPath} title={t.title} fill radius={22} round={radial} /></div>
        </div>
        <div class="tt">
          <div class="mm">
            <h1 class="ellip">{t.title}</h1>
            <button class="ar link ellip" onclick={() => nav.artist(t.artist)}>{t.artist}</button>
            {#if t.album}<button class="al link dim ellip" onclick={() => nav.album(t.albumArtist ?? t.artist, t.album!)}>{t.album}</button>{/if}
          </div>
          <button class="icon-btn" class:on={t.favorite} onclick={() => void toggleFavorite(t)} aria-label="Favorite"><Heart size={22} fill={t.favorite ? 'currentColor' : 'none'} /></button>
          <button class="icon-btn" onclick={() => (ui.tagEditor = t)} aria-label="Edit info"><Pencil size={18} /></button>
        </div>
        {#if viz && !radial && !backdrop}<div class="strip"><Visualizer style={layout.d.vizStyle} /></div>{/if}
      </div>
      <div class="right"><LyricsView big /></div>
    </div>
  {/if}
</div>

<style>
  .np { position: relative; height: 100%; overflow: hidden; }
  .bg { position: absolute; inset: -60px; background-size: cover; background-position: center; filter: blur(70px) saturate(1.5); opacity: 0.55; transform: scale(1.2); transition: background-image 600ms; }
  .veil { position: absolute; inset: 0; background: linear-gradient(to bottom, rgb(0 0 0 / 0.15), var(--bg) 110%); }
  :global([data-mode='light']) .veil { background: linear-gradient(to bottom, rgb(255 255 255 / 0.5), var(--bg) 110%); }
  .z { position: relative; height: 100%; }
  .vbd { position: absolute; inset: 0; opacity: 0.45; pointer-events: none; }
  .back { position: absolute; top: 14px; left: 18px; z-index: 5; background: var(--surface-2); }
  .tools { position: absolute; top: 14px; right: 18px; z-index: 5; display: flex; gap: 6px; }
  .tools .icon-btn { background: var(--surface-2); }
  .grid { display: grid; grid-template-columns: minmax(0, 42%) minmax(0, 1fr); gap: clamp(20px, 3.5vw, 48px); padding: 56px clamp(20px, 4vw, 56px) 24px; align-items: center; }
  .left { display: flex; flex-direction: column; gap: 18px; max-width: 460px; width: 100%; min-width: 0; justify-self: center; }
  .cw { position: relative; width: min(100%, 52vh); align-self: center; }
  .rv { position: absolute; inset: -30%; z-index: 0; }
  .art { position: relative; z-index: 1; filter: drop-shadow(var(--shadow-cover)); transition: transform 500ms var(--ease); transform: scale(0.94); }
  .art.pulse { transform: scale(1); }
  .cw.radial { width: min(70%, 40vh); margin: 10% 0; }
  .tt { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .mm { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; }
  h1 { font-size: clamp(20px, 2.4vw, 28px); letter-spacing: var(--display-tracking); max-width: 100%; }
  .ar { font-size: 17px; color: var(--text-2); max-width: 100%; text-align: left; }
  .al { font-size: 13px; max-width: 100%; text-align: left; }
  .strip { height: 64px; width: 100%; opacity: 0.9; }
  .right { height: 100%; min-height: 0; min-width: 0; max-height: calc(100vh - var(--titlebar-h) - var(--player-h) - 60px); }
  @media (max-width: 1000px) { .grid { grid-template-columns: minmax(0, 1fr); overflow-y: auto; align-content: start; } .right { height: 380px; } .left { max-width: 360px; } }
</style>
