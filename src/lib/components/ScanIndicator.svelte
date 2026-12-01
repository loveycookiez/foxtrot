<script lang="ts">
  import { scan } from '../stores/scan.svelte'
  import { RefreshCw } from '@lucide/svelte'
  let { block = false }: { block?: boolean } = $props()
</script>

{#if scan.running}
  <div class="scan" class:block role="status" aria-live="polite">
    <RefreshCw size={13} class="spin" />
    <span class="lb ellip">{scan.label}</span>
    {#if scan.progress !== null}<span class="bar"><i style:width={scan.progress * 100 + '%'}></i></span>{/if}
  </div>
{/if}

<style>
  .scan { display: inline-flex; align-items: center; gap: 8px; padding: 0 12px; height: 28px; border-radius: var(--radius-pill); background: var(--accent-soft); color: var(--accent); font-size: 12.5px; font-weight: 600; max-width: 100%; }
  .scan.block { display: flex; justify-content: center; height: auto; padding: 10px 14px; }
  .lb { min-width: 0; }
  .bar { width: 64px; height: 4px; border-radius: 2px; background: var(--surface-3); overflow: hidden; flex: none; }
  .bar i { display: block; height: 100%; background: var(--accent); transition: width 200ms linear; }
  :global(.spin) { animation: scanspin 1.2s linear infinite; }
  @keyframes scanspin { to { transform: rotate(360deg); } }
</style>
