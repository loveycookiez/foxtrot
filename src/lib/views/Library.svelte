<script lang="ts">
  import TrackTable from '../components/TrackTable.svelte'
  import CoverCard from '../components/CoverCard.svelte'
  import Empty from '../components/Empty.svelte'
  import { lib } from '../stores/library.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { nav } from '../stores/router.svelte'
  import { plural, fmtDuration } from '../util/format'
  import ScanIndicator from '../components/ScanIndicator.svelte'
  import { addLibraryFolders } from '../libraryFolders'
  import { scan } from '../stores/scan.svelte'
  import { Play, Shuffle, Search, Heart, Library as LibIcon, Download, RefreshCw, FolderPlus } from '@lucide/svelte'
  import { guard } from '../stores/toasts.svelte'
  import { library } from '../api'
  import { toasts } from '../stores/toasts.svelte'

  let { tab = 'tracks' }: { tab?: string } = $props()
  let q = $state('')
  let favOnly = $state(false)

  const filtered = $derived.by(() => {
    const s = q.trim().toLowerCase()
    return lib.tracks.filter((t) => (!favOnly || t.favorite) && (!s || `${t.title} ${t.artist} ${t.album ?? ''} ${t.genre ?? ''}`.toLowerCase().includes(s)))
  })
  const total = $derived(filtered.reduce((a, t) => a + t.durationMs, 0))
  const artists = $derived(lib.artists.filter((a) => !q.trim() || a.name.toLowerCase().includes(q.trim().toLowerCase())))
  const albums = $derived(lib.albums.filter((a) => !q.trim() || `${a.name} ${a.artist}`.toLowerCase().includes(q.trim().toLowerCase())))

  function playAll(shuffle: boolean) {
    if (!filtered.length) return
    if (shuffle) void p.setShuffle(true)
    void p.playTracks(filtered, shuffle ? Math.floor(Math.random() * filtered.length) : 0, 'library')
  }
  const addFolder = () => void addLibraryFolders()
  async function findMissing() {
    const ids = await guard(library.findMissing(), 'Check')
    if (ids) toasts.info(ids.length ? `${plural(ids.length, 'track')} ${ids.length === 1 ? 'has' : 'have'} missing files` : 'All files are present')
  }
</script>

<div class="lib">
  <div class="top">
    <h1 class="page-title">Library</h1>
    <div class="tabs" role="tablist">
      {#each ['tracks', 'artists', 'albums'] as t}
        <button role="tab" aria-selected={tab === t} class:on={tab === t} onclick={() => nav.library(t)}>{t[0].toUpperCase() + t.slice(1)}</button>
      {/each}
    </div>
    <span class="sp"></span>
    <ScanIndicator />
    <div class="flt"><Search size={14} /><input placeholder="Filter…" bind:value={q} aria-label="Filter library" /></div>
    {#if tab === 'tracks'}
      <button class="btn sm" class:primary={favOnly} onclick={() => (favOnly = !favOnly)} title="Favorites only"><Heart size={13} fill={favOnly ? 'currentColor' : 'none'} /></button>
    {/if}
    <button class="icon-btn sm" onclick={findMissing} title="Check for missing files" aria-label="Check for missing files"><RefreshCw size={14} /></button>
  </div>

  {#if lib.loading && !lib.loaded}
    <div class="skels">{#each Array(10) as _}<div class="skel" style="height:44px"></div>{/each}</div>
  {:else if lib.loaded && lib.tracks.length === 0}
    {#if scan.running}
      <Empty icon={LibIcon} title="Looking for your music" text="Songs show up here as they are found.">
        <ScanIndicator block />
      </Empty>
    {:else}
      <Empty icon={LibIcon} title={lib.failed ? 'Could not load your library' : 'No music yet'} text={lib.failed ? 'The backend did not respond. Check the app log and try again.' : 'Foxtrot reads your music folders without changing any file. Add a folder, scan, or download songs.'}>
        {#if lib.failed}<button class="btn" onclick={() => lib.load()}>Retry</button>{/if}
        <button class="btn primary" onclick={addFolder}><FolderPlus size={15} /> Add a music folder</button>
        <button class="btn" onclick={() => void scan.start(false)}><RefreshCw size={15} /> Scan now</button>
        <button class="btn" onclick={() => nav.downloads()}><Download size={15} /> Download music</button>
      </Empty>
    {/if}
  {:else if tab === 'tracks'}
    <div class="sub">
      <button class="btn primary sm" onclick={() => playAll(false)}><Play size={14} fill="currentColor" /> Play</button>
      <button class="btn sm" onclick={() => playAll(true)}><Shuffle size={14} /> Shuffle</button>
      <span class="dim">{plural(filtered.length, 'track')} · {fmtDuration(total)}</span>
    </div>
    <div class="tbl"><TrackTable tracks={filtered} context="library" emptyText={q ? 'No tracks match your filter' : 'No tracks'} /></div>
  {:else if tab === 'artists'}
    <div class="scroll">
      <div class="grid-cards">
        {#each artists as a (a.name)}
          <CoverCard round path={a.coverPath} title={a.name} subtitle={plural(a.trackCount, 'track')} onclick={() => nav.artist(a.name)} />
        {:else}<Empty title="No artists found" compact />{/each}
      </div>
    </div>
  {:else}
    <div class="scroll">
      <div class="grid-cards">
        {#each albums as a (a.artist + a.name)}
          <CoverCard path={a.coverPath} title={a.name} subtitle={a.artist + (a.year ? ' · ' + a.year : '')} onclick={() => nav.album(a.artist, a.name)} />
        {:else}<Empty title="No albums found" compact />{/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .lib { height: 100%; display: flex; flex-direction: column; min-height: 0; padding: 24px 24px 0; }
  .top { display: flex; align-items: center; gap: 8px 16px; margin-bottom: 12px; flex-wrap: wrap; }
  .top .page-title { margin: 0; }
  .sp { flex: 1; }
  .tabs { display: flex; gap: 4px; background: var(--surface); padding: 3px; border-radius: var(--radius-pill); }
  .tabs button { padding: 5px 14px; border-radius: var(--radius-pill); font-weight: 600; font-size: 13px; color: var(--text-2); transition: background var(--t), color var(--t); }
  .tabs button.on { background: var(--surface-3); color: var(--text); }
  .flt { display: flex; align-items: center; gap: 8px; padding: 0 12px; height: 32px; border-radius: var(--radius-pill); background: var(--surface); border: var(--border-w) solid var(--border); color: var(--text-3); width: 220px; min-width: 0; flex: 0 1 220px; }
  .flt:focus-within { border-color: var(--accent); }
  .flt input { background: none; border: 0; outline: none; flex: 1; min-width: 0; color: var(--text); }
  .sub { display: flex; align-items: center; gap: 10px; margin-bottom: 10px; font-size: 13px; }
  .tbl { flex: 1; min-height: 0; margin: 0 -24px; }
  .scroll { flex: 1; overflow-y: auto; padding-bottom: 32px; margin: 0 -8px; padding: 0 8px 32px; }
  .skels { display: flex; flex-direction: column; gap: 6px; }
</style>
