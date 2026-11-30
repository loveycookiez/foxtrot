<script lang="ts">
  import TrackTable from '../components/TrackTable.svelte'
  import { MOD } from '../util/platform'
  import CoverCard from '../components/CoverCard.svelte'
  import Empty from '../components/Empty.svelte'
  import { lib } from '../stores/library.svelte'
  import { ui } from '../stores/ui.svelte'
  import { nav } from '../stores/router.svelte'
  import { Search, Download } from '@lucide/svelte'
  import { plural } from '../util/format'

  let input: HTMLInputElement | undefined = $state()
  $effect(() => { input?.focus() })
  $effect(() => { ui.focusSearch; input?.focus() })

  // instant: derive on every keystroke; library is held in memory
  const q = $derived(ui.searchQuery.trim().toLowerCase())
  const words = $derived(q.split(/\s+/).filter(Boolean))
  const tracks = $derived(words.length ? lib.tracks.filter((t) => { const s = `${t.title} ${t.artist} ${t.album ?? ''} ${t.genre ?? ''}`.toLowerCase(); return words.every((w) => s.includes(w)) }) : [])
  const artists = $derived(words.length ? lib.artists.filter((a) => words.every((w) => a.name.toLowerCase().includes(w))).slice(0, 8) : [])
  const albums = $derived(words.length ? lib.albums.filter((a) => words.every((w) => `${a.name} ${a.artist}`.toLowerCase().includes(w))).slice(0, 8) : [])
</script>

<div class="s">
  <div class="page head">
    <div class="big">
      <Search size={22} />
      <input bind:this={input} bind:value={ui.searchQuery} placeholder="What do you want to hear?" aria-label="Search library" />
    </div>
  </div>

  {#if !q}
    <Empty icon={Search} title="Search your library" text="Find tracks, artists and albums instantly. Tip: press {MOD}+K for the command palette." />
  {:else if !tracks.length && !artists.length && !albums.length}
    <Empty icon={Search} title={`Nothing found for “${ui.searchQuery}”`} text="Not in your library yet? Try downloading it.">
      <button class="btn primary" onclick={() => nav.downloads()}><Download size={15} /> Search downloads</button>
    </Empty>
  {:else}
    <div class="res">
      {#if artists.length}
        <h2 class="section-title pad">Artists</h2>
        <div class="grid-cards pad strip">{#each artists as a}<CoverCard round path={a.coverPath} title={a.name} subtitle={plural(a.trackCount, 'track')} onclick={() => nav.artist(a.name)} />{/each}</div>
      {/if}
      {#if albums.length}
        <h2 class="section-title pad">Albums</h2>
        <div class="grid-cards pad strip">{#each albums as a}<CoverCard path={a.coverPath} title={a.name} subtitle={a.artist} onclick={() => nav.album(a.artist, a.name)} />{/each}</div>
      {/if}
      {#if tracks.length}
        <h2 class="section-title pad">Tracks <span class="chip">{tracks.length}</span></h2>
        <div class="tbl" style:height={Math.min(tracks.length, 16) * 48 + 44 + 'px'}><TrackTable {tracks} context="search" /></div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .s { padding-bottom: 32px; }
  .head { padding-bottom: 8px; }
  .big { display: flex; align-items: center; gap: 14px; padding: 6px 22px; height: 60px; border-radius: var(--radius-pill); background: var(--surface); border: var(--border-w) solid var(--border); color: var(--text-3); transition: border-color var(--t), box-shadow var(--t); }
  .big:focus-within { border-color: var(--accent); box-shadow: 0 0 0 4px var(--accent-soft); color: var(--text); }
  .big input { flex: 1; background: none; border: 0; outline: none; font-size: 20px; font-weight: 550; color: var(--text); }
  .pad { padding: 0 32px; }
  .strip { grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); margin-bottom: 24px; }
  .tbl { margin: 0; }
</style>
