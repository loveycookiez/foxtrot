<script lang="ts">
  import Modal from './Modal.svelte'
  import { lyrics as api, errMsg, type LyricsCandidate } from '../api'
  import { playerStore as p } from '../stores/player.svelte'
  import { lyricsStore } from '../stores/lyrics.svelte'
  import { ui } from '../stores/ui.svelte'
  import { onDestroy } from 'svelte'
  import { Search, Check, Loader } from '@lucide/svelte'

  const t = $derived(p.current)
  let q = $state('')
  let results = $state<LyricsCandidate[] | null>(null)
  let busy = $state(false)
  let error = $state('')
  let applying = $state<number | null>(null)
  let seq = 0

  // closing the dialog bumps the sequence so a slow late response is ignored
  onDestroy(() => { seq = -1 })

  const SOURCE: Record<string, string> = { lrclib: 'LRCLIB', netease: 'NetEase', kugou: 'Kugou', youtube: 'YouTube' }

  async function run() {
    if (!t || seq < 0) return
    const my = ++seq
    busy = true
    error = ''
    try {
      const r = await api.search(t.id, q.trim() || null)
      if (my === seq) results = r
    } catch (e) {
      if (my === seq) { results = []; error = errMsg(e) }
    } finally {
      if (my === seq) busy = false
    }
  }
  $effect(() => { if (t && results === null && !busy) void run() })

  function plainOf(c: LyricsCandidate): string {
    if (c.instrumental) return 'Instrumental'
    const text = c.syncedLrc ? c.syncedLrc.replace(/\[[^\]]*\]/g, '') : (c.plain ?? '')
    return text.split('\n').map((l) => l.trim()).filter(Boolean).slice(0, 3).join('\n')
  }
  function diff(c: LyricsCandidate): string {
    if (c.durationMs == null || !t) return ''
    const d = Math.round((c.durationMs - t.durationMs) / 1000)
    return d === 0 ? 'same length' : `${d > 0 ? '+' : '−'}${Math.abs(d)}s`
  }
  async function use(c: LyricsCandidate, i: number) {
    applying = i
    const ok = await lyricsStore.apply(c)
    applying = null
    if (ok) ui.lyricsSearch = false
  }
</script>

<Modal title="Search lyrics" width={640} onclose={() => (ui.lyricsSearch = false)}>
  {#if !t}
    <p class="dim">Play a song first.</p>
  {:else}
    <form class="qrow" onsubmit={(e) => { e.preventDefault(); void run() }}>
      <input class="input" bind:value={q} placeholder="Auto: {t.artist} - {t.title}" aria-label="Lyrics search query" />
      <button class="btn primary" type="submit" disabled={busy}><Search size={14} /> Search</button>
    </form>
    <div class="list">
      {#if busy && !results?.length}
        <div class="loading"><Loader size={18} class="spin" /><span>Searching LRCLIB, NetEase, Kugou, YouTube… this can take up to 25 s. You can close this window at any time.</span></div>
        {#each Array(3) as _}<div class="skel" style="height:84px"></div>{/each}
      {:else if error}
        <p class="err">Search failed: {error}</p>
      {:else if results && results.length === 0}
        <p class="dim center">No lyrics found. Try a different query, such as the original-language title.</p>
      {:else}
        {#each results ?? [] as c, i}
          <div class="res">
            {#if c.source === 'youtube' && c.album}<div class="dim small">YouTube captions ({c.album})</div>{/if}
            <div class="top">
              <span class="chip accent">{SOURCE[c.source] ?? c.source}</span>
              {#if c.syncedLrc}<span class="chip ok">synced</span>{:else if c.instrumental}<span class="chip">instrumental</span>{:else}<span class="chip">plain</span>{/if}
              <div class="ttl ellip"><b>{c.title}</b> <span class="dim">· {c.artist}</span></div>
              <span class="dim small">{diff(c)}</span>
            </div>
            <div class="score" title="Match score {Math.round(c.score * 100)}%"><i style:width={Math.round(c.score * 100) + '%'}></i></div>
            <pre class="prev">{plainOf(c)}</pre>
            <div class="act">
              <span class="dim small">{Math.round(c.score * 100)}% match</span>
              <button class="btn sm primary" disabled={applying !== null} onclick={() => use(c, i)}>
                {#if applying === i}<Loader size={13} class="spin" />{:else}<Check size={13} />{/if} Use these
              </button>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  {/if}
</Modal>

<style>
  .qrow { display: flex; gap: 8px; margin-bottom: 12px; }
  .list { display: flex; flex-direction: column; gap: 8px; max-height: min(56vh, 520px); overflow-y: auto; overflow-x: hidden; min-width: 0; }
  .res { padding: 10px 12px; border: var(--border-w) solid var(--border); border-radius: var(--radius); background: var(--surface); display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .top { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .ttl { flex: 1; min-width: 0; font-size: 13px; }
  .small { font-size: 12px; flex: none; }
  .score { height: 4px; border-radius: calc(4px * var(--radius-scale)); background: var(--surface-3); overflow: hidden; }
  .score i { display: block; height: 100%; background: var(--accent); border-radius: calc(4px * var(--radius-scale)); }
  .prev { font: inherit; font-size: 12.5px; color: var(--text-2); white-space: pre-wrap; overflow-wrap: anywhere; max-height: 4.6em; overflow: hidden; line-height: 1.5; }
  .act { display: flex; align-items: center; justify-content: space-between; }
  .err { color: var(--danger); }
  .loading { display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--text-2); padding: 4px 2px; }
  .center { text-align: center; padding: 20px 0; }
</style>
