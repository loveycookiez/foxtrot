<script lang="ts">
  /** Hi-fi deck player bar: an LCD readout on the left, bevelled transport keys and a groove seek bar in the middle, labelled buttons on the right. */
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
  import { Play, Pause, SkipBack, SkipForward, Loader } from '@lucide/svelte'

  const m = new BarModel()
  const t = $derived(p.current)
  const trackNo = $derived(t ? String((p.s.queueIndex ?? 0) + 1).padStart(2, '0') : '--')
  const state = $derived(p.s.status === 'loading' ? 'LOAD' : p.playing ? 'PLAY' : t ? 'PAUSE' : 'STOP')
</script>

<footer class="bar deck {m.variant} {m.tier}" bind:clientWidth={m.width} class:top={layout.d.playerBarPos === 'top'}>
  <div class="now" use:fitSlot={'left'}>
    <div class="lcd">
      {#if t}
        <button class="rd" onclick={() => nav.now()} title="Now playing" aria-label="Open now playing">
          <span class="r1"><span class="no">{trackNo}</span><span class="tm">{fmtTime(p.pos)}</span><span class="st">{state}</span></span>
          <span class="r2 meta ellip">{t.title}</span>
          <span class="r3 ellip">{t.artist}</span>
        </button>
        <div class="fl">
          <button class="flag" class:on={t.favorite} onclick={() => void toggleFavorite(t)} aria-label={t.favorite ? 'Remove from favorites' : 'Add to favorites'} title="Favorite">FAV</button>
          <button class="flag" class:on={p.s.shuffle} onclick={() => void p.toggleShuffle()} aria-label="Shuffle" title="Shuffle (S)">SHUF</button>
          <button class="flag" class:on={p.s.repeat !== 'off'} onclick={() => void p.cycleRepeat()} aria-label="Repeat: {p.s.repeat}" title="Repeat (R)">{p.s.repeat === 'one' ? 'REP 1' : 'REP'}</button>
        </div>
        {#if layout.d.miniViz}<span class="vu" aria-hidden="true"><Visualizer mini /></span>{/if}
      {:else}
        <div class="rd idle"><span class="r1"><span class="no">--</span><span class="tm">--:--</span><span class="st">STOP</span></span><span class="r2 meta">{word('bar.nothing', 'NOTHING LOADED')}</span></div>
      {/if}
    </div>
    {#if m.leftItems.length}<div class="slot"><PluginOutlet entries={m.leftItems} compact /></div>{/if}
  </div>

  <div class="center">
    <div class="keys">
      <button class="key" onclick={() => void p.prev()} aria-label="Previous" title="Previous ({MOD}+←)"><SkipBack size={16} fill="currentColor" /></button>
      <button class="key play" onclick={() => void p.toggle()} aria-label={p.playing ? 'Pause' : 'Play'} title="Play / pause (Space)">
        {#if p.s.status === 'loading'}<Loader size={18} class="spin" />{:else if p.playing}<Pause size={18} fill="currentColor" />{:else}<Play size={18} fill="currentColor" />{/if}
      </button>
      <button class="key" onclick={() => void p.next()} aria-label="Next" title="Next ({MOD}+→)"><SkipForward size={16} fill="currentColor" /></button>
    </div>
    <div class="seekrow">
      <span class="time">{fmtTime(p.pos)}</span>
      <SeekBar value={p.pos} duration={p.duration} onseek={(ms) => void p.seek(ms)} />
      <span class="time">{fmtTime(p.duration)}</span>
    </div>
  </div>

  <BarRight model={m} labels />
</footer>

<style>
  .bar { height: var(--player-h); display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(280px, 1.5fr) minmax(0, 1.1fr); align-items: center; gap: 14px; padding: 0 12px; background: var(--playerbar-bg); border-top: 1px solid var(--bevel-hi); box-shadow: 0 -1px 0 var(--playerbar-border); position: relative; z-index: 30; flex: none; }
  .bar.top { border-top: 0; box-shadow: 0 1px 0 var(--playerbar-border); border-bottom: 1px solid var(--bevel-lo); }
  .bar.compact { height: 64px; }
  .bar.floating { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); width: min(1100px, calc(100% - 32px)); border: 1px solid var(--playerbar-border); box-shadow: inset 1px 1px 0 var(--bevel-hi), 2px 3px 0 rgb(0 0 0 / 0.4); z-index: 40; }
  .bar.floating.top { bottom: auto; top: 12px; }
  .now { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .slot { display: flex; align-items: center; flex: 0 1 auto; min-width: 0; max-width: 40%; }
  .lcd { flex: 1; min-width: 0; height: 64px; display: flex; align-items: stretch; gap: 8px; padding: 5px 8px; background: var(--lcd-bg); color: var(--lcd-fg); box-shadow: inset 1px 1px 0 #000, inset -1px -1px 0 var(--bevel-hi); font-family: var(--font-mono); text-shadow: 0 0 6px color-mix(in srgb, var(--lcd-fg) 45%, transparent); overflow: hidden; }
  .rd { flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: center; gap: 2px; text-align: left; color: inherit; }
  .r1 { display: flex; align-items: baseline; gap: 10px; line-height: 1; }
  .no { font-size: 13px; color: var(--lcd-dim); text-shadow: none; }
  .tm { font-size: 22px; font-weight: 700; letter-spacing: 0.04em; font-variant-numeric: tabular-nums; }
  .st { font-size: 10px; letter-spacing: 0.14em; margin-left: auto; opacity: 0.8; }
  .r2 { font-size: 12.5px; line-height: 1.2; max-width: 100%; }
  .r3 { font-size: 11px; line-height: 1.2; color: var(--lcd-dim); filter: brightness(1.6); text-shadow: none; max-width: 100%; }
  .rd:hover .r2 { text-decoration: underline; }
  .fl { display: flex; flex-direction: column; justify-content: center; gap: 3px; flex: none; }
  .flag { font: 700 9px/1 var(--font-mono); letter-spacing: 0.1em; padding: 3px 4px; border: 1px solid var(--lcd-dim); color: var(--lcd-dim); text-shadow: none; min-width: 38px; }
  .flag:hover { color: var(--lcd-fg); }
  .flag.on { background: var(--lcd-fg); color: var(--lcd-bg); border-color: var(--lcd-fg); }
  .vu { width: 34px; flex: none; align-self: stretch; padding: 4px 0; }
  .center { display: flex; flex-direction: column; align-items: stretch; gap: 6px; min-width: 0; }
  .keys { display: flex; justify-content: center; gap: 5px; }
  .key { width: 46px; height: 28px; display: grid; place-items: center; color: var(--text); background: var(--play-bg); border: 1px solid var(--bevel-lo); border-radius: 2px; box-shadow: inset 1px 1px 0 var(--bevel-hi), inset -1px -1px 0 rgb(0 0 0 / 0.25); }
  .key.play { width: 64px; color: var(--accent); }
  .key:active { box-shadow: inset 1px 1px 0 var(--bevel-lo); background: var(--surface-2); padding-top: 1px; padding-left: 1px; }
  .seekrow { display: flex; align-items: center; gap: 8px; }
  .time { font: 11px var(--font-mono); color: var(--text-2); font-variant-numeric: tabular-nums; width: 40px; text-align: center; }
  .bar.nw3, .bar.nw3.compact { grid-template-columns: minmax(0, 1fr) minmax(230px, 1.4fr) minmax(0, 0.9fr); }
  .bar.nw4, .bar.nw4.compact { grid-template-columns: minmax(0, 1fr) auto; gap: 8px; padding: 0 8px; }
  .bar.nw4 :global(.right) { display: none; }
  .bar.nw4 .fl, .bar.nw4 .vu, .bar.nw4 .now .slot { display: none; }
  .bar.nw4 .center { width: 220px; }
  .bar.nw5, .bar.nw5.compact { grid-template-columns: minmax(0, 1fr); padding: 0 6px; }
  .bar.nw5 .now, .bar.nw5 .seekrow { display: none; }
  @media (max-width: 1180px) { .time { width: 34px; } .vu { display: none; } }
</style>
