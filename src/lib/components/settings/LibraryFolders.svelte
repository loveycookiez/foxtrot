<script lang="ts">
  import SettingRow from '../SettingRow.svelte'
  import { settings } from '../../stores/settings.svelte'
  import { scan } from '../../stores/scan.svelte'
  import { dl } from '../../stores/downloads.svelte'
  import { addLibraryFolders, removeLibraryFolder } from '../../libraryFolders'
  import { plural } from '../../util/format'
  import { FolderPlus, X, RefreshCw, TriangleAlert, FolderOpen } from '@lucide/svelte'
  import type { Settings } from '../../api'

  const s = $derived(settings.value)
  const st = $derived(scan.status)
  const set = (p: Partial<Settings>) => settings.update(p)
  const toggles: [keyof Settings, string, string][] = [
    ['scanOnStartup', 'Scan on startup', 'Look for new, changed and removed files each time Foxtrot starts.'],
    ['watchLibraryFolders', 'Watch folders for new files', 'Add songs as soon as they appear in a library folder.'],
    ['matchOnline', 'Match songs online', 'Fill in missing title, artist, album, year and cover when Foxtrot is confident it found the right song. Never forced.'],
    ['groupDuplicates', 'Group duplicate copies', 'Copies of the same song (for example FLAC and MP3) show up as one song with several files.'],
  ]
</script>

<div class="card sec">
  <p class="dim help">Foxtrot only reads these folders. It never changes, moves or renames your files. Songs you download are saved in the download folder below, which is always part of the library.</p>
  <SettingRow label="Library folders" desc="All subfolders are included. The Windows Music folder is used by default." stack>
    <div class="stk">
    <ul class="folders">
      {#each s.libraryFolders ?? [] as f (f)}
        <li><FolderOpen size={14} /><span class="ellip" title={f}>{f}</span>
          <button class="icon-btn sm" onclick={() => removeLibraryFolder(f)} aria-label={'Remove ' + f} title="Remove"><X size={14} /></button></li>
      {:else}
        <li class="dim">No folders added. Add the folders that hold your music.</li>
      {/each}
    </ul>
    <div class="acts"><button class="btn sm" onclick={() => void addLibraryFolders()}><FolderPlus size={14} /> Add folder</button></div>
    </div>
  </SettingRow>
  {#each toggles as [key, label, desc]}
    <SettingRow {label} {desc}>
      <label class="switch"><input type="checkbox" checked={Boolean(s[key])} onchange={(e) => set({ [key]: e.currentTarget.checked })} /><span></span></label>
    </SettingRow>
  {/each}
  <SettingRow label="Scan" desc={st.lastScanAt ? 'Last scan: ' + new Date(st.lastScanAt).toLocaleString() : 'Not scanned yet.'} stack>
    <div class="stk">
    <div class="acts">
      <button class="btn sm" disabled={scan.running} onclick={() => void scan.start(false)}><RefreshCw size={14} /> Scan now</button>
      <button class="btn sm" disabled={scan.running} onclick={() => void scan.start(true)} title="Re-read every file, even unchanged ones">Full rescan</button>
    </div>
    {#if scan.running}
      <div class="prog" role="status" aria-live="polite">
        <div class="ln"><b>{st.phase === 'scanning' ? 'Scanning' : 'Matching online'}</b><span class="dim">{scan.label}</span></div>
        {#if st.phase === 'scanning'}
          <div class="dim small">{st.filesProcessed.toLocaleString()} of {st.filesSeen.toLocaleString()} processed · {st.added.toLocaleString()} added · {st.updated.toLocaleString()} updated · {st.grouped.toLocaleString()} grouped · {st.removed.toLocaleString()} removed{st.failed ? ` · ${st.failed.toLocaleString()} failed` : ''}</div>
          {#if st.current}<div class="dim small ellip" title={st.current}>{st.current}</div>{/if}
        {:else}
          <div class="dim small">{st.matched.toLocaleString()} matched so far</div>
        {/if}
        <div class="bar"><i style:width={(scan.progress ?? 0) * 100 + '%'}></i></div>
      </div>
    {:else if st.lastScanAt && (st.added || st.updated || st.grouped || st.removed || st.matched)}
      <div class="dim small">Last result: {st.added.toLocaleString()} added, {st.updated.toLocaleString()} updated, {st.grouped.toLocaleString()} grouped, {st.removed.toLocaleString()} removed, {st.matched.toLocaleString()} matched online.</div>
    {/if}
    {#if st.unavailableFolders.length}
      <div class="warn" role="alert"><TriangleAlert size={15} />
        <div>These folders could not be reached, so their songs were kept as they are:
          <ul>{#each st.unavailableFolders as f}<li class="ellip" title={f}>{f}</li>{/each}</ul></div></div>
    {/if}
    {#if st.needsFfmpeg > 0}
      <div class="warn" role="alert"><TriangleAlert size={15} />
        <div>{plural(st.needsFfmpeg, 'file')} need the audio tools (ffmpeg) to be read.
          <button class="btn sm" disabled={dl.tools?.installing} onclick={() => void dl.installTools()}>{dl.tools?.installing ? 'Installing…' : 'Install tools'}</button></div></div>
    {/if}
    {#if st.skippedCloud > 0}
      <div class="warn" role="alert"><TriangleAlert size={15} />
        <div>{plural(st.skippedCloud, 'OneDrive file')} {st.skippedCloud === 1 ? 'is' : 'are'} online-only. Make {st.skippedCloud === 1 ? 'it' : 'them'} available offline to add {st.skippedCloud === 1 ? 'it' : 'them'}.</div></div>
    {/if}
    </div>
  </SettingRow>
</div>

<style>
  .sec { padding: 4px 22px; }
  .help { font-size: 12.5px; padding: 14px 0 4px; max-width: 700px; }
  .folders { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .folders li { display: flex; align-items: center; gap: 8px; padding: 5px 6px 5px 12px; border-radius: var(--radius); background: var(--surface); font-size: 13px; min-width: 0; }
  .folders li > span { flex: 1; min-width: 0; }
  .folders li :global(svg) { flex: none; color: var(--text-3); }
  .folders li.dim { padding: 8px 12px; }
  .stk { display: flex; flex-direction: column; gap: 10px; width: 100%; min-width: 0; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
  .small { font-size: 12px; }
  .prog { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .ln { display: flex; gap: 10px; align-items: baseline; font-size: 13px; }
  .bar { height: 5px; border-radius: 3px; background: var(--surface-3); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--accent); transition: width 200ms linear; }
  .warn { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border-radius: var(--radius); background: color-mix(in srgb, var(--warn) 12%, transparent); font-size: 12.5px; min-width: 0; }
  .warn > :global(svg) { flex: none; color: var(--warn); margin-top: 1px; }
  .warn > div { min-width: 0; display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .warn ul { margin: 4px 0 0; padding-left: 16px; max-width: 100%; }
</style>
