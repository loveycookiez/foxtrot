<script lang="ts">
  import { Quote } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import { createLyricsTracker, prefersReducedMotion } from '../shared/lyrics.svelte'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ width: number; accent: boolean; hideEmpty: boolean }> } = $props()

  // svelte-ignore state_referenced_locally
  const lyr = createLyricsTracker(api)
  const reduced = prefersReducedMotion()

  let box = $state<HTMLElement>()
  let txt = $state<HTMLElement>()
  let shift = $state(0)
  let dur = $state(0)

  const text = $derived(lyr.current)
  const visible = $derived(!!api.player.current && (lyr.has || !settings.hideEmpty))

  // Measure after each line change; scroll sideways only when the line does not fit.
  $effect(() => {
    text
    shift = 0
    if (reduced) return
    const raf = requestAnimationFrame(() => {
      if (!box || !txt) return
      const over = txt.scrollWidth - box.clientWidth
      if (over > 6) { shift = over + 8; dur = Math.min(8, Math.max(2.5, over / 45)) }
    })
    return () => cancelAnimationFrame(raf)
  })
</script>

{#if visible}
  <div class="tk" class:accent={settings.accent} style:max-width="{settings.width}px" title={text}>
    <Quote size={12} class="q" />
    <div class="box" bind:this={box} class:fade={shift > 0}>
      {#key lyr.index}
        <span class="line" class:still={reduced} class:scroll={shift > 0} bind:this={txt} style:--shift="-{shift}px" style:--dur="{dur}s">
          {#if lyr.has}{text || '♪'}{:else}<em>No synced lyrics</em>{/if}
        </span>
      {/key}
    </div>
  </div>
{/if}

<style>
  .tk { display: inline-flex; align-items: center; gap: 6px; min-width: 0; height: 26px; padding: 0 10px; border-radius: var(--radius-pill); background: var(--surface); color: var(--text-2); font-size: 12.5px; }
  .tk.accent { color: var(--accent); background: var(--accent-soft); }
  .tk :global(.q) { flex: none; opacity: 0.7; }
  .box { overflow: hidden; min-width: 0; white-space: nowrap; }
  .box.fade { mask-image: linear-gradient(90deg, #000 85%, transparent); -webkit-mask-image: linear-gradient(90deg, #000 85%, transparent); }
  .line { display: inline-block; animation: in 360ms var(--ease, ease) both; font-weight: 600; }
  .line.still { animation: none; }
  .line.scroll { animation: in 360ms var(--ease, ease) both, pan var(--dur) linear 700ms forwards; }
  .line :global(em) { font-style: normal; opacity: 0.7; font-weight: 500; }
  @keyframes in { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: none; } }
  @keyframes pan { to { transform: translateX(var(--shift)); } }
  @media (prefers-reduced-motion: reduce) { .line, .line.scroll { animation: none; } .line { max-width: 100%; overflow: hidden; text-overflow: ellipsis; vertical-align: top; } }
</style>
