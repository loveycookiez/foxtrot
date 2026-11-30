<script lang="ts">
  /** Synced lyrics for fullscreen styles, centred with soft top/bottom fades. Fills its parent. */
  import LyricsView from '../../components/LyricsView.svelte'

  let { fade = true }: { fade?: boolean } = $props()
</script>

<div class="fsl" class:fade><LyricsView fs /></div>

<style>
  .fsl { position: relative; height: 100%; min-height: 0; min-width: 0; padding: 2vh 0; }
  .fade { -webkit-mask-image: linear-gradient(to bottom, transparent 0, #000 14%, #000 72%, transparent 92%); mask-image: linear-gradient(to bottom, transparent 0, #000 14%, #000 72%, transparent 92%); }
</style>
