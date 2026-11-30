<script lang="ts">
  import Cover from '../components/Cover.svelte'
  import Empty from '../components/Empty.svelte'
  import { downloads as api, type ResolvedInput, type ResolvedTrack, type SearchResult, type SearchSource, type DownloadJob, type DownloadStatus } from '../api'
  import { dl } from '../stores/downloads.svelte'
  import { settings } from '../stores/settings.svelte'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { ui } from '../stores/ui.svelte'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { fmtTime } from '../util/format'
  import { Search, Link2, Download, X, RotateCw, AlertTriangle, Wrench, Check, ClipboardPaste, Trash2, Loader, Eye } from '@lucide/svelte'
  import { onMount } from 'svelte'

  let mode = $state<'smart' | 'search'>('smart')
  let input = $state('')
  let resolving = $state(false)
  let resolved = $state<ResolvedInput | null>(null)
  let resolveError = $state('')
  let checked = $state<Set<number>>(new Set())
  let playlistId = $state<number | ''>('')
  let source = $state<SearchSource>('youtubeMusic')
  let results = $state<SearchResult[] | null>(null)
  let clip = $state('')
  let enqueuing = $state(false)

  const URL_RE = /^https?:\/\/(www\.|m\.|music\.|open\.)?(youtube\.com|youtu\.be|soundcloud\.com|spotify\.com|on\.soundcloud\.com|spotify\.link)\S*/i
  const looksUrl = (s: string) => URL_RE.test(s.trim())
  const fmt = $derived(settings.value.downloadFormat === 'mp3' ? `MP3 ${settings.value.mp3Bitrate}k` : settings.value.downloadFormat.toUpperCase())
  const manual = $derived(playlistsStore.list.filter((p) => !p.smartRules))

  async function checkClipboard() {
    try {
      const t = (await navigator.clipboard.readText()).trim()
      if (looksUrl(t) && t !== input && t !== clip) clip = t
    } catch { /* permission denied or unavailable */ }
  }
  onMount(() => {
    void checkClipboard()
    const f = () => void checkClipboard()
    window.addEventListener('focus', f)
    return () => window.removeEventListener('focus', f)
  })

  async function resolve() {
    const v = input.trim()
    if (!v) return
    clip = ''
    if (mode === 'search') return runSearch()
    resolving = true; resolved = null; resolveError = ''
    try {
      const r = await api.resolve(v)
      resolved = r
      checked = new Set(r.items.map((it, i) => (settings.value.skipDuplicates && it.existingTrackId ? -1 : i)).filter((i) => i >= 0))
    } catch (e) {
      resolveError = String((e as { message?: string })?.message ?? e)
      toasts.error('Could not resolve: ' + resolveError)
    }
    resolving = false
  }
  async function runSearch() {
    resolving = true; results = null
    const r = await guard(api.search(input.trim(), source, 15), 'Search')
    results = r ?? []
    resolving = false
  }
  function toggle(i: number) {
    const n = new Set(checked)
    if (!n.delete(i)) n.add(i)
    checked = n
  }
  async function downloadSelected() {
    if (!resolved) return
    const items = resolved.items.filter((_, i) => checked.has(i))
    if (!items.length) return
    enqueuing = true
    const ids = await guard(api.enqueue(items.map((track) => ({ track, addToPlaylist: playlistId === '' ? null : playlistId }))), 'Download')
    enqueuing = false
    if (ids) { toasts.success(`Queued ${ids.length} download${ids.length === 1 ? '' : 's'}`); resolved = null; input = '' }
  }
  async function downloadResult(r: SearchResult) {
    const track: ResolvedTrack = { title: r.title, artist: r.artist, album: r.album, albumArtist: null, year: null, trackNo: null, genre: null, durationMs: r.durationMs, isrc: r.isrc, coverUrl: r.thumbnailUrl, origin: r.source, audioUrl: r.url, existingTrackId: null }
    const ids = await guard(api.enqueue([{ track, forceUrl: r.url, addToPlaylist: playlistId === '' ? null : playlistId }]), 'Download')
    if (ids) toasts.success(`Queued: ${r.title}`)
  }

  const STATUS: Record<DownloadStatus, { label: string; cls: string }> = {
    queued: { label: 'Queued', cls: '' }, matching: { label: 'Matching', cls: 'accent' }, needsReview: { label: 'Needs review', cls: 'warn' },
    downloading: { label: 'Downloading', cls: 'accent' }, processing: { label: 'Processing', cls: 'accent' }, done: { label: 'Done', cls: 'ok' },
    failed: { label: 'Failed', cls: 'err' }, cancelled: { label: 'Cancelled', cls: '' }, skipped: { label: 'Already in library', cls: '' },
  }
  const running = (j: DownloadJob) => ['queued', 'matching', 'downloading', 'processing'].includes(j.status)
  const finished = $derived(dl.jobs.filter((j) => ['done', 'failed', 'cancelled', 'skipped'].includes(j.status)).length)
  const srcLabel: Record<SearchSource, string> = { youtubeMusic: 'YouTube Music', youtube: 'YouTube', soundcloud: 'SoundCloud', spotify: 'Spotify' }
</script>

<div class="page">
  <h1 class="page-title">Downloads</h1>

  {#if dl.toolsMissing || dl.toolsError || dl.tools?.installing}
    <div class="banner card">
      <Wrench size={20} />
      <div class="bm">
        {#if dl.tools?.installing}
          <b>Installing tools…</b>
          <div class="dim">{dl.toolsProgress ? `${dl.toolsProgress.tool}: ${dl.toolsProgress.message}` : 'Preparing'}</div>
          <div class="bar"><div style:width={(dl.toolsProgress?.progress ?? 0) * 100 + '%'}></div></div>
        {:else if dl.toolsError}
          <b>Could not check download tools</b><div class="dim">The backend is not ready yet.</div>
        {:else}
          <b>Download tools needed</b>
          <div class="dim">Foxtrot needs yt-dlp{dl.tools?.ytDlpVersion ? '' : ' (missing)'} and ffmpeg{dl.tools?.ffmpegVersion ? '' : ' (missing)'}. One click installs them locally.</div>
        {/if}
      </div>
      {#if !dl.tools?.installing}<button class="btn primary" onclick={() => dl.installTools()}>{dl.toolsError ? 'Retry' : 'Install tools'}</button>
      {:else}<Loader size={18} class="spin" />{/if}
    </div>
  {/if}

  <div class="box card">
    <div class="modes">
      <button class:on={mode === 'smart'} onclick={() => (mode = 'smart')}><Link2 size={14} /> Link or “artist - title”</button>
      <button class:on={mode === 'search'} onclick={() => (mode = 'search')}><Search size={14} /> Search sources</button>
    </div>
    <form onsubmit={(e) => { e.preventDefault(); void resolve() }}>
      <input class="in" bind:value={input} placeholder={mode === 'smart' ? 'Paste a YouTube, SoundCloud or Spotify link, or type “Daft Punk - One More Time”' : 'Search for a song…'} aria-label="Download input" />
      {#if mode === 'search'}
        <select class="input src" bind:value={source} aria-label="Source">{#each Object.entries(srcLabel) as [k, l]}<option value={k}>{l}</option>{/each}</select>
      {/if}
      <button class="btn primary" disabled={resolving || !input.trim()}>{#if resolving}<Loader size={15} class="spin" />{:else}<Search size={15} />{/if} {mode === 'smart' ? 'Find' : 'Search'}</button>
    </form>
    {#if clip && !input}
      <button class="clip" onclick={() => { input = clip; clip = ''; void resolve() }}><ClipboardPaste size={14} /> Use link from clipboard: <span class="ellip">{clip}</span></button>
    {/if}
  </div>

  {#if resolveError && !resolving}<p class="err-line"><AlertTriangle size={14} /> {resolveError}</p>{/if}

  {#if resolving && mode === 'smart'}
    <div class="list">{#each Array(3) as _}<div class="skel" style="height:64px"></div>{/each}</div>
  {/if}

  {#if resolved && mode === 'smart'}
    <div class="prev card fade-in">
      <div class="ph">
        <Cover path={resolved.coverUrl} title={resolved.title} size={48} radius={8} />
        <div class="bm"><b class="ellip">{resolved.title}</b><span class="dim">{resolved.kind} · {resolved.items.length} {resolved.items.length === 1 ? 'track' : 'tracks'}</span></div>
        <label class="sel"><input type="checkbox" checked={checked.size === resolved.items.length} onchange={(e) => (checked = e.currentTarget.checked ? new Set(resolved!.items.map((_, i) => i)) : new Set())} /> All</label>
      </div>
      <div class="items">
        {#each resolved.items as it, i}
          <label class="it" class:off={!checked.has(i)}>
            <input type="checkbox" checked={checked.has(i)} onchange={() => toggle(i)} />
            <Cover path={it.coverUrl} title={it.title} size={40} radius={6} />
            <div class="bm"><div class="ellip t">{it.title}</div><div class="ellip dim a">{it.artist}{it.album ? ' · ' + it.album : ''}</div></div>
            {#if it.existingTrackId}<span class="chip warn">Already in library</span>{/if}
            <span class="dim">{fmtTime(it.durationMs)}</span>
            <span class="chip">{fmt}</span>
          </label>
        {/each}
      </div>
      <div class="foot">
        <select class="input pls" bind:value={playlistId} aria-label="Add to playlist">
          <option value="">No playlist</option>
          {#each manual as p}<option value={p.id}>Add to: {p.name}</option>{/each}
        </select>
        <span class="sp"></span>
        <button class="btn ghost" onclick={() => (resolved = null)}>Clear</button>
        <button class="btn primary" disabled={!checked.size || enqueuing} onclick={downloadSelected}><Download size={15} /> Download {checked.size} selected</button>
      </div>
    </div>
  {/if}

  {#if mode === 'search' && results}
    <div class="prev card fade-in">
      {#if results.length === 0}<Empty icon={Search} title="No results" text="Try a different query or source." compact />{/if}
      <div class="items">
        {#each results as r}
          <div class="it">
            <Cover path={r.thumbnailUrl} title={r.title} size={48} radius={6} />
            <div class="bm"><div class="ellip t">{r.title}</div><div class="ellip dim a">{r.artist}{r.viewCount ? ' · ' + Intl.NumberFormat(undefined, { notation: 'compact' }).format(r.viewCount) + ' views' : ''}</div></div>
            <span class="dim">{fmtTime(r.durationMs)}</span>
            <button class="btn sm" onclick={() => downloadResult(r)}><Download size={13} /> Download</button>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <div class="jh">
    <h2 class="section-title" style="margin:0">Queue {#if dl.active}<span class="chip accent">{dl.active} active</span>{/if}</h2>
    {#if finished}<button class="btn sm ghost" onclick={() => dl.clearFinished()}><Trash2 size={13} /> Clear finished</button>{/if}
  </div>

  {#if dl.jobs.length === 0}
    <Empty icon={Download} title="No downloads yet" text="Paste a link above or type a song name. Downloads are matched carefully, and uncertain ones wait for your review." compact />
  {:else}
    <div class="jobs">
      {#each dl.jobs as j (j.id)}
        <div class="job card" class:review={j.status === 'needsReview'}>
          <Cover path={j.request.track.coverUrl} title={j.request.track.title} size={48} radius={8} />
          <div class="bm">
            <div class="ellip t">{j.request.track.title}</div>
            <div class="ellip dim a">{j.request.track.artist}{j.chosen ? ' · ' + j.chosen.channel : ''}</div>
            {#if running(j) && j.status !== 'queued'}
              <div class="bar"><div style:width={Math.max(j.status === 'matching' ? 0.06 : 0, j.progress) * 100 + '%'} class:ind={j.status === 'matching'}></div></div>
            {/if}
            {#if j.error}<div class="je">{j.error}</div>{/if}
          </div>
          <div class="meta">
            <span class="chip {STATUS[j.status].cls}">{#if j.status === 'done'}<Check size={11} />{/if}{STATUS[j.status].label}</span>
            {#if j.status === 'downloading'}<span class="dim sm">{Math.round(j.progress * 100)}%{j.speed ? ' · ' + j.speed : ''}{j.eta ? ' · ' + j.eta : ''}</span>{/if}
          </div>
          {#if j.status === 'needsReview'}<button class="btn sm primary" onclick={() => (ui.reviewJobId = j.id)}><Eye size={13} /> Review</button>{/if}
          {#if running(j) || j.status === 'needsReview'}<button class="icon-btn sm" onclick={() => guard(api.cancel(j.id))} aria-label="Cancel"><X size={15} /></button>{/if}
          {#if j.status === 'failed' || j.status === 'cancelled'}
            {#if j.candidates.length}<button class="btn sm" onclick={() => (ui.reviewJobId = j.id)}>Candidates</button>{/if}
            <button class="icon-btn sm" onclick={() => guard(api.retry(j.id))} aria-label="Retry"><RotateCw size={15} /></button>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .banner { display: flex; gap: 14px; align-items: center; padding: 14px 18px; margin-bottom: 16px; border-color: color-mix(in srgb, var(--warn) 35%, transparent); background: color-mix(in srgb, var(--warn) 7%, transparent); }
  .bm { flex: 1; min-width: 0; }
  .bar { height: 5px; border-radius: calc(4px * var(--radius-scale)); background: var(--surface-3); overflow: hidden; margin-top: 6px; }
  .bar div { height: 100%; background: var(--accent); border-radius: calc(4px * var(--radius-scale)); transition: width 300ms linear; }
  .bar div.ind { animation: ind 1.2s ease-in-out infinite; }
  @keyframes ind { 0%, 100% { opacity: 0.3; } 50% { opacity: 1; } }
  .box { padding: 16px; margin-bottom: 16px; background: linear-gradient(135deg, var(--accent-soft), var(--surface) 60%); }
  .modes { display: flex; gap: 4px; margin-bottom: 12px; }
  .modes button { display: flex; align-items: center; gap: 6px; padding: 5px 12px; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .modes button.on { background: var(--surface-3); color: var(--text); }
  form { display: flex; gap: 10px; }
  .in { flex: 1; min-width: 0; height: 48px; padding: 0 18px; font-size: 15px; border-radius: var(--radius-pill); background: var(--bg-2); border: var(--border-w) solid var(--border); outline: none; transition: border-color var(--t), box-shadow var(--t); user-select: text; }
  .in:focus { border-color: var(--accent); box-shadow: 0 0 0 4px var(--accent-soft); }
  .src { width: 160px; border-radius: var(--radius-pill); height: 48px; }
  form .btn { height: 48px; padding: 0 22px; }
  .clip { display: flex; gap: 8px; align-items: center; margin-top: 10px; padding: 6px 12px; border-radius: var(--radius-pill); background: var(--accent-soft); color: var(--accent); font-size: 12.5px; max-width: 100%; }
  .clip span { max-width: 420px; }
  .err-line { color: var(--danger); display: flex; gap: 6px; align-items: center; margin-bottom: 12px; font-size: 13px; }
  .list { display: flex; flex-direction: column; gap: 8px; margin-bottom: 16px; }
  .prev { margin-bottom: 24px; overflow: hidden; }
  .ph { display: flex; align-items: center; gap: 12px; padding: 14px 16px; border-bottom: var(--border-w) solid var(--border); }
  .sel { display: flex; gap: 6px; align-items: center; font-size: 13px; cursor: pointer; }
  .items { max-height: 380px; overflow-y: auto; padding: 6px; }
  .it { display: flex; align-items: center; gap: 12px; padding: 6px 10px; border-radius: var(--radius-md); cursor: pointer; transition: opacity var(--t), background var(--t); }
  .it:hover { background: var(--surface); }
  .it.off { opacity: 0.5; }
  .t { font-weight: 600; font-size: 13.5px; }
  .a { font-size: 12px; }
  .foot { display: flex; gap: 10px; align-items: center; padding: 12px 16px; border-top: var(--border-w) solid var(--border); }
  .pls { width: 240px; }
  .sp { flex: 1; }
  .jh { display: flex; justify-content: space-between; align-items: center; margin: 8px 0 12px; }
  .jobs { display: flex; flex-direction: column; gap: 8px; }
  .job { display: flex; align-items: center; gap: 14px; padding: 10px 14px; border-radius: calc(14px * var(--radius-scale)); }
  .job.review { border-color: color-mix(in srgb, var(--warn) 50%, transparent); }
  .meta { display: flex; flex-direction: column; align-items: flex-end; gap: 3px; }
  .sm { font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .je { color: var(--danger); font-size: 12px; margin-top: 4px; }
</style>
