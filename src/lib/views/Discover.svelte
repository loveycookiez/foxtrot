<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import DiscoverSection from '../components/discover/DiscoverSection.svelte'
  import DiscoverSkeleton from '../components/discover/DiscoverSkeleton.svelte'
  import Empty from '../components/Empty.svelte'
  import YtDiscover from '../components/youtube/YtDiscover.svelte'
  import { discover } from '../stores/discover.svelte'
  import { nav } from '../stores/router.svelte'
  import { fmtAgo } from '../util/format'
  import { RefreshCw, Compass, CircleAlert, Info } from '@lucide/svelte'

  onMount(() => { void discover.ensure() })
  onDestroy(() => discover.stopPreview())

  const feed = $derived(discover.feed)
  const sections = $derived(discover.sections)
  /** generatedAt may be seconds or milliseconds. */
  const updated = $derived(feed ? (feed.generatedAt < 1e11 ? feed.generatedAt * 1000 : feed.generatedAt) : 0)
  const genres = $derived((feed?.profile.topGenres ?? []).slice(0, 2))
  const artists = $derived((feed?.profile.topArtists ?? []).slice(0, 3))
  const hasTaste = $derived(genres.length + artists.length > 0)

  // re-render "x min ago" every minute
  let tick = $state(0)
  onMount(() => { const t = setInterval(() => tick++, 60000); return () => clearInterval(t) })
  const ago = $derived.by(() => { void tick; return updated ? fmtAgo(updated) : '' })
</script>

<div class="page">
  <div class="hd">
    <div class="ttl">
      <h1 class="page-title" style="margin-bottom:6px">Made for you</h1>
      {#if hasTaste}
        <div class="taste" aria-label="Your taste">
          <span class="dim">You're into</span>
          {#each genres as g (g.name)}<span class="chip accent">{g.name}</span>{/each}
          {#each artists as a (a.name)}<span class="chip">{a.name}</span>{/each}
        </div>
      {:else}
        <p class="muted" style="margin:0">Songs picked from your listening, ready to grab</p>
      {/if}
    </div>
    <div class="acts">
      {#if ago}<span class="dim small" title="Last updated">Updated {ago}</span>{/if}
      <button class="btn sm" onclick={() => void discover.refresh()} disabled={discover.loading} aria-label="Refresh recommendations">
        <RefreshCw size={14} class={discover.loading ? 'spin' : ''} /> {discover.loading && feed ? 'Refreshing' : 'Refresh'}
      </button>
    </div>
  </div>

  <YtDiscover />

  {#if feed?.coldStart}
    <div class="hint-card card">
      <Compass size={18} />
      <div>
        <b>Still getting to know you</b>
        <p class="dim">These come from your favorites and the artists in your library. Play and heart more songs and this page will sharpen up.</p>
      </div>
    </div>
  {/if}

  {#if discover.error && !feed}
    <Empty icon={CircleAlert} title="Could not load recommendations" text={discover.error}>
      <button class="btn primary" onclick={() => void discover.load(false)}><RefreshCw size={15} /> Try again</button>
    </Empty>
  {:else if !feed}
    <DiscoverSkeleton sections={3} />
  {:else if sections.length === 0}
    <Empty icon={Compass} title="Nothing to recommend yet" text="Listen to some music or favorite a few songs, then refresh.">
      <button class="btn" onclick={() => nav.search()}>Find music</button>
    </Empty>
  {:else}
    {#if discover.error}
      <div class="hint-card card err"><Info size={18} /><div>Refresh failed: {discover.error}</div><button class="btn sm" onclick={() => void discover.refresh()}>Retry</button></div>
    {/if}
    <div class="secs" class:dim-load={discover.loading}>
      {#each sections as s (s.id)}<DiscoverSection section={s} />{/each}
    </div>
  {/if}
</div>

<style>
  .hd { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 20px; gap: 12px; flex-wrap: wrap; }
  .ttl { min-width: 0; }
  .taste { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 13px; }
  .acts { display: flex; align-items: center; gap: 10px; }
  .small { font-size: 12px; }
  .acts :global(.spin) { animation: ds-spin 0.9s linear infinite; }
  @keyframes ds-spin { to { transform: rotate(360deg); } }
  .hint-card { display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px; margin-bottom: 20px; color: var(--accent); }
  .hint-card div { color: var(--text); font-size: 13px; flex: 1; }
  .hint-card p { margin: 2px 0 0; font-size: 12.5px; }
  .hint-card.err { color: var(--danger); align-items: center; }
  .secs { transition: opacity var(--t); }
  .secs.dim-load { opacity: 0.6; }
</style>
