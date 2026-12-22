<script lang="ts">
  import CoverCard from '../components/CoverCard.svelte'
  import Cover from '../components/Cover.svelte'
  import Empty from '../components/Empty.svelte'
  import CardGrid from '../components/CardGrid.svelte'
  import PluginOutlet from '../components/plugins/PluginOutlet.svelte'
  import { slots } from '../plugins/slots.svelte'
  import { lib } from '../stores/library.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { layout, WIDGET_META } from '../stores/layout.svelte'
  import { nav } from '../stores/router.svelte'
  import { ui } from '../stores/ui.svelte'
  import YearEndCard from '../components/YearEndCard.svelte'
  import DiscoverCard from '../components/discover/DiscoverCard.svelte'
  import DiscoverSkeleton from '../components/discover/DiscoverSkeleton.svelte'
  import { discover } from '../stores/discover.svelte'
  import { stats, type HistoryItem, type StatsOverview, type Track } from '../api'
  import { trackMenu } from '../actions'
  import { playlistMenu, playPlaylist } from '../playlistActions'
  import { guard } from '../stores/toasts.svelte'
  import { fmtTime, fmtAgo, fmtLong, plural } from '../util/format'
  import { onDestroy } from 'svelte'
  import { Play, GripVertical, Eye, EyeOff, SlidersHorizontal, Download, Check, Music4, Library, RotateCcw, ChevronRight } from '@lucide/svelte'

  let editing = $state(false)
  let history = $state<HistoryItem[] | null>(null)
  let top = $state<StatsOverview | null>(null)
  let dragId = $state('')
  let overId = $state('')

  const greeting = $derived(new Date().getHours() < 5 ? 'Late night vibes' : new Date().getHours() < 12 ? 'Good morning' : new Date().getHours() < 18 ? 'Good afternoon' : 'Good evening')

  $effect(() => {
    void guard(stats.history(40)).then((h) => (history = h ?? []))
    void guard(stats.overview('week')).then((o) => (top = o ?? null))
  })
  const recentTracks = $derived.by(() => {
    const seen = new Set<number>(); const out: Track[] = []
    for (const h of history ?? []) if (!seen.has(h.track.id)) { seen.add(h.track.id); out.push(h.track) }
    return out.slice(0, 14)
  })
  const showSuggest = $derived(layout.d.homeWidgets.some((w) => w.id === 'suggestions' && (w.visible || editing)))
  $effect(() => { if (showSuggest) void discover.ensure() })
  onDestroy(() => discover.stopPreview())
  const madeFor = $derived(discover.sections[0])

  /** Stored order (built-in + plugin widgets seen before) plus newly registered plugin widgets. */
  const allWidgets = $derived.by(() => {
    const live = new Set(slots.homeWidgets.map((x) => x.id))
    const list = layout.d.homeWidgets.filter((w) => !w.id.startsWith('plugin:') || live.has(w.id))
    const have = new Set(list.map((w) => w.id))
    for (const x of slots.homeWidgets) if (!have.has(x.id)) list.push({ id: x.id, visible: true })
    return list
  })
  const visibleWidgets = $derived(editing ? allWidgets : allWidgets.filter((w) => w.visible))
  const pluginWidget = (id: string) => slots.homeWidgets.find((x) => x.id === id)

  /** Persist the full list (keeps plugin widgets that are currently disabled in place). */
  function saveWidgets(list: { id: string; visible: boolean }[]) {
    const ids = new Set(list.map((w) => w.id))
    layout.set({ homeWidgets: [...list, ...layout.d.homeWidgets.filter((w) => !ids.has(w.id))] })
  }

  function moveWidget(from: string, to: string) {
    const l = [...allWidgets]
    const a = l.findIndex((w) => w.id === from), b = l.findIndex((w) => w.id === to)
    if (a < 0 || b < 0 || a === b) return
    const [w] = l.splice(a, 1); l.splice(b, 0, w)
    saveWidgets(l)
  }
  function toggle(id: string) { saveWidgets(allWidgets.map((w) => (w.id === id ? { ...w, visible: !w.visible } : w))) }

  function playOne(list: Track[], i: number, ctx: string) { void p.playTracks(list, i, ctx) }
</script>

<div class="page">
  <div class="hd">
    <div>
      <h1 class="page-title" style="margin-bottom:2px">{greeting}</h1>
      <p class="muted">{lib.tracks.length ? `${plural(lib.tracks.length, 'track')} in your library` : 'Your music, beautifully organised'}</p>
    </div>
    <div class="acts">
      {#if editing}<button class="btn sm" onclick={() => saveWidgets(allWidgets.map((w) => ({ ...w, visible: true })))}><RotateCcw size={14} /> Show all</button>{/if}
      <button class="btn sm" class:primary={editing} onclick={() => (editing = !editing)}>
        {#if editing}<Check size={14} /> Done{:else}<SlidersHorizontal size={14} /> Customize{/if}
      </button>
    </div>
  </div>

  <YearEndCard />

  {#if lib.loaded && lib.tracks.length === 0 && playlistsStore.list.length === 0}
    <Empty icon={Music4} title="Your library is empty" text="Download songs by pasting a link or typing “artist - title”.">
      <button class="btn primary" onclick={() => nav.downloads()}><Download size={15} /> Get music</button>
      <button class="btn" onclick={() => nav.settings('library')}><Library size={15} /> Settings</button>
    </Empty>
  {/if}

  {#each visibleWidgets as w (w.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <section
      class="widget" class:hidden={!w.visible} class:over={editing && overId === w.id && dragId !== w.id} class:editing
      draggable={editing}
      ondragstart={(e) => { dragId = w.id; e.dataTransfer!.setData('text/plain', w.id); e.dataTransfer!.effectAllowed = 'move' }}
      ondragover={(e) => { if (editing && dragId) { e.preventDefault(); overId = w.id } }}
      ondrop={() => { moveWidget(dragId, w.id); dragId = overId = '' }}
      ondragend={() => (dragId = overId = '')}
    >
      <h2 class="section-title">
        {#if editing}<GripVertical size={16} class="dim" />{/if}
        {WIDGET_META[w.id] ?? pluginWidget(w.id)?.title ?? w.id}
        {#if editing}<button class="icon-btn sm" style="margin-left:auto" onclick={() => toggle(w.id)} aria-label={w.visible ? 'Hide widget' : 'Show widget'}>{#if w.visible}<Eye size={15} />{:else}<EyeOff size={15} />{/if}</button>{/if}
      </h2>

      {#if w.id.startsWith('plugin:')}
        {@const pw = pluginWidget(w.id)}
        {#if pw}<PluginOutlet entries={[pw]} />{/if}
      {:else if w.id === 'continue'}
        {#if p.current}
          {@const t = p.current}
          <div class="hero card">
            <Cover path={t.coverPath} title={t.title} size={120} radius={16} />
            <div class="hm">
              <div class="chip accent">{p.playing ? 'Now playing' : 'Paused'}</div>
              <h3 class="ellip hp">{t.title}</h3>
              <div class="muted ellip">{t.artist}{t.album ? ' · ' + t.album : ''}</div>
              <div class="prog"><div style:transform={'scaleX(' + (p.duration ? Math.min(1, p.pos / p.duration) : 0) + ')'}></div></div>
              <div class="dim small">{fmtTime(p.pos)} / {fmtTime(p.duration)}</div>
            </div>
            <button class="btn primary big" onclick={() => (p.playing ? p.pause() : p.play())}><Play size={18} fill="currentColor" /> {p.playing ? 'Pause' : 'Resume'}</button>
          </div>
        {:else if lib.tracks.length}
          {@const lastList = lib.tracks.filter((t) => t.lastPlayed).sort((a, b) => b.lastPlayed! - a.lastPlayed!).slice(0, 12)}
          <CardGrid items={lastList} rows={1}>
            {#snippet children(t)}
              <CoverCard path={t.coverPath} title={t.title} subtitle={t.artist} onplay={() => playOne([t], 0, 'library')} onclick={() => playOne([t], 0, 'library')} oncontext={(e) => ui.openMenu(e, trackMenu([t]))} />
            {/snippet}
          </CardGrid>
        {:else}<p class="hint">Nothing to resume yet.</p>{/if}

      {:else if w.id === 'recent'}
        {#if history === null}<div class="row">{#each Array(6) as _}<div class="skel" style="aspect-ratio:1;border-radius:var(--radius-cover)"></div>{/each}</div>
        {:else if recentTracks.length === 0}<p class="hint">Play something and it will show up here.</p>
        {:else}
          <CardGrid items={recentTracks} rows={2}>
            {#snippet children(t, i)}
              <CoverCard path={t.coverPath} title={t.title} subtitle={t.artist + ' · ' + fmtAgo(history?.find((h) => h.track.id === t.id)?.playedAt)} onplay={() => playOne(recentTracks, i, 'history')} onclick={() => playOne(recentTracks, i, 'history')} oncontext={(e) => ui.openMenu(e, trackMenu([t]))} />
            {/snippet}
          </CardGrid>
        {/if}

      {:else if w.id === 'added'}
        {#if !lib.loaded}<div class="row">{#each Array(6) as _}<div class="skel" style="aspect-ratio:1;border-radius:var(--radius-cover)"></div>{/each}</div>
        {:else}
          {@const list = lib.tracks.slice(0, 30)}
          <CardGrid items={list} rows={2}>
            {#snippet children(t, i)}
              <CoverCard path={t.coverPath} title={t.title} subtitle={t.artist} onplay={() => playOne(list, i, 'library')} onclick={() => playOne(list, i, 'library')} oncontext={(e) => ui.openMenu(e, trackMenu([t]))} />
            {/snippet}
            {#snippet empty()}<p class="hint">Nothing added yet.</p>{/snippet}
          </CardGrid>
        {/if}

      {:else if w.id === 'top'}
        {#if top}
          <div class="topgrid">
            <div class="kpis">
              <div class="kpi card"><b>{fmtLong(top.totalListenedMs)}</b><span class="dim">listened</span></div>
              <div class="kpi card"><b>{top.totalPlays}</b><span class="dim">plays</span></div>
              <div class="kpi card"><b>{top.currentStreakDays}</b><span class="dim">day streak</span></div>
            </div>
            <ol class="toplist">
              {#each top.topTracks.slice(0, 5) as s, i}
                <li>
                  <button onclick={() => playOne(top!.topTracks.map((x) => x.track), i, 'stats')} oncontextmenu={(e) => ui.openMenu(e, trackMenu([s.track]))}>
                    <span class="rk">{i + 1}</span>
                    <Cover path={s.track.coverPath} title={s.track.title} size={40} radius={8} />
                    <span class="m"><span class="ellip t">{s.track.title}</span><span class="ellip dim a">{s.track.artist}</span></span>
                    <span class="dim plays">{plural(s.plays, 'play')}</span>
                  </button>
                </li>
              {:else}<li class="hint">No plays this week yet.</li>{/each}
            </ol>
          </div>
        {:else}<div class="skel" style="height:160px"></div>{/if}

      {:else if w.id === 'playlists'}
        {#if playlistsStore.list.length}
          <CardGrid items={playlistsStore.list} rows={1}>
            {#snippet children(pl)}
              <CoverCard playlist={pl} title={pl.name} subtitle={plural(pl.trackCount, 'track')} onclick={() => nav.playlist(pl.id)} onplay={() => void playPlaylist(pl)} oncontext={(e) => ui.openMenu(e, playlistMenu(pl))} />
            {/snippet}
          </CardGrid>
        {:else}<p class="hint">Create a playlist from the sidebar to see it here.</p>{/if}

      {:else if w.id === 'suggestions'}
        {#if discover.error && !discover.feed}
          <p class="hint">Could not load recommendations. <button class="lnk" onclick={() => void discover.load(false)}>Try again</button></p>
        {:else if !discover.feed}<DiscoverSkeleton sections={1} compact />
        {:else if !madeFor}<p class="hint">Recommendations appear once you have played a few songs and are online.</p>
        {:else}
          <p class="dim small" style="margin:-6px 0 8px">{madeFor.title}</p>
          <div class="sug">
            {#each madeFor.items.slice(0, 6) as rec (rec.id)}<DiscoverCard {rec} compact />{/each}
          </div>
          <button class="seeall" onclick={() => nav.discover()}>See all <ChevronRight size={14} /></button>
        {/if}
      {/if}
    </section>
  {/each}
</div>

<style>
  .hd { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 20px; gap: 12px; flex-wrap: wrap; }
  .acts { display: flex; gap: 8px; }
  .widget { margin-bottom: var(--sp-6); border-radius: var(--radius-lg); transition: opacity var(--t); }
  .widget.editing { padding: 10px; margin: 0 -10px 22px; border: var(--border-w) dashed var(--border); cursor: grab; }
  .widget.hidden { opacity: 0.4; }
  .widget.over { box-shadow: 0 -3px 0 var(--accent); }
  .row { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 8px; }
  .hint { text-align: center; padding: 22px 16px; border: var(--border-w) dashed var(--border); border-radius: var(--radius-lg); color: var(--text-3); font-size: 13px; list-style: none; }
  .plays { white-space: nowrap; font-size: 12.5px; }
  .hero { display: flex; gap: 20px; align-items: center; padding: 18px; min-width: 0; background: linear-gradient(120deg, var(--accent-soft), var(--surface)); }
  .hm { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .hp { font-size: 22px; max-width: 100%; }
  .prog { width: 100%; max-width: 420px; height: 4px; border-radius: calc(4px * var(--radius-scale)); background: var(--slider-track); margin-top: 8px; overflow: hidden; }
  .prog div { height: 100%; width: 100%; background: var(--accent); transform-origin: left center; will-change: transform; }
  .small { font-size: 12px; }
  .big { padding: 12px 24px; }
  .topgrid { display: grid; grid-template-columns: 260px minmax(0, 1fr); gap: 20px; }
  .kpis { display: grid; gap: 10px; }
  .kpi { padding: 12px 16px; display: flex; align-items: baseline; gap: 8px; }
  .kpi b { font-size: 24px; letter-spacing: var(--display-tracking); font-family: var(--font-display); }
  .toplist li button { display: flex; align-items: center; gap: 12px; width: 100%; padding: 6px 10px; border-radius: var(--radius); text-align: left; }
  .toplist li button:hover { background: var(--surface); }
  .rk { width: 18px; text-align: center; color: var(--text-3); font-weight: 700; }
  .m { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .t { font-weight: 600; font-size: 13.5px; }
  .a { font-size: 12px; }
  .sug { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(280px, 100%), 1fr)); gap: 10px; }
  .seeall { display: flex; align-items: center; margin: 6px 0 0 auto; padding: 4px 8px 4px 12px; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .seeall:hover { background: var(--hover); color: var(--text); }
  .lnk { color: var(--accent); font-weight: 600; }
  @container vp (max-width: 1000px) { .topgrid { grid-template-columns: minmax(0, 1fr); } .kpis { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @container vp (max-width: 680px) { .hero { flex-wrap: wrap; } .hero :global(.btn) { width: 100%; justify-content: center; } }
</style>
