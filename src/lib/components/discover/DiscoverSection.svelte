<script lang="ts">
  import DiscoverCard from './DiscoverCard.svelte'
  import type { RecSection } from '../../api'

  let { section }: { section: RecSection } = $props()
</script>

<section class="ds">
  <header>
    <h2 class="section-title">{section.title}</h2>
    {#if section.subtitle}<p class="sub dim">{section.subtitle}</p>{/if}
  </header>
  <div class="grid">
    {#each section.items as rec (rec.id)}<DiscoverCard {rec} />{/each}
  </div>
</section>

<style>
  .ds { margin-bottom: var(--sp-6); min-width: 0; }
  header { margin-bottom: 8px; }
  header :global(.section-title) { margin-bottom: 2px; }
  .sub { font-size: 12.5px; margin: 0; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(176px * var(--cover-scale, 1)), 1fr)); gap: 8px; min-width: 0; }
</style>
