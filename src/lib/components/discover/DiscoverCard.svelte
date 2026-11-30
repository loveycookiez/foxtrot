<script lang="ts">
  import Cover from '../Cover.svelte'
  import { discover } from '../../stores/discover.svelte'
  import { ui, type MenuItem } from '../../stores/ui.svelte'
  import { toasts } from '../../stores/toasts.svelte'
  import type { Recommendation } from '../../api'
  import { fmtTime } from '../../util/format'
  import { openExternal } from '../../util/win'
  import { Download, Play, Square, Check, Loader, EllipsisVertical, ThumbsDown, UserX, ExternalLink, Copy, RotateCw, TriangleAlert } from '@lucide/svelte'

  let { rec, compact = false }: { rec: Recommendation; compact?: boolean } = $props()

  const st = $derived(discover.stateOf(rec))
  const previewing = $derived(discover.previewId === rec.id)
  const leaving = $derived(discover.leaving.has(rec.id))
  const canPreview = $derived(!!rec.previewUrl)
  const R = 15.5
  const C = 2 * Math.PI * R

  async function openDeezer() {
    const m = /^deezer:(\d+)$/.exec(rec.id)
    const url = m ? `https://www.deezer.com/track/${m[1]}` : `https://www.deezer.com/search/${encodeURIComponent(rec.artist + ' ' + rec.title)}`
    try {
      await openExternal(url)
    } catch (e) { toasts.error('Could not open the link: ' + String(e)) }
  }
  async function copyName() {
    try { await navigator.clipboard.writeText(`${rec.artist} - ${rec.title}`); toasts.success('Copied') } catch { toasts.error('Could not copy') }
  }
  function menu(e: MouseEvent) {
    const items: MenuItem[] = [
      { label: 'Not interested', icon: ThumbsDown, action: () => discover.notInterested(rec) },
      { label: `Don't recommend ${rec.artist}`, icon: UserX, action: () => discover.dislikeArtist(rec) },
      { sep: true },
      { label: 'Open on Deezer', icon: ExternalLink, action: () => void openDeezer() },
      { label: 'Copy "artist - title"', icon: Copy, action: () => void copyName() },
    ]
    e.preventDefault()
    const b = (e.currentTarget as HTMLElement | null)?.getBoundingClientRect?.()
    if (e.type === 'contextmenu' || !b) ui.openMenu(e, items)
    else ui.openMenuAt(b.left, b.bottom + 4, items)
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<article class="dc" class:compact class:leaving class:previewing oncontextmenu={menu}>
  <div class="art">
    <Cover path={rec.coverUrl} title={rec.title + rec.artist} fill={!compact} size={52} radius={compact ? 8 : 14} />
    {#if canPreview}
      <button class="pv" class:on={previewing} onclick={() => discover.togglePreview(rec)} aria-label={previewing ? 'Stop preview' : 'Preview ' + rec.title} title={previewing ? 'Stop preview' : 'Preview 30 s'}>
        {#if previewing}
          <svg class="ring" viewBox="0 0 36 36" aria-hidden="true">
            <circle cx="18" cy="18" r={R} class="trk" />
            <circle cx="18" cy="18" r={R} class="val" stroke-dasharray={C} stroke-dashoffset={C * (1 - discover.previewProgress)} />
          </svg>
          <Square size={12} fill="currentColor" />
        {:else}
          <Play size={compact ? 13 : 15} fill="currentColor" style="margin-left:2px" />
        {/if}
      </button>
    {/if}
  </div>

  <div class="body">
    <div class="tt ellip" title={rec.title}>{rec.title}</div>
    <div class="ar ellip dim">{rec.artist}{#if rec.durationMs}<span class="dur">{' · ' + fmtTime(rec.durationMs)}</span>{/if}</div>
    <div class="why ellip" title={rec.reason}><i class="dot"></i>{rec.reason}</div>
  </div>

  <div class="acts">
    {#if st.kind === 'idle'}
      <button class="btn sm primary get" onclick={() => void discover.get(rec)}><Download size={13} /> Get</button>
    {:else if st.kind === 'library'}
      <button class="btn sm ok get" onclick={() => void discover.act(rec)} disabled={st.trackId == null} title="In your library. Click to play"><Check size={13} /> In library</button>
    {:else if st.kind === 'review'}
      <button class="btn sm warn get" onclick={() => void discover.act(rec)}><TriangleAlert size={13} /> Needs review</button>
    {:else if st.kind === 'failed'}
      <button class="btn sm danger get" onclick={() => void discover.act(rec)} title={st.job.error ?? 'Failed. Click to retry'}><RotateCw size={13} /> Failed</button>
    {:else}
      <span class="btn sm get busy" role="status">
        <Loader size={13} class="spin" />
        {st.kind === 'progress' ? st.pct + '%' : st.kind === 'matching' ? 'Matching' : 'Queued'}
      </span>
    {/if}
    <button class="icon-btn sm more" onclick={menu} aria-label="More actions" aria-haspopup="menu"><EllipsisVertical size={16} /></button>
  </div>
</article>

<style>
  .dc { position: relative; min-width: 0; display: flex; flex-direction: column; gap: 10px; padding: 10px; border-radius: calc(16px * var(--radius-scale)); transition: background var(--t), opacity 220ms var(--ease), transform 220ms var(--ease); }
  .dc:hover, .dc.previewing { background: var(--surface); }
  .dc.leaving { opacity: 0; transform: scale(0.92); pointer-events: none; }
  .art { position: relative; }
  .pv { position: absolute; right: 8px; bottom: 8px; width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); box-shadow: 0 6px 18px rgb(0 0 0 / 0.45); opacity: 0; transform: translateY(6px); transition: opacity var(--t), transform var(--t) var(--ease), filter var(--t); }
  .dc:hover .pv, .pv:focus-visible, .pv.on { opacity: 1; transform: none; }
  .pv:hover { filter: brightness(1.12); }
  .ring { position: absolute; inset: 0; width: 100%; height: 100%; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 2.5; }
  .ring .trk { stroke: color-mix(in srgb, var(--on-accent) 28%, transparent); }
  .ring .val { stroke: var(--on-accent); stroke-linecap: round; transition: stroke-dashoffset 250ms linear; }
  .body { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .tt { font-weight: 600; font-size: 13.5px; }
  .ar { font-size: 12px; }
  .dur { font-variant-numeric: tabular-nums; }
  .why { display: flex; align-items: center; gap: 6px; font-size: 11.5px; color: var(--text-2); margin-top: 2px; }
  .dot { flex: none; width: 6px; height: 6px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 6px var(--accent-glow); }
  .acts { display: flex; align-items: center; gap: 6px; margin-top: auto; }
  .get { flex: 1; min-width: 0; justify-content: center; white-space: nowrap; }
  .btn.ok { color: var(--success); background: color-mix(in srgb, var(--success) 14%, transparent); }
  .btn.warn { color: var(--warn); background: color-mix(in srgb, var(--warn) 14%, transparent); }
  .btn.danger { background: color-mix(in srgb, var(--danger) 12%, transparent); }
  .btn.busy { pointer-events: none; background: var(--accent-soft); color: var(--accent); font-variant-numeric: tabular-nums; }
  .btn.busy :global(.spin) { animation: dc-spin 1s linear infinite; }
  @keyframes dc-spin { to { transform: rotate(360deg); } }

  /* compact: one row (Home widget) */
  .dc.compact { flex-direction: row; align-items: center; gap: 12px; padding: 8px 10px; border-radius: var(--radius-lg); }
  .compact .art { flex: none; }
  .compact .pv { inset: 0; right: auto; bottom: auto; width: 52px; height: 52px; border-radius: inherit; background: rgb(0 0 0 / 0.5); color: #fff; box-shadow: none; transform: none; }
  .compact .pv.on { background: rgb(0 0 0 / 0.55); }
  .compact .ring { inset: 8px; width: 36px; height: 36px; }
  .compact .ring .trk { stroke: rgb(255 255 255 / 0.3); }
  .compact .ring .val { stroke: var(--accent); }
  .compact .body { flex: 1; }
  .compact .acts { margin-top: 0; flex: none; }
  .compact .get { flex: none; min-width: 84px; }
</style>
