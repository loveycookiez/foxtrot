<script lang="ts">
  /** The one playlist cover: custom image, else collage of its albums, else a designed sleeve. */
  import Box from './Box.svelte'
  import Sleeve from './Sleeve.svelte'
  import Collage from './Collage.svelte'
  import { smartKind } from './lib'
  import { coverSrc } from '../../util/cover'
  import { playlistArt } from '../../stores/playlistArt.svelte'
  import type { Playlist } from '../../api'

  let { playlist, size = 48, radius = 8, fill = false }: { playlist: Playlist; size?: number; radius?: number; fill?: boolean } = $props()

  const mini = $derived(!fill && size <= 56)
  const kind = $derived(smartKind(playlist))
  const img = $derived(coverSrc(playlist.coverPath))
  let failed = $state(false)
  $effect(() => { img; failed = false })
  const covers = $derived(playlistArt.covers(playlist.id))
  $effect(() => { playlistArt.ensure(playlist) })
</script>

<Box {size} {radius} {fill}>
  {#if img && !failed}
    <img src={img} alt="" loading="lazy" decoding="async" draggable="false" onerror={() => (failed = true)} />
  {:else if kind}
    <Sleeve {kind} name={playlist.name} {mini} />
  {:else if covers.length && playlist.trackCount > 0}
    <Collage {covers} name={playlist.name} {mini} />
  {:else}
    <Sleeve kind="type" name={playlist.name} {mini} />
  {/if}
</Box>

<style>
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
