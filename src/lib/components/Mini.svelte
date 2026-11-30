<script lang="ts">
  import Cover from './Cover.svelte'
  import SeekBar from './SeekBar.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { windowApi } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { fmtTime } from '../util/format'
  import { Play, Pause, SkipBack, SkipForward, Maximize2, X } from '@lucide/svelte'
  import { win } from '../util/win'

  const t = $derived(p.current)
</script>

<div class="mini" data-tauri-drag-region>
  <Cover path={t?.coverPath} title={t?.title ?? ''} size={96} radius={12} />
  <div class="main" data-tauri-drag-region>
    <div class="top" data-tauri-drag-region>
      <div class="meta" data-tauri-drag-region>
        <div class="ttl ellip" data-tauri-drag-region>{t?.title ?? 'Nothing playing'}</div>
        <div class="art ellip dim" data-tauri-drag-region>{t?.artist ?? ''}</div>
      </div>
      <button class="icon-btn sm" onclick={() => void guard(windowApi.toggleMini())} aria-label="Expand" title="Back to full app"><Maximize2 size={14} /></button>
      <button class="icon-btn sm" onclick={() => win.close()} aria-label="Close"><X size={15} /></button>
    </div>
    <div class="ctrls">
      <button class="icon-btn" onclick={() => void p.prev()} aria-label="Previous"><SkipBack size={18} fill="currentColor" /></button>
      <button class="play" onclick={() => void p.toggle()} aria-label={p.playing ? 'Pause' : 'Play'}>
        {#if p.playing}<Pause size={18} fill="currentColor" />{:else}<Play size={18} fill="currentColor" style="margin-left:2px" />{/if}
      </button>
      <button class="icon-btn" onclick={() => void p.next()} aria-label="Next"><SkipForward size={18} fill="currentColor" /></button>
    </div>
    <div class="seek"><span>{fmtTime(p.pos)}</span><SeekBar value={p.pos} duration={p.duration} onseek={(ms) => void p.seek(ms)} /><span>{fmtTime(p.duration)}</span></div>
  </div>
</div>

<style>
  .mini { height: 100vh; display: flex; gap: 12px; padding: 12px; background: var(--bg); position: relative; overflow: hidden; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: space-between; }
  .top { display: flex; align-items: flex-start; gap: 2px; }
  .meta { flex: 1; min-width: 0; }
  .ttl { font-weight: 650; font-size: 14px; }
  .art { font-size: 12px; }
  .ctrls { display: flex; align-items: center; gap: 6px; }
  .play { width: 36px; height: 36px; border-radius: 50%; background: var(--play-bg); color: var(--play-fg); display: grid; place-items: center; }
  .seek { display: flex; align-items: center; gap: 8px; font-size: 10.5px; color: var(--text-2); font-variant-numeric: tabular-nums; }
</style>
