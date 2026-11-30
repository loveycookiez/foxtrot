<script lang="ts" generics="T">
  import type { Snippet } from 'svelte'
  import { layout } from '../stores/layout.svelte'

  /** Responsive wrapping grid of cards that shows `rows` rows and a "Show all" toggle. Never scrolls sideways. */
  let { items, rows = 2, min = 150, gap = 8, children, empty }:
    { items: T[]; rows?: number; min?: number; gap?: number; children: Snippet<[T, number]>; empty?: Snippet } = $props()

  let w = $state(0)
  let all = $state(false)
  /** Card size follows the layout's cover scale. */
  const m = $derived(Math.round(min * layout.d.coverScale))
  const cols = $derived(Math.max(1, Math.floor((w + gap) / (m + gap))))
  const limit = $derived(all ? items.length : cols * rows)
  const shown = $derived(items.slice(0, limit))
</script>

<div class="cg" style:--min={m + 'px'} style:--gap={gap + 'px'} bind:clientWidth={w}>
  {#each shown as it, i}{@render children(it, i)}{:else}{#if empty}{@render empty()}{/if}{/each}
</div>
{#if items.length > cols * rows}
  <button class="more" onclick={() => (all = !all)}>{all ? 'Show less' : `Show all ${items.length}`}</button>
{/if}

<style>
  .cg { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--min), 1fr)); gap: var(--gap); min-width: 0; }
  .more { display: block; margin: 6px 0 0 auto; padding: 4px 12px; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .more:hover { background: var(--hover); color: var(--text); }
</style>
