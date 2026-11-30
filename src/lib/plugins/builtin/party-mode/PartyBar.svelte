<script lang="ts">
  import { PartyPopper, MonitorPlay } from '@lucide/svelte'
  import type { Rx } from '../shared/rx.svelte'
  import type { PartyView } from '../party-mode'

  let { view, toggle, showBig }: { view: Rx<PartyView>; toggle: () => void; showBig: () => void } = $props()
  const on = $derived(view.value.on)
</script>

<div class="pb">
  <button class="icon-btn party" class:on title={on ? 'Party mode is on (click to stop)' : 'Start party mode'} aria-label="Party mode" aria-pressed={on} onclick={toggle}>
    <PartyPopper size={16} />
  </button>
  {#if on && !view.value.big}
    <button class="icon-btn" title="Open the big-screen view" aria-label="Open the big-screen view" onclick={showBig}>
      <MonitorPlay size={16} />
    </button>
  {/if}
</div>

<style>
  .pb { display: inline-flex; align-items: center; gap: 2px; }
  .party.on { color: var(--accent); background: var(--accent-soft); }
  .party.on :global(svg) { animation: wobble 1.8s ease-in-out infinite; transform-origin: 20% 80%; }
  @keyframes wobble { 0%, 100% { transform: rotate(0); } 50% { transform: rotate(-14deg) scale(1.08); } }
  @media (prefers-reduced-motion: reduce) { .party.on :global(svg) { animation: none; } }
</style>
