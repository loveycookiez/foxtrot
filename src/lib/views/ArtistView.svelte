<script lang="ts">
  import TrackTable from '../components/TrackTable.svelte'
  import CoverCard from '../components/CoverCard.svelte'
  import Cover from '../components/Cover.svelte'
  import Empty from '../components/Empty.svelte'
  import { lib } from '../stores/library.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { nav } from '../stores/router.svelte'
  import { startRadio } from '../actions'
  import { plural, fmtDuration } from '../util/format'
  import { Play, Shuffle, Radio, User } from '@lucide/svelte'

  let { name }: { name: string } = $props()
  const tracks = $derived(lib.tracks.filter((t) => t.artist === name || t.albumArtist === name))
  const albums = $derived(lib.albums.filter((a) => a.artist === name))
  const cover = $derived(tracks.find((t) => t.coverPath)?.coverPath ?? null)
  const dur = $derived(tracks.reduce((a, t) => a + t.durationMs, 0))
  const ctx = $derived('artist:' + name)
  function play(shuffle = false) {
    if (!tracks.length) return
    if (shuffle) void p.setShuffle(true)
    void p.playTracks(tracks, shuffle ? Math.floor(Math.random() * tracks.length) : 0, ctx)
  }
</script>

<div class="page">
  <div class="head">
    <Cover path={cover} title={name} size={168} round />
    <div class="info">
      <span class="chip accent"><User size={11} /> Artist</span>
      <h1>{name}</h1>
      <p class="muted">{plural(tracks.length, 'track')} · {plural(albums.length, 'album')} · {fmtDuration(dur)}</p>
      <div class="acts">
        <button class="btn primary" onclick={() => play()}><Play size={16} fill="currentColor" /> Play</button>
        <button class="btn" onclick={() => play(true)}><Shuffle size={16} /> Shuffle</button>
        {#if tracks[0]}<button class="btn" onclick={() => void startRadio(tracks[0])}><Radio size={16} /> Radio</button>{/if}
      </div>
    </div>
  </div>

  {#if tracks.length === 0}
    <Empty icon={User} title="No tracks by this artist" text="They may have been removed from your library." />
  {:else}
    {#if albums.length}
      <h2 class="section-title">Albums</h2>
      <div class="grid-cards" style="margin-bottom:28px">
        {#each albums as a}<CoverCard path={a.coverPath} title={a.name} subtitle={a.year ? String(a.year) : plural(a.trackCount, 'track')} onclick={() => nav.album(a.artist, a.name)} />{/each}
      </div>
    {/if}
    <h2 class="section-title">All tracks</h2>
    <div class="tbl" style:height={Math.min(tracks.length, 14) * 48 + 44 + 'px'}><TrackTable {tracks} context={ctx} /></div>
  {/if}
</div>

<style>
  .head { display: flex; gap: 28px; align-items: flex-end; margin-bottom: 28px; }
  h1 { font-size: 44px; letter-spacing: -0.03em; line-height: 1.1; margin: 6px 0; }
  .acts { display: flex; gap: 10px; margin-top: 16px; }
  .tbl { margin: 0 -32px; min-height: 120px; }
</style>
