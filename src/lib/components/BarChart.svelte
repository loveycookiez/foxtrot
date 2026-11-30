<script lang="ts">
  let { values, labels, fmt = (v: number) => String(v), height = 150, labelEvery = 1 }:
    { values: number[]; labels: string[]; fmt?: (v: number) => string; height?: number; labelEvery?: number } = $props()
  const max = $derived(Math.max(1, ...values))
  let hover = $state<number | null>(null)
</script>

<div class="bc" style:height={height + 'px'}>
  <div class="bars">
    {#each values as v, i}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="col" onmouseenter={() => (hover = i)} onmouseleave={() => (hover = null)}>
        <div class="bar" class:hot={hover === i} style:height={Math.max(v > 0 ? 3 : 0, (v / max) * 100) + '%'}></div>
        {#if hover === i}<div class="tip">{labels[i]}: {fmt(v)}</div>{/if}
      </div>
    {/each}
  </div>
  <div class="axis">{#each labels as l, i}<span style:flex="1">{i % labelEvery === 0 ? l : ''}</span>{/each}</div>
</div>

<style>
  .bc { display: flex; flex-direction: column; }
  .bars { flex: 1; display: flex; align-items: flex-end; gap: 3px; border-bottom: var(--border-w) solid var(--border); position: relative; }
  .col { flex: 1; height: 100%; display: flex; align-items: flex-end; position: relative; }
  .bar { width: 100%; background: rgb(var(--accent-rgb) / 0.55); border-radius: 4px 4px 0 0; transition: height 400ms var(--ease), background var(--t); }
  .bar.hot { background: var(--accent); }
  .tip { position: absolute; bottom: calc(100% + 4px); left: 50%; transform: translateX(-50%); white-space: nowrap; padding: 3px 8px; border-radius: var(--radius-sm); background: var(--menu-bg); border: var(--border-w) solid var(--border); font-size: 11.5px; z-index: 5; pointer-events: none; box-shadow: var(--shadow-sm); }
  .col:first-child .tip { transform: translateX(-10%); }
  .col:last-child .tip { transform: translateX(-90%); }
  .axis { display: flex; gap: 3px; font-size: 10.5px; color: var(--text-3); padding-top: 4px; text-align: center; }
  .axis span { overflow: visible; white-space: nowrap; }
</style>
