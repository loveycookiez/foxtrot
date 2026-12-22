<script lang="ts">
  import Cover from '../Cover.svelte'
  import { yt } from '../../stores/youtube.svelte'
  import { toasts } from '../../stores/toasts.svelte'
  import type { YtVideo } from '../../api'
  import { fmtTime } from '../../util/format'
  import { relDate } from '../../util/youtube'
  import { openExternal } from '../../util/win'
  import { Download, Check, Loader, ExternalLink, RotateCw, TriangleAlert } from '@lucide/svelte'

  let { video }: { video: YtVideo } = $props()
  const st = $derived(yt.stateOf(video))
  const meta = $derived([video.durationMs ? fmtTime(video.durationMs) : '', relDate(video.publishedAt)].filter(Boolean).join(' · '))

  async function open() {
    try { await openExternal(video.url) } catch (e) { toasts.error('Could not open the link: ' + String(e)) }
  }
</script>

<article class="yc">
  <div class="art"><Cover path={video.thumbnail} title={video.title + video.channelTitle} fill size={52} radius={14} /></div>
  <div class="body">
    <div class="tt ellip" title={video.trackTitle}>{video.trackTitle}</div>
    <div class="ar ellip dim" title={video.artist}>{video.artist}</div>
    {#if meta}<div class="mt ellip dim">{meta}</div>{/if}
  </div>
  <div class="acts">
    {#if st.kind === 'idle'}
      <button class="btn sm primary get" onclick={() => void yt.get(video)}><Download size={13} /> Get</button>
    {:else if st.kind === 'library'}
      <span class="btn sm ok get" role="status"><Check size={13} /> Added</span>
    {:else if st.kind === 'review'}
      <button class="btn sm warn get" onclick={() => void yt.act(video)}><TriangleAlert size={13} /> Needs review</button>
    {:else if st.kind === 'failed'}
      <button class="btn sm danger get" onclick={() => void yt.act(video)} title={st.job.error ?? 'Failed. Click to retry'}><RotateCw size={13} /> Retry</button>
    {:else}
      <span class="btn sm get busy" role="status">
        <Loader size={13} class="spin" />
        {st.kind === 'progress' ? st.pct + '%' : st.kind === 'matching' ? 'Matching' : 'Queued'}
      </span>
    {/if}
    <button class="icon-btn sm" onclick={() => void open()} aria-label="Open on YouTube" title="Open on YouTube"><ExternalLink size={15} /></button>
  </div>
</article>

<style>
  .yc { min-width: 0; display: flex; flex-direction: column; gap: 10px; padding: 10px; border-radius: calc(16px * var(--radius-scale)); transition: background var(--t); }
  .yc:hover { background: var(--surface); }
  .body { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .tt { font-weight: 600; font-size: 13.5px; }
  .ar { font-size: 12px; }
  .mt { font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .acts { display: flex; align-items: center; gap: 6px; margin-top: auto; }
  .get { flex: 1; min-width: 0; justify-content: center; white-space: nowrap; }
  .btn.ok { color: var(--success); background: color-mix(in srgb, var(--success) 14%, transparent); pointer-events: none; }
  .btn.warn { color: var(--warn); background: color-mix(in srgb, var(--warn) 14%, transparent); }
  .btn.danger { background: color-mix(in srgb, var(--danger) 12%, transparent); }
  .btn.busy { pointer-events: none; background: var(--accent-soft); color: var(--accent); font-variant-numeric: tabular-nums; }
  .btn.busy :global(.spin) { animation: yc-spin 1s linear infinite; }
  @keyframes yc-spin { to { transform: rotate(360deg); } }
</style>
