<script lang="ts">
  import TrackTable from '../components/TrackTable.svelte'
  import PlaylistArt from '../components/art/PlaylistArt.svelte'
  import RulesGlyph from '../components/art/RulesGlyph.svelte'
  import { coverMenu, coverDrop, coverDropTarget, initCoverFileDrop } from '../util/playlistCover.svelte'
  import { playlistArt } from '../stores/playlistArt.svelte'
  import Empty from '../components/Empty.svelte'
  import { playlists as api, type PlaylistDetail, type Track } from '../api'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { lib } from '../stores/library.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { ui } from '../stores/ui.svelte'
  import { guard } from '../stores/toasts.svelte'
  import { playlistMenu, renamePlaylist } from '../playlistActions'
  import { plural, fmtDuration } from '../util/format'
  import { Play, Shuffle, MoreHorizontal, ListMusic, Pencil, Image as ImageIcon, LoaderCircle } from '@lucide/svelte'

  let { id }: { id: number } = $props()
  let detail = $state<PlaylistDetail | null>(null)
  let missing = $state(false)
  let loading = $state(true)

  async function load() {
    const d = await guard(api.get(id))
    if (d) { detail = d; missing = false; playlistArt.seed(d.playlist, d.tracks) } else if (!detail) missing = true
    loading = false
  }
  $effect(() => { id; playlistsStore.version; lib.version; void load() })

  const pl = $derived(detail?.playlist)
  const tracks = $derived<Track[]>(detail?.tracks ?? [])
  const smart = $derived(!!pl?.smartRules)
  // the list store carries optimistic image changes; prefer it over the fetched detail
  const livePl = $derived(pl ? { ...pl, coverPath: playlistsStore.get(id)?.coverPath ?? pl.coverPath } : undefined)
  $effect(() => { void initCoverFileDrop() })
  const ctx = $derived(`playlist:${id}`)

  function play(shuffle = false) {
    if (!tracks.length) return
    if (shuffle) void p.setShuffle(true)
    void p.playTracks(tracks, shuffle ? Math.floor(Math.random() * tracks.length) : 0, ctx)
  }
  async function move(from: number, to: number) {
    if (detail) {
      const t = [...detail.tracks]
      const [x] = t.splice(from, 1)
      t.splice(to, 0, x)
      detail = { ...detail, tracks: t }
    }
    await guard(api.moveTrack(id, from, to))
    void load()
  }
  async function remove(positions: number[]) {
    await guard(api.removeTracks(id, positions))
    void playlistsStore.load()
    void load()
  }
  async function editDesc() {
    if (!pl) return
    const d = await ui.prompt({ title: 'Description', label: 'Description', value: pl.description ?? '', multiline: true })
    if (d === null) return
    await guard(api.update(id, { description: d }))
    void playlistsStore.load()
  }
</script>

{#if loading}
  <div class="page"><div class="skel" style="height:180px;margin-bottom:20px"></div>{#each Array(6) as _}<div class="skel" style="height:44px;margin-bottom:6px"></div>{/each}</div>
{:else if missing || !pl}
  <Empty icon={ListMusic} title="Playlist not found" text="It may have been deleted." />
{:else}
  <div class="pv">
    <div class="head">
      <div class="mos" class:drop={coverDrop.target === id} use:coverDropTarget={() => pl}>
        {#if livePl}<PlaylistArt playlist={livePl} fill radius={0} />{/if}
        <button class="chg" class:on={playlistsStore.busy.has(id)} onclick={(e) => ui.openMenu(e, coverMenu(livePl ?? pl))} aria-label="Change image">
          {#if playlistsStore.busy.has(id)}<LoaderCircle size={22} class="spin" />{:else}<ImageIcon size={22} /><span>Change image</span>{/if}
        </button>
      </div>
      <div class="info">
        <span class="chip accent">{#if smart}<RulesGlyph size={11} /> Smart playlist{:else}Playlist{/if}</span>
        <h1><button onclick={() => renamePlaylist(pl)} title="Rename">{pl.name}</button></h1>
        <button class="desc muted" onclick={editDesc}>{pl.description || 'Add a description'} <Pencil size={12} /></button>
        <p class="dim">{plural(tracks.length, 'track')} · {fmtDuration(tracks.reduce((a, t) => a + t.durationMs, 0))}</p>
        <div class="acts">
          <button class="btn primary" onclick={() => play()}><Play size={16} fill="currentColor" /> Play</button>
          <button class="btn" onclick={() => play(true)}><Shuffle size={16} /> Shuffle</button>
          {#if smart}<button class="btn" onclick={() => (ui.smartEditor = { id })}><RulesGlyph size={15} /> Edit rules</button>{/if}
          <button class="icon-btn" onclick={(e) => ui.openMenu(e, playlistMenu(pl))} aria-label="More"><MoreHorizontal size={18} /></button>
        </div>
      </div>
    </div>
    {#if tracks.length === 0}
      <Empty icon={ListMusic} title={smart ? 'No tracks match these rules' : 'This playlist is empty'} text={smart ? 'Adjust the rules to see matching tracks.' : 'Drag songs here from the library, or use “Add to playlist” in the right-click menu.'} />
    {:else}
      <div class="tbl"><TrackTable {tracks} context={ctx} reorderable={!smart} onmove={move} onremove={smart ? undefined : remove} /></div>
    {/if}
  </div>
{/if}

<style>
  .pv { height: 100%; display: flex; flex-direction: column; padding: 24px 0 0; min-height: 0; }
  .head { display: flex; gap: 28px; align-items: flex-end; padding: 0 32px 20px; }
  .mos { position: relative; width: 200px; height: 200px; border-radius: calc(var(--radius-lg) * 0.6); overflow: hidden; flex: none; box-shadow: var(--shadow); }
  .mos.drop { outline: 2px dashed var(--accent); outline-offset: 3px; }
  .chg { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; font-size: 12px; font-weight: 650; letter-spacing: 0.02em; color: #fff; background: rgb(0 0 0 / 0.55); opacity: 0; transition: opacity var(--t); }
  .mos:hover .chg, .chg:focus-visible, .chg.on { opacity: 1; }
  h1 { font-size: 40px; letter-spacing: -0.03em; line-height: 1.1; margin: 6px 0 2px; }
  h1 button { font: inherit; letter-spacing: inherit; text-align: left; }
  h1 button:hover { text-decoration: underline; text-decoration-color: var(--text-3); }
  .desc { display: flex; gap: 6px; align-items: center; font-size: 13.5px; margin-bottom: 4px; }
  .desc:hover { color: var(--text); }
  .acts { display: flex; gap: 10px; margin-top: 14px; align-items: center; }
  .tbl { flex: 1; min-height: 0; }
</style>
