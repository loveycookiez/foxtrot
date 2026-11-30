<script lang="ts">
  import type { Snippet } from 'svelte'
  let { size = 48, radius = 8, round = false, fill = false, children }:
    { size?: number; radius?: number; round?: boolean; fill?: boolean; children: Snippet } = $props()
</script>

<div
  class="box"
  style:width={fill ? '100%' : size + 'px'}
  style:border-radius={round ? '50%' : radius >= 999 ? 'var(--radius-pill)' : `calc(${radius}px * var(--radius-scale, 1))`}
>
  {@render children()}
</div>

<style>
  .box { position: relative; aspect-ratio: 1; overflow: hidden; flex: none; background: var(--surface-2); box-shadow: var(--cover-shadow, 0 2px 10px rgb(0 0 0 / 0.25)); }
</style>
