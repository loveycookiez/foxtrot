<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'simple',
    name: 'Simple',
    description: 'Calm and minimal: softly blurred cover, art, title and the essentials.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 10,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, FsArt, Visualizer } from '../kit'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()
  const ring = $derived(fs.vizOn && fs.vizPlacement === 'ring')
  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')
</script>

<div class="sm" class:lyr={fs.lyricsOn}>
  <div class="bd" aria-hidden="true">
    <div class="sbg" style:background-image={fs.coverUrl ? `url("${fs.coverUrl}")` : 'none'}></div>
    <div class="sveil"></div>
  </div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    <section class="info">
      {#if fs.track}
        <FsArt track={fs.track} ring={ring ? fs.vizStyle : null} radius={16} playing={fs.playing} />
        <div class="meta">
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}</p>
        </div>
      {:else}
        <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
      {/if}
    </section>
    {#if fs.lyricsOn}
      <section class="lyr-col"><FsLyrics /></section>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="minimal" /></footer>
</div>

<style>
  .sm { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); --cs: min(34vh, 30vw); }
  .sm.lyr { --cs: min(28vh, 24vw); }
  .bd { position: absolute; inset: 0; overflow: hidden; z-index: 0; }
  .sbg { position: absolute; inset: -10%; background-size: cover; background-position: center; filter: blur(70px) saturate(1.2); transform: scale(1.1); opacity: 0.55; }
  .sveil { position: absolute; inset: 0; background: linear-gradient(to bottom, rgb(8 8 12 / 0.55), rgb(8 8 12 / 0.9)); }
  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 22vh; z-index: 1; opacity: 0.45; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.3; mask-image: none; }

  .stage { flex: 1; min-height: 0; min-width: 0; display: grid; grid-template-columns: minmax(0, 1fr); align-items: center; gap: clamp(20px, 4vw, 72px); padding: 0 var(--gut); position: relative; z-index: 2; }
  .lyr .stage { grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); }
  .info { display: flex; flex-direction: column; align-items: center; gap: clamp(10px, 2.4vh, 28px); min-width: 0; min-height: 0; text-align: center; }
  .meta { min-width: 0; max-width: 100%; }
  .title { font-family: var(--font-display); font-size: clamp(22px, 2.8vw, 44px); line-height: 1.08; letter-spacing: -0.025em; font-weight: 700; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .artist { font-size: clamp(14px, 1.5vw, 22px); color: var(--fs-fg-2); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lyr .title { font-size: clamp(20px, 2.2vw, 32px); }
  .lyr-col { position: relative; z-index: 2; height: 100%; min-height: 0; min-width: 0; }
  .nothing { display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }
  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 32px); }
</style>
