<script lang="ts">
  import { FastForward } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import type { Rx } from '../shared/rx.svelte'
  import { fmtTime } from '../../../util/format'

  let { api, view, mark, clear, skipNow }: {
    api: PluginApi
    view: Rx<{ id: number | null; point: number | null }>
    mark: () => void
    clear: () => void
    skipNow: () => void
  } = $props()

  const has = $derived(view.value.point !== null)
  const ahead = $derived(has && api.player.position < (view.value.point ?? 0) - 500)
  const title = $derived(
    !api.player.current ? 'Skip intro'
      : ahead ? `Skip to ${fmtTime(view.value.point)} (right-click to forget)`
      : has ? `Skip point at ${fmtTime(view.value.point)}. Click to move it here (right-click to forget)`
      : 'Mark where the intro ends (Alt+I by default)',
  )
  function click() { if (ahead) skipNow(); else mark() }
</script>

<button
  class="icon-btn si"
  class:has
  class:ahead
  {title}
  aria-label="Skip intro"
  disabled={!api.player.current}
  onclick={click}
  oncontextmenu={(e) => { e.preventDefault(); if (has) clear() }}
>
  <FastForward size={16} />
  {#if has}<span class="dot"></span>{/if}
</button>

<style>
  .si { position: relative; }
  .si.has { color: var(--accent); }
  .dot { position: absolute; top: 5px; right: 5px; width: 5px; height: 5px; border-radius: 50%; background: var(--accent); }
  .si.ahead .dot { animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { transform: scale(1.7); opacity: 0.5; } }
  @media (prefers-reduced-motion: reduce) { .si.ahead .dot { animation: none; } }
</style>
