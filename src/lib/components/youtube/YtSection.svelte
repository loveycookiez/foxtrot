<script lang="ts">
  import YtVideoCard from './YtVideoCard.svelte'
  import type { YtVideo } from '../../api'
  import { layout } from '../../stores/layout.svelte'

  /** `rows`: how many rows to show before "Show all" (0 = everything). */
  let { title, subtitle = '', items, rows = 1 }: { title: string; subtitle?: string; items: YtVideo[]; rows?: number } = $props()

  const GAP = 8
  let gridW = $state(0)
  let expanded = $state(false)
  // same column math as the grid's auto-fill below, so the cut falls on a row boundary
  const cols = $derived(Math.max(1, Math.floor((gridW + GAP) / (176 * layout.d.coverScale + GAP))))
  const limit = $derived(rows > 0 && !expanded ? cols * rows : Infinity)
  const shown = $derived(items.slice(0, limit))
</script>

<section class="ds">
  {#if title}
    <header>
      <div class="hl">
        <h2 class="section-title">{title}</h2>
        {#if subtitle}<p class="sub dim">{subtitle}</p>{/if}
      </div>
      {#if rows > 0 && items.length > cols * rows}
        <button class="btn sm" onclick={() => (expanded = !expanded)}>{expanded ? 'Show less' : `Show all ${items.length}`}</button>
      {/if}
    </header>
  {/if}
  <div class="grid" bind:clientWidth={gridW}>
    {#each shown as v (v.id)}<YtVideoCard video={v} />{/each}
  </div>
</section>

<style>
  .ds { margin-bottom: var(--sp-6); min-width: 0; }
  header { margin-bottom: 8px; display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  .hl { min-width: 0; }
  header :global(.section-title) { margin-bottom: 2px; }
  .sub { font-size: 12.5px; margin: 0; }
  .sm { flex: none; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(176px * var(--cover-scale, 1)), 1fr)); gap: 8px; min-width: 0; }
</style>
