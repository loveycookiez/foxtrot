<script lang="ts">
  import { library, type Track, type TrackFile } from '../api'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { lib } from '../stores/library.svelte'
  import { showPathInExplorer } from '../actions'
  import { fmtSize } from '../util/format'
  import { FolderOpen, Star, Split } from '@lucide/svelte'

  let { track }: { track: Track } = $props()
  let files = $state<TrackFile[]>([])
  let busy = $state(false)

  async function refresh() {
    const f = await library.trackFiles(track.id).catch(() => undefined)
    if (f) files = f
  }
  // reload when the track, its file count, or the library changes
  $effect(() => { track.id; track.fileCount; lib.version; void refresh() })

  const quality = (f: TrackFile) =>
    [f.format.toUpperCase(), f.bitrateKbps ? `${f.bitrateKbps} kbps` : null, f.sampleRate ? `${(f.sampleRate / 1000).toFixed(f.sampleRate % 1000 ? 1 : 0)} kHz` : null, f.bitDepth ? `${f.bitDepth}-bit` : null]
      .filter(Boolean).join(' · ')

  async function makePrimary(f: TrackFile) {
    busy = true
    const t = await guard(library.setPrimaryFile(track.id, f.id), 'Files')
    busy = false
    if (t) { toasts.success('This file will be played'); void lib.load(); void refresh() }
  }
  async function split(f: TrackFile) {
    busy = true
    const t = await guard(library.splitFile(f.id), 'Files')
    busy = false
    if (t) { toasts.success('Moved to its own song'); void lib.load(); void refresh() }
  }
</script>

{#if files.length}
  <div class="files">
    <h4>{files.length > 1 ? `${files.length} files` : 'File'}</h4>
    {#each files as f (f.id)}
      <div class="file" class:gone={!f.available}>
        <div class="ln">
          <span class="q">{quality(f)}</span>
          <span class="dim">{fmtSize(f.fileSize)}</span>
          {#if f.primary && files.length > 1}<span class="chip accent">Primary</span>{/if}
          {#if !f.available}<span class="chip warn">Missing</span>{/if}
        </div>
        <div class="path dim" title={f.path}>{f.path}</div>
        <div class="acts">
          {#if files.length > 1 && !f.primary}
            <button class="btn sm ghost" disabled={busy || !f.available} onclick={() => void makePrimary(f)}><Star size={12} /> Make primary</button>
          {/if}
          {#if files.length > 1}
            <button class="btn sm ghost" disabled={busy} onclick={() => void split(f)}><Split size={12} /> Split into separate song</button>
          {/if}
          <button class="btn sm ghost" onclick={() => void showPathInExplorer(f.path)}><FolderOpen size={12} /> Show in folder</button>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .files { display: flex; flex-direction: column; gap: 6px; margin-top: 14px; }
  h4 { font-size: 12px; color: var(--text-3); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  .file { padding: 8px 10px; border-radius: var(--radius); background: var(--surface); display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .file.gone { opacity: 0.7; }
  .ln { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 12.5px; }
  .q { font-weight: 600; }
  .path { font-size: 11px; word-break: break-all; user-select: text; }
  .acts { display: flex; flex-wrap: wrap; gap: 2px 4px; margin: 2px -6px -2px; }
  .acts .btn { padding: 3px 8px; font-size: 11.5px; }
</style>
