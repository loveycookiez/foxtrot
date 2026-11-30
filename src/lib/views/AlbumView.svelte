<script lang="ts">
  import TrackTable from '../components/TrackTable.svelte'
  import Cover from '../components/Cover.svelte'
  import Empty from '../components/Empty.svelte'
  import { lib } from '../stores/library.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { nav } from '../stores/router.svelte'
  import { plural, fmtDuration } from '../util/format'
  import { Play, Shuffle, Disc3 } from '@lucide/svelte'

  let { artist, name }: { artist: string; name: string } = $props()
  const tracks = $derived(
    lib.tracks.filter((t) => t.album === name && (t.albumArtist ?? t.artist) === artist).sort((a, b) => (a.trackNo ?? 999) - (b.trackNo ?? 999)),
  )
  const dur = $derived(tracks.reduce((a, t) => a + t.durationMs, 0))
  const ctx = $derived(`album:${name}`)
  function play(shuffle = false) {
    if (!tracks.length) return
    if (shuffle) void p.setShuffle(true)
    void p.playTracks(tracks, shuffle ? Math.floor(Math.random() * tracks.length) : 0, ctx)
  }
</script>

<div class="page">
  <div class="head">
    <Cover path={tracks.find((t) => t.coverPath)?.coverPath} title={name} size={200} radius={18} />
    <div class="info">
      <span class="chip accent"><Disc3 size={11} /> Album</span>
      <h1>{name}</h1>
      <p class="muted"><button class="link" onclick={() => nav.artist(artist)}>{artist}</button> {tracks[0]?.year ? '· ' + tracks[0].year : ''} · {plural(tracks.length, 'track')} · {fmtDuration(dur)}</p>
      <div class="acts">
        <button class="btn primary" onclick={() => play()}><Play size={16} fill="currentColor" /> Play</button>
        <button class="btn" onclick={() => play(true)}><Shuffle size={16} /> Shuffle</button>
      </div>
    </div>
  </div>
  {#if tracks.length === 0}
    <Empty icon={Disc3} title="Album not found" text="It may have been renamed or removed." />
  {:else}
    <div class="tbl" style:height={Math.min(tracks.length, 20) * 48 + 44 + 'px'}><TrackTable {tracks} context={ctx} hiddenColumns={['album']} /></div>
  {/if}
</div>

<style>
  .head { display: flex; gap: 28px; align-items: flex-end; margin-bottom: 24px; }
  h1 { font-size: 40px; letter-spacing: -0.03em; line-height: 1.1; margin: 6px 0; }
  .acts { display: flex; gap: 10px; margin-top: 16px; }
  .tbl { margin: 0 -32px; }
</style>
