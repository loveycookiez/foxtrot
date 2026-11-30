<script lang="ts">
  let { sections = 2, compact = false }: { sections?: number; compact?: boolean } = $props()
</script>

{#each Array(sections) as _}
  <div class="sk">
    <div class="skel h"></div>
    <div class="grid" class:compact>
      {#each Array(compact ? 4 : 6) as _}
        <div class="c">
          <div class="skel art"></div>
          <div class="skel l1"></div>
          <div class="skel l2"></div>
        </div>
      {/each}
    </div>
  </div>
{/each}

<style>
  .sk { margin-bottom: var(--sp-6); }
  .h { width: 220px; max-width: 60%; height: 20px; margin-bottom: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: 8px; }
  .c { padding: 10px; display: grid; gap: 8px; }
  .art { aspect-ratio: 1; border-radius: var(--radius-cover, 14px); }
  .l1 { height: 13px; width: 80%; }
  .l2 { height: 11px; width: 55%; }
  .grid.compact { grid-template-columns: repeat(auto-fill, minmax(min(280px, 100%), 1fr)); }
  .compact .c { grid-template-columns: 52px 1fr; grid-template-rows: auto auto; align-items: center; }
  .compact .art { grid-row: span 2; width: 52px; }
</style>
