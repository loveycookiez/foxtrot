<script lang="ts">
  import Cover from './Cover.svelte'
  import Empty from './Empty.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { ui } from '../stores/ui.svelte'
  import { nav } from '../stores/router.svelte'
  import { fmtTime, fmtSize, fmtDate } from '../util/format'
  import { showInExplorer } from '../actions'
  import TrackFiles from './TrackFiles.svelte'
  import MatchStatus from './MatchStatus.svelte'
  import { Info, Pencil, FolderOpen } from '@lucide/svelte'

  const t = $derived(p.current)
  const rows = $derived(t ? ([
    ['Album', t.album], ['Album artist', t.albumArtist], ['Genre', t.genre], ['Year', t.year], ['Track', t.trackNo],
    ['Duration', fmtTime(t.durationMs)], ['Format', t.format.toUpperCase() + (t.bitrateKbps ? ` · ${t.bitrateKbps} kbps` : '')],
    ['Size', fmtSize(t.fileSize)], ['Loudness', t.loudnessLufs != null ? t.loudnessLufs.toFixed(1) + ' LUFS' : null],
    ['Source', t.source === 'local' ? 'Your music folders' : t.source], ['Files', t.fileCount > 1 ? t.fileCount + ' copies' : null], ['Plays', t.playCount], ['Skips', t.skipCount], ['Added', fmtDate(t.addedAt)],
  ] as [string, string | number | null][]).filter((r) => r[1] !== null && r[1] !== '') : [])
</script>

<div class="info">
  {#if !t}
    <Empty icon={Info} title="No track selected" text="Track details show up here." compact />
  {:else}
    <div class="cv"><Cover path={t.coverPath} title={t.title} fill radius={16} /></div>
    <h3 class="ttl">{t.title}</h3>
    <button class="link muted" onclick={() => nav.artist(t.artist)}>{t.artist}</button>
    <div class="acts">
      <button class="btn sm" onclick={() => (ui.tagEditor = t)}><Pencil size={13} /> Edit info</button>
      <button class="btn sm" onclick={() => void showInExplorer(t)}><FolderOpen size={13} /> Show file</button>
    </div>
    <dl>
      {#each rows as [k, v]}<dt>{k}</dt><dd class="ellip" title={String(v)}>{v}</dd>{/each}
    </dl>
    <MatchStatus track={t} />
    {#if t.fileCount > 1 || t.source === 'local'}<TrackFiles track={t} />{:else}<div class="path dim" title={t.path}>{t.path}</div>{/if}
  {/if}
</div>

<style>
  .info { padding: 16px; overflow-y: auto; height: 100%; display: flex; flex-direction: column; align-items: stretch; gap: 4px; }
  .cv { margin-bottom: 10px; filter: drop-shadow(0 12px 24px rgb(0 0 0 / 0.35)); }
  .ttl { font-size: 18px; }
  .link { text-align: left; font-size: 14px; }
  .acts { display: flex; gap: 8px; margin: 10px 0; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 14px; font-size: 12.5px; margin-top: 6px; }
  dt { color: var(--text-3); }
  dd { text-align: right; }
  .path { font-size: 11px; word-break: break-all; margin-top: 12px; user-select: text; }
</style>
