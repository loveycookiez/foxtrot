<script lang="ts">
  import type { Snippet } from 'svelte'
  let { label, desc = '', children, stack = false }: { label: string; desc?: string; children: Snippet; stack?: boolean } = $props()
</script>

<div class="r" class:stack>
  <div class="l"><div class="lb">{label}</div>{#if desc}<div class="ds dim">{desc}</div>{/if}</div>
  <div class="c">{@render children()}</div>
</div>

<style>
  .r { display: flex; align-items: center; justify-content: space-between; gap: 24px; padding: 14px 0; border-bottom: var(--border-w) solid var(--border); }
  .r:last-child { border-bottom: 0; }
  .r.stack { flex-direction: column; align-items: stretch; gap: 10px; }
  .l { min-width: 0; flex: 1; }
  .lb { font-weight: 600; font-size: 13.5px; }
  .ds { font-size: 12.5px; margin-top: 2px; max-width: 560px; }
  .c { display: flex; align-items: center; gap: 10px; flex: none; }
  .stack .c { flex: 1; }
  .c :global(.input) { min-width: 200px; }
</style>
