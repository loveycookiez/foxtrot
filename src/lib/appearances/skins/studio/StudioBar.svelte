<script lang="ts">
  /** Clean player bar: transport on the left, a centred now-playing capsule with a thin scrubber, utilities on the right. */
  import Cover from '../../../components/Cover.svelte'
  import SeekBar from '../../../components/SeekBar.svelte'
  import Visualizer from '../../../components/Visualizer.svelte'
  import PluginOutlet from '../../../components/plugins/PluginOutlet.svelte'
  import BarRight from '../../../components/playerbar/BarRight.svelte'
  import { BarModel, fitSlot } from '../../../components/playerbar/model.svelte'
  import { MOD } from '../../../util/platform'
  import { playerStore as p } from '../../../stores/player.svelte'
  import { layout } from '../../../stores/layout.svelte'
  import { nav } from '../../../stores/router.svelte'
  import { toggleFavorite } from '../../../actions'
  import { fmtTime } from '../../../util/format'
  import { word } from '../../registry'
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Heart, Loader } from '@lucide/svelte'

  const m = new BarModel()
  const t = $derived(p.current)
</script>

<footer class="bar studio {m.variant} {m.tier}" bind:clientWidth={m.width} class:top={layout.d.playerBarPos === 'top'}>
  <div class="ctrls">
    <button class="tb" class:on={p.s.shuffle} onclick={() => void p.toggleShuffle()} aria-label="Shuffle" title="Shuffle (S)"><Shuffle size={16} /></button>
    <button class="tb" onclick={() => void p.prev()} aria-label="Previous" title="Previous ({MOD}+←)"><SkipBack size={20} fill="currentColor" /></button>
    <button class="tb play" onclick={() => void p.toggle()} aria-label={p.playing ? 'Pause' : 'Play'} title="Play / pause (Space)">
      {#if p.s.status === 'loading'}<Loader size={26} class="spin" />{:else if p.playing}<Pause size={28} fill="currentColor" />{:else}<Play size={28} fill="currentColor" />{/if}
    </button>
    <button class="tb" onclick={() => void p.next()} aria-label="Next" title="Next ({MOD}+→)"><SkipForward size={20} fill="currentColor" /></button>
    <button class="tb" class:on={p.s.repeat !== 'off'} onclick={() => void p.cycleRepeat()} aria-label="Repeat: {p.s.repeat}" title="Repeat (R)">
      {#if p.s.repeat === 'one'}<Repeat1 size={16} />{:else}<Repeat size={16} />{/if}
    </button>
  </div>

  <div class="now" use:fitSlot={'left'}>
    <div class="cap">
      {#if t}
        <button class="cv" onclick={() => nav.now()} aria-label="Open now playing" title="Now playing"><Cover path={t.coverPath} title={t.title} size={44} radius={5} /></button>
        <div class="mid">
          <div class="meta">
            <button class="ttl ellip" onclick={() => nav.now()}>{t.title}</button>
            <button class="art ellip" onclick={() => nav.artist(t.artist)}>{t.artist}</button>
          </div>
          <div class="seekrow">
            <span class="time">{fmtTime(p.pos)}</span>
            <SeekBar value={p.pos} duration={p.duration} onseek={(ms) => void p.seek(ms)} />
            <span class="time">{fmtTime(p.duration)}</span>
          </div>
        </div>
        {#if layout.d.miniViz}<span class="mv" aria-hidden="true"><Visualizer mini /></span>{/if}
        <button class="fav" class:on={t.favorite} onclick={() => void toggleFavorite(t)} aria-label={t.favorite ? 'Remove from favorites' : 'Add to favorites'} title="Favorite"><Heart size={16} fill={t.favorite ? 'currentColor' : 'none'} /></button>
      {:else}
        <div class="idle">{word('bar.nothing', 'Not playing')}</div>
      {/if}
    </div>
    {#if m.leftItems.length}<div class="slot"><PluginOutlet entries={m.leftItems} compact /></div>{/if}
  </div>

  <BarRight model={m} />
</footer>

<style>
  .bar { height: var(--player-h); display: grid; grid-template-columns: auto minmax(260px, 1fr) auto; align-items: center; gap: 24px; padding: 0 20px; background: var(--playerbar-bg); backdrop-filter: blur(var(--blur-strong)) saturate(var(--saturate)); border-top: 0.5px solid var(--playerbar-border); position: relative; z-index: 30; flex: none; }
  .bar.top { border-top: 0; border-bottom: 0.5px solid var(--playerbar-border); }
  .bar.compact { height: 64px; }
  .bar.floating { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); width: min(1100px, calc(100% - 32px)); border: 0.5px solid var(--playerbar-border); border-radius: var(--radius-xl); box-shadow: var(--shadow-lg); z-index: 40; }
  .bar.floating.top { bottom: auto; top: 12px; }
  .ctrls { display: flex; align-items: center; gap: 4px; }
  .tb { width: 36px; height: 36px; display: grid; place-items: center; color: var(--text); border-radius: 8px; transition: opacity var(--t), background var(--t); }
  .tb:hover { background: var(--hover); }
  .tb:active { opacity: 0.6; }
  .tb.play { width: 44px; height: 44px; }
  .tb.on { color: var(--accent); }
  .now { display: flex; align-items: center; gap: 12px; min-width: 0; justify-content: center; }
  .slot { display: flex; align-items: center; flex: 0 1 auto; min-width: 0; max-width: 35%; }
  .cap { flex: 1; max-width: 620px; min-width: 0; height: 54px; display: flex; align-items: center; gap: 10px; padding: 0 10px 0 5px; border-radius: 9px; background: var(--surface-2); box-shadow: inset 0 0 0 0.5px var(--border); }
  .cv { flex: none; display: block; border-radius: 5px; }
  .mid { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .meta { display: flex; flex-direction: column; align-items: center; min-width: 0; line-height: 1.25; }
  .meta .ttl { font-size: 13px; font-weight: 600; max-width: 100%; }
  .meta .art { font-size: 11.5px; color: var(--text-2); max-width: 100%; }
  .ttl:hover, .art:hover { text-decoration: underline; }
  .seekrow { display: flex; align-items: center; gap: 8px; }
  .time { font-size: 10px; color: var(--text-3); font-variant-numeric: tabular-nums; width: 32px; text-align: center; }
  .mv { width: 22px; height: 16px; flex: none; }
  .fav { width: 28px; height: 28px; display: grid; place-items: center; border-radius: 50%; color: var(--text-3); flex: none; }
  .fav:hover { color: var(--text); background: var(--hover); }
  .fav.on { color: var(--accent); }
  .idle { flex: 1; text-align: center; color: var(--text-3); font-size: 13px; }
  .bar.nw1 { gap: 16px; }
  .bar.nw3, .bar.nw3.compact { grid-template-columns: auto minmax(200px, 1fr) auto; gap: 12px; padding: 0 12px; }
  .bar.nw3 .ctrls > .tb:first-child, .bar.nw3 .ctrls > .tb:last-child, .bar.nw3 .fav, .bar.nw3 .mv { display: none; }
  .bar.nw4, .bar.nw4.compact { grid-template-columns: auto minmax(0, 1fr); gap: 8px; }
  .bar.nw4 :global(.right), .bar.nw4 .cv, .bar.nw4 .now .slot { display: none; }
  .bar.nw5, .bar.nw5.compact { grid-template-columns: minmax(0, 1fr); padding: 0 6px; justify-items: center; }
  .bar.nw5 .now { display: none; }
  @media (max-width: 1180px) { .bar { gap: 14px; padding: 0 14px; } }
</style>
