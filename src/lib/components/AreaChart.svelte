<script lang="ts">
  let { values, labels, fmt = (v: number) => String(v), height = 190 }:
    { values: number[]; labels: string[]; fmt?: (v: number) => string; height?: number } = $props()

  const W = 1000
  const H = 100
  const max = $derived(Math.max(1, ...values))
  const pts = $derived(values.map((v, i) => [values.length > 1 ? (i / (values.length - 1)) * W : W / 2, H - (v / max) * (H - 6) - 2] as const))
  const line = $derived(pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`).join(' '))
  const area = $derived(pts.length ? `${line} L${pts[pts.length - 1][0]},${H} L${pts[0][0]},${H} Z` : '')
  let hover = $state<number | null>(null)
  let el: HTMLDivElement | undefined = $state()

  function move(e: PointerEvent) {
    const r = el!.getBoundingClientRect()
    hover = Math.max(0, Math.min(values.length - 1, Math.round(((e.clientX - r.left) / r.width) * (values.length - 1))))
  }
  const ticks = $derived([0, 0.25, 0.5, 0.75, 1].map((f) => labels[Math.round(f * (labels.length - 1))] ?? ''))
</script>

<div class="ac" style:height={height + 'px'}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="plot" bind:this={el} onpointermove={move} onpointerleave={() => (hover = null)}>
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none">
      <defs>
        <linearGradient id="agrad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="var(--accent)" stop-opacity="0.45" /><stop offset="1" stop-color="var(--accent)" stop-opacity="0" />
        </linearGradient>
      </defs>
      {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} stroke="var(--border)" stroke-width="1" vector-effect="non-scaling-stroke" />{/each}
      <path d={area} fill="url(#agrad)" />
      <path d={line} fill="none" stroke="var(--accent)" stroke-width="2.2" vector-effect="non-scaling-stroke" stroke-linejoin="round" />
    </svg>
    {#if hover !== null && pts[hover]}
      <div class="cursor" style:left={(pts[hover][0] / W) * 100 + '%'}></div>
      <div class="dot" style:left={(pts[hover][0] / W) * 100 + '%'} style:top={(pts[hover][1] / H) * 100 + '%'}></div>
      <div class="tip" style:left={(pts[hover][0] / W) * 100 + '%'}>{labels[hover]}: {fmt(values[hover])}</div>
    {/if}
  </div>
  <div class="axis">{#each ticks as t}<span>{t}</span>{/each}</div>
</div>

<style>
  .ac { display: flex; flex-direction: column; }
  .plot { flex: 1; position: relative; border-bottom: var(--border-w) solid var(--border); }
  svg { width: 100%; height: 100%; display: block; }
  .cursor { position: absolute; top: 0; bottom: 0; width: 1px; background: var(--text-3); pointer-events: none; }
  .dot { position: absolute; width: 10px; height: 10px; margin: -5px; border-radius: 50%; background: var(--accent); border: 2px solid var(--bg-2); pointer-events: none; }
  .tip { position: absolute; top: 0; transform: translateX(-50%); white-space: nowrap; padding: 3px 8px; border-radius: var(--radius-sm); background: var(--menu-bg); border: var(--border-w) solid var(--border); font-size: 11.5px; pointer-events: none; box-shadow: var(--shadow-sm); }
  .axis { display: flex; justify-content: space-between; font-size: 10.5px; color: var(--text-3); padding-top: 4px; }
</style>
