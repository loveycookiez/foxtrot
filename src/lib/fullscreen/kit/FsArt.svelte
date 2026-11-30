<script lang="ts">
  /**
   * Cover art for fullscreen styles. With `ring` (a visualizer whose placement is 'ring'), the
   * visualizer is drawn around a round cover. Size it with the CSS width of the parent or `size`.
   */
  import Cover from '../../components/Cover.svelte'
  import Visualizer from '../../components/Visualizer.svelte'
  import type { Track } from '../../api'

  let { track, size = 'var(--cs, 40vh)', radius = 24, ring = null, pulse = true, playing = false }:
    { track: Track; size?: string; radius?: number; ring?: string | null; pulse?: boolean; playing?: boolean } = $props()
</script>

<div class="cw" style:width={size} style:height={size} style:margin-block={ring ? `calc(${size} * 0.2)` : null}>
  {#if ring}<div class="rv"><Visualizer style={ring} /></div>{/if}
  <div class="art" class:pulse={pulse && playing}><Cover path={track.coverPath} title={track.title} fill {radius} round={!!ring} /></div>
</div>

<style>
  .cw { position: relative; flex: none; }
  .rv { position: absolute; inset: -30%; z-index: 0; }
  .art { position: relative; z-index: 1; width: 100%; filter: drop-shadow(0 28px 60px rgb(0 0 0 / 0.55)); transform: scale(0.95); transition: transform 600ms var(--ease); }
  .art.pulse { transform: scale(1); }
  @media (prefers-reduced-motion: reduce) { .art { transition: none; } }
</style>
