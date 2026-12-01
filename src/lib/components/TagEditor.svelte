<script lang="ts">
  import Modal from './Modal.svelte'
  import Cover from './Cover.svelte'
  import { ui } from '../stores/ui.svelte'
  import { library, isTauri, type Track } from '../api'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { lib } from '../stores/library.svelte'
  import { ImagePlus } from '@lucide/svelte'

  let { track }: { track: Track } = $props()
  // svelte-ignore state_referenced_locally
  let f = $state({
    title: track.title, artist: track.artist, album: track.album ?? '', albumArtist: track.albumArtist ?? '',
    genre: track.genre ?? '', year: track.year?.toString() ?? '', trackNo: track.trackNo?.toString() ?? '',
  })
  // svelte-ignore state_referenced_locally
  let cover = $state(track.coverPath)
  let saving = $state(false)

  async function save() {
    saving = true
    const num = (s: string) => (s.trim() && !isNaN(+s) ? Math.round(+s) : null)
    const r = await guard(
      library.updateTrack(track.id, {
        title: f.title.trim(), artist: f.artist.trim(), album: f.album.trim() || null, albumArtist: f.albumArtist.trim() || null,
        genre: f.genre.trim() || null, year: num(f.year), trackNo: num(f.trackNo),
      }), 'Save',
    )
    saving = false
    if (r) { toasts.success('Track updated'); ui.tagEditor = null; void lib.load() }
  }

  async function changeCover() {
    if (!isTauri) { toasts.info('Cover selection is available in the desktop app'); return }
    const { open } = await import('@tauri-apps/plugin-dialog')
    const p = await open({ multiple: false, filters: [{ name: 'Images', extensions: ['jpg', 'jpeg', 'png', 'webp'] }] })
    if (typeof p !== 'string') return
    const t = await guard(library.setCover(track.id, p), 'Cover')
    if (t) { cover = t.coverPath; toasts.success('Cover updated'); void lib.load() }
  }
</script>

<Modal title="Edit info" width={560} onclose={() => (ui.tagEditor = null)}>
  <div class="grid">
    <div class="cv">
      <Cover path={cover} title={track.title} size={140} radius={14} />
      <button class="btn sm" onclick={changeCover}><ImagePlus size={14} /> Change cover</button>
    </div>
    <form onsubmit={(e) => { e.preventDefault(); void save() }}>
      <label>Title<input class="input" bind:value={f.title} /></label>
      <label>Artist<input class="input" bind:value={f.artist} /></label>
      <div class="row">
        <label>Album<input class="input" bind:value={f.album} /></label>
        <label>Album artist<input class="input" bind:value={f.albumArtist} /></label>
      </div>
      <div class="row3">
        <label>Genre<input class="input" bind:value={f.genre} /></label>
        <label>Year<input class="input" inputmode="numeric" bind:value={f.year} /></label>
        <label>Track #<input class="input" inputmode="numeric" bind:value={f.trackNo} /></label>
      </div>
      {#if track.source === 'local'}<p class="dim note">Changes are saved in Foxtrot only; the file is not modified.</p>{/if}
      <p class="dim path ellip" title={track.path}>{track.path}</p>
    </form>
  </div>
  {#snippet footer()}
    <button class="btn ghost" onclick={() => (ui.tagEditor = null)}>Cancel</button>
    <button class="btn primary" disabled={saving || !f.title.trim()} onclick={save}>{saving ? 'Saving…' : 'Save'}</button>
  {/snippet}
</Modal>

<style>
  .grid { display: grid; grid-template-columns: 150px 1fr; gap: 20px; }
  .cv { display: flex; flex-direction: column; gap: 10px; align-items: center; }
  form { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-2); min-width: 0; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .row3 { display: grid; grid-template-columns: 1fr 80px 80px; gap: 10px; }
  .path { font-size: 11.5px; }
  .note { font-size: 12px; }
</style>
