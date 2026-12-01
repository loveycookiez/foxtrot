<script lang="ts">
  import Modal from './Modal.svelte'
  import Cover from './Cover.svelte'
  import { library, errMsg, type OnlineMatch, type Track } from '../api'
  import { ui } from '../stores/ui.svelte'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { lib } from '../stores/library.svelte'
  import { fmtTime } from '../util/format'
  import { Search, Ban } from '@lucide/svelte'

  let { track }: { track: Track } = $props()
  // svelte-ignore state_referenced_locally
  let q = $state(`${track.artist} ${track.title}`.trim())
  let items = $state<OnlineMatch[]>([])
  let loading = $state(false)
  let error = $state('')
  let busy = $state(false)
  let seq = 0

  async function search(query: string | null) {
    const my = ++seq
    loading = true
    error = ''
    try {
      const r = await library.matchCandidates(track.id, query)
      if (my === seq) items = r
    } catch (e) {
      if (my === seq) { items = []; error = errMsg(e) }
    }
    if (my === seq) loading = false
  }
  void search(null)

  async function apply(c: OnlineMatch | null) {
    busy = true
    const t = await guard(library.applyMatch(track.id, c), 'Match')
    busy = false
    if (!t) return
    toasts.success(c ? 'Missing info filled in from the match' : 'Marked as having no online match')
    ui.matchTrack = null
    void lib.load()
  }
  const pct = (s: number) => Math.round(Math.max(0, Math.min(1, s)) * 100) + '%'
</script>

<Modal title="Find match online" width={620} onclose={() => (ui.matchTrack = null)}>
  <p class="note dim">A match only fills in missing info. It never changes the file.</p>
  <form class="sf" onsubmit={(e) => { e.preventDefault(); void search(q.trim() || null) }}>
    <div class="box"><Search size={14} /><input aria-label="Search online" placeholder="Artist and title" bind:value={q} /></div>
    <button class="btn sm" type="submit" disabled={loading}>Search</button>
  </form>
  <div class="list" aria-busy={loading}>
    {#if loading}
      {#each Array(4) as _}<div class="skel" style="height:56px"></div>{/each}
    {:else if error}
      <p class="msg">Could not reach the online service: {error}</p>
    {:else if !items.length}
      <p class="msg dim">No candidates found. Try a different search.</p>
    {:else}
      {#each items as c (c.id)}
        <div class="cand">
          <Cover path={c.coverUrl} title={c.title} size={44} radius={8} />
          <div class="mt">
            <div class="ellip t" title={c.title}>{c.title}</div>
            <div class="ellip dim s" title={c.artist}>{c.artist}{c.album ? ' · ' + c.album : ''}{c.year ? ' · ' + c.year : ''}{c.durationMs ? ' · ' + fmtTime(c.durationMs) : ''}</div>
          </div>
          <span class="chip" class:ok={c.score >= 0.8} class:warn={c.score < 0.8 && c.score >= 0.5} title="How closely this fits your song">{pct(c.score)}</span>
          <button class="btn sm primary" disabled={busy} onclick={() => void apply(c)}>Use this</button>
        </div>
      {/each}
    {/if}
  </div>
  {#snippet footer()}
    <button class="btn danger mr" disabled={busy} onclick={() => void apply(null)} title="Remember that this song has no online match"><Ban size={14} /> No match</button>
    <button class="btn ghost" onclick={() => (ui.matchTrack = null)}>Close</button>
  {/snippet}
</Modal>

<style>
  .note { font-size: 12.5px; margin-bottom: 10px; }
  .sf { display: flex; gap: 8px; margin-bottom: 10px; }
  .box { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; padding: 0 12px; height: 32px; border-radius: var(--radius-pill); background: var(--surface); border: var(--border-w) solid var(--border); color: var(--text-3); }
  .box:focus-within { border-color: var(--accent); }
  .box input { flex: 1; min-width: 0; background: none; border: 0; outline: none; color: var(--text); }
  .list { display: flex; flex-direction: column; gap: 6px; min-height: 120px; max-height: 50vh; overflow-y: auto; }
  .cand { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: var(--radius); background: var(--surface); }
  .mt { flex: 1; min-width: 0; }
  .t { font-weight: 600; font-size: 13.5px; }
  .s { font-size: 12px; }
  .msg { padding: 24px 8px; text-align: center; font-size: 13px; }
  .mr { margin-right: auto; }
</style>
