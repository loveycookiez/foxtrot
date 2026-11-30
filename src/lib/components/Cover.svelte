<script lang="ts">
  import { coverSrc } from '../util/cover'
  import Box from './art/Box.svelte'
  import TrackArt from './art/TrackArt.svelte'

  let { path = null, title = '', size = 48, radius = 8, round = false, fill = false }:
    { path?: string | null; title?: string; size?: number; radius?: number; round?: boolean; fill?: boolean } = $props()

  let failed = $state(false)
  const src = $derived(coverSrc(path))
  $effect(() => { src; failed = false })
</script>

<Box {size} {radius} {round} {fill}>
  {#if src && !failed}
    <img {src} alt="" loading="lazy" decoding="async" draggable="false" onerror={() => (failed = true)} />
  {:else}
    <TrackArt seed={title} mini={!fill && size <= 56} />
  {/if}
</Box>

<style>
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
