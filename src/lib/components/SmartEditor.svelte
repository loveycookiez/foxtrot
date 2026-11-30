<script lang="ts">
  import Modal from './Modal.svelte'
  import { ui } from '../stores/ui.svelte'
  import { playlists as api, type SmartRules, type SmartRule, type Track, type TrackSort } from '../api'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { debounce, fmtTime, plural } from '../util/format'
  import { Plus, X } from '@lucide/svelte'
  import PlaylistArt from './art/PlaylistArt.svelte'
  import { coverMenu } from '../util/playlistCover.svelte'

  let { id }: { id: number | null } = $props()
  const livePl = $derived(id !== null ? playlistsStore.get(id) : undefined)

  const FIELDS: Record<string, { label: string; kind: 'text' | 'num' | 'bool' | 'source' }> = {
    title: { label: 'Title', kind: 'text' }, artist: { label: 'Artist', kind: 'text' }, album: { label: 'Album', kind: 'text' },
    genre: { label: 'Genre', kind: 'text' }, year: { label: 'Year', kind: 'num' }, playCount: { label: 'Play count', kind: 'num' },
    skipCount: { label: 'Skip count', kind: 'num' }, favorite: { label: 'Favorite', kind: 'bool' },
    addedDaysAgo: { label: 'Added (days ago)', kind: 'num' }, lastPlayedDaysAgo: { label: 'Last played (days ago)', kind: 'num' },
    durationSec: { label: 'Duration (sec)', kind: 'num' }, source: { label: 'Source', kind: 'source' },
  }
  const OPS: Record<string, [string, string][]> = {
    text: [['contains', 'contains'], ['notContains', 'does not contain'], ['is', 'is'], ['isNot', 'is not'], ['startsWith', 'starts with']],
    num: [['gt', 'greater than'], ['lt', 'less than'], ['is', 'equals']],
    bool: [['is', 'is']],
    source: [['is', 'is'], ['isNot', 'is not']],
  }
  const SORTS: [TrackSort, string][] = [['addedDesc', 'Recently added'], ['addedAsc', 'Oldest added'], ['title', 'Title'], ['artist', 'Artist'], ['album', 'Album'], ['playCount', 'Most played'], ['lastPlayed', 'Recently played'], ['duration', 'Duration']]

  // svelte-ignore state_referenced_locally
  const existing = id !== null ? playlistsStore.get(id) : undefined
  let name = $state(existing?.name ?? '')
  let rules = $state<SmartRules>(existing?.smartRules ? structuredClone($state.snapshot(existing.smartRules)) : { matchAll: true, rules: [{ field: 'artist', op: 'contains', value: '' }], sort: 'addedDesc', limit: null })
  let preview = $state<Track[] | null>(null)
  let loading = $state(false)

  function setField(r: SmartRule, f: string) {
    r.field = f
    const k = FIELDS[f].kind
    r.op = OPS[k][0][0]
    r.value = k === 'bool' ? true : k === 'num' ? 0 : k === 'source' ? 'youtube' : ''
  }
  const refresh = debounce(async () => {
    loading = true
    const r = await guard(api.previewSmart($state.snapshot(rules) as SmartRules))
    preview = r ?? null
    loading = false
  }, 400)
  $effect(() => { JSON.stringify(rules); refresh() })

  async function save() {
    const snap = $state.snapshot(rules) as SmartRules
    snap.rules = snap.rules.map((r) => (FIELDS[r.field].kind === 'num' ? { ...r, value: Number(r.value) } : r))
    if (id === null) {
      const p = await playlistsStore.create(name.trim(), snap)
      if (p) ui.smartEditor = null
    } else {
      const p = await guard(api.update(id, { name: name.trim(), smartRules: snap }))
      if (p) { await playlistsStore.load(); toasts.success('Smart playlist updated'); ui.smartEditor = null }
    }
  }
</script>

<Modal title={id === null ? 'New smart playlist' : 'Edit smart playlist'} width={680} onclose={() => (ui.smartEditor = null)}>
  <label class="f">Name<input class="input" bind:value={name} placeholder="e.g. Chill favorites" /></label>
  {#if livePl}
    <div class="img">
      <PlaylistArt playlist={livePl} size={56} radius={6} />
      <span class="dim">Image</span>
      <button class="btn sm" onclick={(e) => ui.openMenu(e, coverMenu(livePl))}>Change image</button>
    </div>
  {/if}
  <div class="mt">
    Match
    <select class="input inl" bind:value={rules.matchAll}>
      <option value={true}>all</option><option value={false}>any</option>
    </select>
    of the following rules
  </div>
  <div class="rules">
    {#each rules.rules as r, i}
      {@const kind = FIELDS[r.field].kind}
      <div class="rule">
        <select class="input" value={r.field} onchange={(e) => setField(r, e.currentTarget.value)}>
          {#each Object.entries(FIELDS) as [k, f]}<option value={k}>{f.label}</option>{/each}
        </select>
        <select class="input" bind:value={r.op}>{#each OPS[kind] as [v, l]}<option value={v}>{l}</option>{/each}</select>
        {#if kind === 'bool'}
          <select class="input" bind:value={r.value}><option value={true}>true</option><option value={false}>false</option></select>
        {:else if kind === 'source'}
          <select class="input" bind:value={r.value}>{#each ['youtube', 'soundcloud', 'spotify', 'manual'] as s}<option value={s}>{s}</option>{/each}</select>
        {:else if kind === 'num'}
          <input class="input" type="number" bind:value={r.value} />
        {:else}
          <input class="input" bind:value={r.value} placeholder="value" />
        {/if}
        <button class="icon-btn sm" aria-label="Remove rule" disabled={rules.rules.length <= 1} onclick={() => rules.rules.splice(i, 1)}><X size={14} /></button>
      </div>
    {/each}
    <button class="btn sm" onclick={() => rules.rules.push({ field: 'title', op: 'contains', value: '' })}><Plus size={14} /> Add rule</button>
  </div>
  <div class="row2">
    <label class="f">Sort by<select class="input" bind:value={rules.sort}>{#each SORTS as [v, l]}<option value={v}>{l}</option>{/each}</select></label>
    <label class="f">Limit<input class="input" type="number" min="0" placeholder="No limit" value={rules.limit ?? ''} oninput={(e) => (rules.limit = e.currentTarget.value ? Number(e.currentTarget.value) : null)} /></label>
  </div>
  <div class="pv">
    <div class="pvh">Live preview {#if preview}<span class="chip accent">{plural(preview.length, 'track')}</span>{/if}{#if loading}<span class="dim">updating…</span>{/if}</div>
    {#if preview}
      {#each preview.slice(0, 6) as t}<div class="pr ellip"><b>{t.title}</b> <span class="dim">{t.artist} · {fmtTime(t.durationMs)}</span></div>{/each}
      {#if preview.length > 6}<div class="dim pr">…and {preview.length - 6} more</div>{/if}
      {#if preview.length === 0}<div class="dim pr">No tracks match these rules.</div>{/if}
    {/if}
  </div>
  {#snippet footer()}
    <button class="btn ghost" onclick={() => (ui.smartEditor = null)}>Cancel</button>
    <button class="btn primary" disabled={!name.trim()} onclick={save}>{id === null ? 'Create' : 'Save'}</button>
  {/snippet}
</Modal>

<style>
  .img { display: flex; align-items: center; gap: 12px; margin-top: 12px; }
  .img .dim { flex: 1; font-size: 12.5px; }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-2); }
  .mt { margin: 14px 0 8px; display: flex; gap: 8px; align-items: center; font-size: 13px; }
  .inl { width: 80px; }
  .rules { display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .rule { display: grid; grid-template-columns: 170px 150px 1fr 28px; gap: 8px; width: 100%; }
  .row2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 14px; }
  .pv { margin-top: 16px; padding: 12px; border-radius: var(--radius); background: var(--surface); border: var(--border-w) solid var(--border); font-size: 12.5px; }
  .pvh { display: flex; gap: 8px; align-items: center; font-weight: 600; margin-bottom: 6px; }
  .pr { padding: 2px 0; }
</style>
