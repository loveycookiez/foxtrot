<script lang="ts">
  import { onMount } from 'svelte'
  import YtSection from './YtSection.svelte'
  import Cover from '../Cover.svelte'
  import { yt } from '../../stores/youtube.svelte'
  import { nav } from '../../stores/router.svelte'
  import { fmtAgo } from '../../util/format'
  import { RefreshCw, CirclePlay, X, ArrowLeft, ListMusic, CircleAlert } from '@lucide/svelte'

  onMount(() => {
    void yt.ensure()
    const t = setInterval(() => tick++, 60000)
    return () => clearInterval(t)
  })

  let tick = $state(0)
  const feed = $derived(yt.feed)
  const updated = $derived(feed ? (feed.fetchedAt < 1e11 ? feed.fetchedAt * 1000 : feed.fetchedAt) : 0)
  const ago = $derived.by(() => { void tick; return updated ? fmtAgo(updated) : '' })
  const openPl = $derived(feed?.playlists.find((p) => p.id === yt.openPlaylistId) ?? null)
  const nothing = $derived(!!feed && feed.uploads.length + feed.liked.length + feed.playlists.length === 0)

  /** Plain-language version of the usual backend errors. */
  const errText = $derived.by(() => {
    const e = yt.error
    if (!e) return ''
    if (/quota/i.test(e)) return "YouTube's daily limit for Foxtrot has been used up. It resets once a day, so try again tomorrow."
    if (/offline|network|connect|dns|timed? ?out/i.test(e)) return 'Could not reach YouTube. Check your internet connection and try again.'
    return e
  })
</script>

{#if yt.status && !yt.signedIn}
  {#if !yt.cardDismissed}
    <div class="card cta">
      <CirclePlay size={20} />
      <div class="tx"><b>Connect your YouTube account</b><p class="dim">See new music from channels you follow, your liked songs and playlists, and grab them in one click.</p></div>
      <button class="btn sm primary" onclick={() => nav.settings('integrations')}>Connect</button>
      <button class="icon-btn sm" onclick={() => yt.dismissCard()} aria-label="Dismiss"><X size={15} /></button>
    </div>
  {/if}
{:else if yt.signedIn}
  <div class="yt">
    <div class="hd">
      <h2 class="yt-title"><CirclePlay size={18} /> From YouTube</h2>
      <div class="acts">
        {#if ago}<span class="dim small">Updated {ago}</span>{/if}
        <button class="btn sm" onclick={() => void yt.refresh()} disabled={yt.loading} aria-label="Refresh YouTube feed">
          <RefreshCw size={14} class={yt.loading ? 'spin' : ''} /> {yt.loading && feed ? 'Refreshing' : 'Refresh'}
        </button>
      </div>
    </div>

    {#if yt.error}
      <div class="card note err"><CircleAlert size={18} /><div>{errText}</div><button class="btn sm" onclick={() => void yt.load(true)} disabled={yt.loading}>Try again</button></div>
    {/if}

    {#if !feed}
      {#if yt.loading}<p class="dim">Loading your YouTube feed…</p>{/if}
    {:else if nothing}
      <div class="card note"><CirclePlay size={18} /><div>Nothing to show yet. Follow some music channels or like a few songs on YouTube, then refresh. You can pick channels in Settings.</div><button class="btn sm" onclick={() => nav.settings('integrations')}>Channels</button></div>
    {:else if openPl}
      <div class="pl-hd">
        <button class="btn sm" onclick={() => yt.closePlaylist()}><ArrowLeft size={14} /> Back</button>
        <h3>{openPl.title}</h3>
      </div>
      {#if yt.playlistLoading}<p class="dim">Loading playlist…</p>
      {:else if yt.playlistError}
        <div class="card note err"><CircleAlert size={18} /><div>{yt.playlistError}</div><button class="btn sm" onclick={() => void yt.openPlaylist(openPl.id)}>Try again</button></div>
      {:else if yt.playlistItems && yt.playlistItems.length === 0}<p class="dim">This playlist is empty.</p>
      {:else if yt.playlistItems}<YtSection title="" items={yt.playlistItems} rows={0} />{/if}
    {:else}
      {#if feed.uploads.length}<YtSection title="New from your subscriptions" subtitle="Recent uploads from the channels you follow" items={feed.uploads} />{/if}
      {#if feed.liked.length}<YtSection title="Liked on YouTube" items={feed.liked} />{/if}
      {#if feed.playlists.length}
        <section class="pls">
          <h2 class="section-title">Your YouTube playlists</h2>
          <div class="pgrid">
            {#each feed.playlists as p (p.id)}
              <button class="pc" onclick={() => void yt.openPlaylist(p.id)}>
                <Cover path={p.thumbnail} title={p.title} size={48} radius={10} />
                <span class="pn"><span class="ellip">{p.title}</span><span class="dim small"><ListMusic size={11} /> {p.itemCount} {p.itemCount === 1 ? 'video' : 'videos'}</span></span>
              </button>
            {/each}
          </div>
        </section>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .cta { display: flex; align-items: center; gap: 14px; padding: 12px 16px; margin-bottom: 20px; color: var(--accent); }
  .cta .tx { flex: 1; min-width: 0; color: var(--text); font-size: 13px; }
  .cta p { margin: 2px 0 0; font-size: 12.5px; }
  .yt { margin-bottom: var(--sp-6); min-width: 0; }
  .hd { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; margin-bottom: 12px; }
  .yt-title { display: flex; align-items: center; gap: 8px; margin: 0; font-size: 18px; }
  .acts { display: flex; align-items: center; gap: 10px; }
  .small { font-size: 12px; }
  .acts :global(.spin) { animation: yd-spin 0.9s linear infinite; }
  @keyframes yd-spin { to { transform: rotate(360deg); } }
  .note { display: flex; gap: 12px; align-items: center; padding: 14px 16px; margin-bottom: 16px; color: var(--accent); }
  .note div { color: var(--text); font-size: 13px; flex: 1; }
  .note.err { color: var(--danger); }
  .pl-hd { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; min-width: 0; }
  .pl-hd h3 { margin: 0; font-size: 16px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pls { margin-bottom: var(--sp-6); }
  .pgrid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px; }
  .pc { display: flex; align-items: center; gap: 12px; padding: 8px; border-radius: var(--radius-lg); text-align: left; min-width: 0; transition: background var(--t); }
  .pc:hover { background: var(--surface); }
  .pn { display: flex; flex-direction: column; gap: 2px; min-width: 0; font-weight: 600; font-size: 13.5px; }
  .pn .small { display: inline-flex; align-items: center; gap: 4px; font-weight: 400; }
</style>
