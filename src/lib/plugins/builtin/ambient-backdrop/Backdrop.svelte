<script lang="ts">
  import { fade } from 'svelte/transition'
  import type { PluginApi } from '../../types'
  import { coverSrc, gradientFor } from '../../../util/cover'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ intensity: number; blur: number; drift: boolean; onlyWhilePlaying: boolean }> } = $props()

  const reduced = prefersReducedMotion()
  const track = $derived(api.player.current)
  const url = $derived(coverSrc(track?.coverUrl ?? track?.coverPath ?? null))
  const bg = $derived(!track ? null : url ? `url("${url}")` : gradientFor(track.title + track.artist))
  const key = $derived(track ? `${track.id}|${url ?? ''}` : '')
  const alpha = $derived(Math.min(100, Math.max(0, Number(settings.intensity) || 40)) / 100)
  const blur = $derived(Math.min(160, Math.max(0, Number(settings.blur) || 80)))
  const animate = $derived(settings.drift && !reduced)
  const running = $derived(!settings.onlyWhilePlaying || api.player.playing)
  const ms = reduced ? 0 : 1400
</script>

<div class="amb" style:--a={alpha} style:--blur="{blur}px" class:paused={!running} class:anim={animate}>
  {#key key}
    {#if bg}
      <div class="stack" in:fade={{ duration: ms }} out:fade={{ duration: ms }}>
        <div class="blob b1" style:background={bg}></div>
        <div class="blob b2" style:background={bg}></div>
      </div>
    {/if}
  {/key}
  <div class="veil"></div>
</div>

<style>
  .amb { position: absolute; inset: 0; opacity: var(--a); contain: strict; }
  .stack { position: absolute; inset: 0; }
  .blob { position: absolute; background-size: cover; background-position: center; filter: blur(var(--blur)) saturate(1.7); will-change: transform; }
  .b1 { inset: -25% -15% 10% -15%; opacity: 0.95; }
  .b2 { inset: 25% -20% -30% 20%; opacity: 0.7; transform: scaleX(-1); }
  .anim .b1 { animation: drift-a 46s ease-in-out infinite alternate; }
  .anim .b2 { animation: drift-b 58s ease-in-out infinite alternate; }
  .paused .blob { animation-play-state: paused; }
  /* Keeps text readable: fades the wash toward the page background at the edges. */
  .veil { position: absolute; inset: 0; background: radial-gradient(120% 90% at 50% 20%, transparent 30%, var(--bg) 100%); opacity: 0.55; }
  @keyframes drift-a { from { transform: translate3d(-4%, -3%, 0) scale(1.05) rotate(-2deg); } to { transform: translate3d(5%, 4%, 0) scale(1.22) rotate(3deg); } }
  @keyframes drift-b { from { transform: scaleX(-1) translate3d(4%, 3%, 0) scale(1.1); } to { transform: scaleX(-1) translate3d(-6%, -4%, 0) scale(1.25) rotate(-3deg); } }
</style>
