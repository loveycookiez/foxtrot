<script lang="ts">
  import { fmtTime, clamp } from '../util/format'

  let { value, duration, onseek, label = 'Seek' }: { value: number; duration: number; onseek: (ms: number) => void; label?: string } = $props()

  let el: HTMLDivElement | undefined = $state()
  let dragging = $state(false)
  let dragPct = $state(0)
  let hoverPct = $state<number | null>(null)

  const pct = $derived(dragging ? dragPct : duration ? clamp(value / duration, 0, 1) : 0)

  function frac(e: PointerEvent) {
    const r = el!.getBoundingClientRect()
    return clamp((e.clientX - r.left) / r.width, 0, 1)
  }
  function down(e: PointerEvent) {
    if (!duration) return
    dragging = true
    dragPct = frac(e)
    el!.setPointerCapture(e.pointerId)
  }
  function move(e: PointerEvent) {
    hoverPct = frac(e)
    if (dragging) dragPct = hoverPct
  }
  function up(e: PointerEvent) {
    if (!dragging) return
    dragging = false
    onseek(frac(e) * duration)
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowRight') { onseek(Math.min(duration, value + 5000)); e.preventDefault(); e.stopPropagation() }
    else if (e.key === 'ArrowLeft') { onseek(Math.max(0, value - 5000)); e.preventDefault(); e.stopPropagation() }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="seek"
  class:dragging
  bind:this={el}
  style:--p={pct}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax={Math.round(duration / 1000)}
  aria-valuenow={Math.round(value / 1000)}
  aria-valuetext={fmtTime(value)}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointerleave={() => (hoverPct = null)}
  onkeydown={key}
>
  <div class="track"><div class="fill"></div></div>
  <div class="thumb"></div>
  {#if hoverPct !== null && duration}
    <div class="tip" style:left={hoverPct * 100 + '%'}>{fmtTime(hoverPct * duration)}</div>
  {/if}
</div>

<style>
  .seek { position: relative; height: 18px; display: flex; align-items: center; cursor: pointer; touch-action: none; flex: 1; container-type: inline-size; }
  .track { width: 100%; height: 4px; border-radius: calc(4px * var(--radius-scale)); background: var(--slider-track); overflow: hidden; transition: height var(--t); }
  .seek:hover .track, .dragging .track { height: 6px; }
  .fill { height: 100%; width: 100%; background: var(--accent); transform: scaleX(var(--p, 0)); transform-origin: left center; will-change: transform; }
  .thumb { position: absolute; left: 0; translate: calc(var(--p, 0) * 100cqw) 0; will-change: translate; width: 12px; height: 12px; margin-left: -6px; border-radius: 50%; background: var(--slider-thumb); box-shadow: 0 1px 6px rgb(0 0 0 / 0.5); transform: scale(0); transition: transform var(--t); pointer-events: none; }
  .seek:hover .thumb, .dragging .thumb, .seek:focus-visible .thumb { transform: scale(1); }
  .tip { position: absolute; bottom: 20px; transform: translateX(-50%); padding: 2px 7px; border-radius: var(--radius-xs); background: var(--menu-bg); border: var(--border-w) solid var(--border); font-size: 11px; pointer-events: none; font-variant-numeric: tabular-nums; }
</style>
