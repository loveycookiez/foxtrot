<script lang="ts">
  /**
   * Transport controls for fullscreen styles: optional seek row, then
   * [up next | shuffle prev PLAY next repeat | favorite volume]. Auto-hides with the chrome.
   * variant 'full' shows everything, 'minimal' only prev / play / next (+ favorite).
   */
  import Cover from '../../components/Cover.svelte'
  import Slider from '../../components/Slider.svelte'
  import FsProgress from './FsProgress.svelte'
  import { playerStore as p } from '../../stores/player.svelte'
  import { toggleFavorite } from '../../actions'
  import { getFsHost } from './context'
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Volume2, Volume1, VolumeX, Heart, Loader } from '@lucide/svelte'

  let { variant = 'full', seek = true, showNext, showVolume, showFavorite = true, seekMaxWidth }:
    { variant?: 'full' | 'minimal'; seek?: boolean; showNext?: boolean; showVolume?: boolean; showFavorite?: boolean; seekMaxWidth?: number } = $props()

  const host = getFsHost()
  const full = $derived(variant === 'full')
  const t = $derived(p.current)
  const vol = $derived(p.s.muted ? 0 : p.s.volume)
  const next = $derived(p.s.queueIndex !== null ? (p.s.queue[p.s.queueIndex + 1] ?? null) : null)
  const withNext = $derived(showNext ?? full)
  const withVol = $derived(showVolume ?? full)
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ctl fs-ctl" class:minimal={!full} onmouseenter={() => host.hold(true)} onmouseleave={() => host.hold(false)}>
  {#if seek}<FsProgress maxWidth={seekMaxWidth ?? (full ? 1100 : 640)} />{/if}
  <div class="row">
    <div class="side l">
      {#if withNext && next}
        <div class="next" title="Up next: {next.title}">
          <Cover path={next.coverPath} title={next.title} size={40} radius={8} />
          <div class="nm"><span class="lbl">Up next</span><span class="nt ellip">{next.title}</span><span class="na ellip">{next.artist}</span></div>
        </div>
      {/if}
    </div>
    <div class="tr">
      {#if full}<button class="fb" class:on={p.s.shuffle} onclick={() => void p.toggleShuffle()} aria-label="Shuffle" title="Shuffle (S)"><Shuffle size={19} /></button>{/if}
      <button class="fb" onclick={() => void p.prev()} aria-label="Previous" title="Previous"><SkipBack size={24} fill="currentColor" /></button>
      <button class="pp" onclick={() => void p.toggle()} aria-label={p.playing ? 'Pause' : 'Play'} title="Play / pause (Space)">
        {#if p.s.status === 'loading'}<Loader size={26} class="spin" />{:else if p.playing}<Pause size={28} fill="currentColor" />{:else}<Play size={28} fill="currentColor" style="margin-left:3px" />{/if}
      </button>
      <button class="fb" onclick={() => void p.next()} aria-label="Next" title="Next"><SkipForward size={24} fill="currentColor" /></button>
      {#if full}<button class="fb" class:on={p.s.repeat !== 'off'} onclick={() => void p.cycleRepeat()} aria-label="Repeat: {p.s.repeat}" title="Repeat (R)">
        {#if p.s.repeat === 'one'}<Repeat1 size={19} />{:else}<Repeat size={19} />{/if}
      </button>{/if}
    </div>
    <div class="side r">
      {#if t && showFavorite}<button class="fb" class:on={t.favorite} onclick={() => void toggleFavorite(t)} aria-label={t.favorite ? 'Remove from favorites' : 'Add to favorites'} title="Favorite (Shift+F)"><Heart size={20} fill={t.favorite ? 'currentColor' : 'none'} /></button>{/if}
      {#if withVol}
        <div class="vol">
          <button class="fb sm" onclick={() => void p.toggleMute()} aria-label={p.s.muted ? 'Unmute' : 'Mute'} title="Mute (M)">
            {#if vol === 0}<VolumeX size={18} />{:else if vol < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
          </button>
          <Slider value={vol} min={0} max={1} step={0.01} label="Volume" oninput={(v) => void p.setVolume(v)} />
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .ctl { display: flex; flex-direction: column; gap: clamp(2px, 1vh, 10px); width: 100%; position: relative; }
  .row { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); align-items: center; gap: 12px; }
  .side { display: flex; align-items: center; min-width: 0; }
  .side.r { justify-content: flex-end; gap: 6px; }
  .tr { display: flex; align-items: center; gap: 6px; }
  .fb { display: inline-grid; place-items: center; width: 42px; height: 42px; border-radius: 50%; color: var(--fs-fg-2); transition: background var(--t), color var(--t), transform var(--t); }
  .fb.sm { width: 32px; height: 32px; }
  .fb:hover { background: var(--fs-hover); color: var(--fs-fg); }
  .fb:active { transform: scale(0.92); }
  .fb.on { color: var(--accent); }
  .pp { width: 62px; height: 62px; border-radius: 50%; background: var(--fs-play-bg); color: var(--fs-play-fg); display: grid; place-items: center; margin: 0 6px; transition: transform var(--t), box-shadow var(--t); box-shadow: 0 8px 30px rgb(0 0 0 / 0.4); }
  .pp:hover { transform: scale(1.06); box-shadow: 0 8px 36px var(--accent-glow); }
  .pp:active { transform: scale(0.95); }
  .minimal .pp { width: 56px; height: 56px; }
  .minimal :global(.seek .track) { height: 3px; }
  .vol { display: flex; align-items: center; width: clamp(90px, 10vw, 150px); gap: 2px; }
  .next { display: flex; align-items: center; gap: 10px; padding: 6px 12px 6px 6px; border-radius: 14px; background: var(--fs-chip); backdrop-filter: blur(14px); max-width: 100%; min-width: 0; }
  .nm { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .lbl { font-size: 10.5px; text-transform: uppercase; letter-spacing: 0.1em; color: var(--fs-fg-3); font-weight: 700; }
  .nt { font-size: 13px; font-weight: 650; color: var(--fs-fg); }
  .na { font-size: 12px; color: var(--fs-fg-3); }
  @media (max-width: 1000px) {
    .row { grid-template-columns: auto; justify-content: center; }
    .side.l, .side.r .vol { display: none; }
    .side.r { position: absolute; right: 0; bottom: 10px; }
  }
  @media (max-height: 640px) { .pp { width: 52px; height: 52px; } }
</style>
