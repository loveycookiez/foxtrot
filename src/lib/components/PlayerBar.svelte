<script lang="ts">
  import Cover from './Cover.svelte'
  import { MOD } from '../util/platform'
  import SeekBar from './SeekBar.svelte'
  import Slider from './Slider.svelte'
  import Visualizer from './Visualizer.svelte'
  import PluginOutlet from './plugins/PluginOutlet.svelte'
  import { slots } from '../plugins/slots.svelte'
  import { toggleFullscreen } from '../fullscreen'
  import { playerStore as p } from '../stores/player.svelte'
  import { layout } from '../stores/layout.svelte'
  import { arrangeBar, isPluginBarId, pluginBarId, pluginBarVisible } from '../layouts/playerBar'
  import { ui, type MenuItem } from '../stores/ui.svelte'
  import { nav } from '../stores/router.svelte'
  import { toggleFavorite } from '../actions'
  import { windowApi } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { fmtTime } from '../util/format'
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Volume2, Volume1, VolumeX, Heart, ListMusic, Mic2, Timer, PictureInPicture2, Loader, Maximize } from '@lucide/svelte'

  const t = $derived(p.current)
  const vol = $derived(p.s.muted ? 0 : p.s.volume)

  function wheel(e: WheelEvent) {
    e.preventDefault()
    void p.setVolume(p.s.volume + (e.deltaY < 0 ? 0.05 : -0.05))
  }
  function sleepMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const items: MenuItem[] = [
      ...[15, 30, 45, 60, 90].map((m) => ({ label: `${m} minutes`, action: () => void p.setSleep(m, false) })),
      { label: 'End of this track', action: () => void p.setSleep(null, true) },
      { sep: true },
      { label: 'Off', action: () => void p.setSleep(null, false), disabled: !p.s.sleepTimerMs && !p.s.sleepAtEndOfTrack },
    ]
    ui.openMenuAt(r.left - 60, r.top - items.length * 34 - 10, items)
  }
  const sleepActive = $derived(!!p.s.sleepTimerMs || p.s.sleepAtEndOfTrack)
  let barW = $state(1200)
  const tier = $derived(barW <= 300 ? 'nw1 nw2 nw3 nw4 nw5' : barW <= 560 ? 'nw1 nw2 nw3 nw4' : barW <= 720 ? 'nw1 nw2 nw3' : barW <= 900 ? 'nw1 nw2' : barW <= 1040 ? 'nw1' : '')
  const variant = $derived(layout.d.playerBarVariant)
  const compact = $derived(variant === 'compact')
  const leftItems = $derived(slots.playerBar.filter((x) => x.side === 'left' && pluginBarVisible(layout.d.playerBarButtons, x.pluginId)))
  const rightItems = $derived(slots.playerBar.filter((x) => x.side !== 'left'))
  /** Right-hand group in the user's order (Settings > Layout). Hiding by choice happens here; hiding for
      narrow widths stays in CSS (the nw tiers) and in fitSlot. */
  const bar = $derived(arrangeBar(layout.d.playerBarButtons, [...new Set(rightItems.map((x) => x.pluginId))]))

  /**
   * Plugin chips must never collide with the built-in controls. When a group (left: cover/title,
   * right: transport buttons) runs out of room, hide plugin items one by one, last in order first,
   * until it fits again. Re-runs on resize and whenever the plugin content changes.
   */
  function fitSlot(node: HTMLElement, side: 'left' | 'right') {
    const MIN_TITLE = 130
    let raf = 0
    function fits(): boolean {
      const g = node.getBoundingClientRect()
      if (side === 'left') {
        const meta = node.querySelector<HTMLElement>('.meta')
        if (meta && meta.getBoundingClientRect().width < MIN_TITLE) return false
      }
      for (const c of Array.from(node.children)) {
        const r = c.getBoundingClientRect()
        if (r.width && (r.left < g.left - 1 || r.right > g.right + 1)) return false
      }
      return true
    }
    function run() {
      raf = 0
      const kids = Array.from(node.querySelectorAll<HTMLElement>(':scope > .slot > *'))
      if (!kids.length) return
      for (const k of kids) k.style.removeProperty('display')
      for (let i = kids.length - 1; i >= 0 && !fits(); i--) kids[i].style.setProperty('display', 'none', 'important')
    }
    const queue = () => { if (!raf) raf = requestAnimationFrame(run) }
    const ro = new ResizeObserver(queue)
    ro.observe(node)
    const mo = new MutationObserver(queue)
    mo.observe(node, { childList: true, subtree: true })
    queue()
    return { destroy() { ro.disconnect(); mo.disconnect(); if (raf) cancelAnimationFrame(raf) } }
  }
</script>

<footer class="bar {variant} {tier}" bind:clientWidth={barW} class:left={layout.d.playerBar === 'left'} class:top={layout.d.playerBarPos === 'top'}>
  <div class="now" use:fitSlot={'left'}>
    {#if t}
      <button class="cv" onclick={() => nav.now()} aria-label="Open now playing" title="Now playing"><Cover path={t.coverPath} title={t.title} size={compact ? 40 : 56} radius={compact ? 8 : 10} /></button>
      <div class="meta">
        <div class="trow">
          <button class="ttl ellip" onclick={() => nav.now()}>{t.title}</button>
          {#if layout.d.miniViz}<span class="mv" aria-hidden="true"><Visualizer mini /></span>{/if}
        </div>
        <button class="art ellip" onclick={() => nav.artist(t.artist)}>{t.artist}</button>
      </div>
      <button class="icon-btn" class:on={t.favorite} onclick={() => void toggleFavorite(t)} aria-label={t.favorite ? 'Remove from favorites' : 'Add to favorites'} title="Favorite">
        <Heart size={18} fill={t.favorite ? 'currentColor' : 'none'} />
      </button>
      {#if leftItems.length}<div class="slot"><PluginOutlet entries={leftItems} compact /></div>{/if}
    {:else}
      <div class="none dim">Nothing playing</div>
    {/if}
  </div>

  <div class="center">
    <div class="ctrls">
      <button class="icon-btn" class:on={p.s.shuffle} onclick={() => void p.toggleShuffle()} aria-label="Shuffle" title="Shuffle (S)"><Shuffle size={17} /></button>
      <button class="icon-btn" onclick={() => void p.prev()} aria-label="Previous" title="Previous ({MOD}+←)"><SkipBack size={19} fill="currentColor" /></button>
      <button class="play" onclick={() => void p.toggle()} aria-label={p.playing ? 'Pause' : 'Play'} title="Play / pause (Space)">
        {#if p.s.status === 'loading'}<Loader size={20} class="spin" />{:else if p.playing}<Pause size={20} fill="currentColor" />{:else}<Play size={20} fill="currentColor" style="margin-left:2px" />{/if}
      </button>
      <button class="icon-btn" onclick={() => void p.next()} aria-label="Next" title="Next ({MOD}+→)"><SkipForward size={19} fill="currentColor" /></button>
      <button class="icon-btn" class:on={p.s.repeat !== 'off'} onclick={() => void p.cycleRepeat()} aria-label="Repeat: {p.s.repeat}" title="Repeat (R)">
        {#if p.s.repeat === 'one'}<Repeat1 size={17} />{:else}<Repeat size={17} />{/if}
      </button>
    </div>
    <div class="seekrow">
      <span class="time">{fmtTime(p.pos)}</span>
      <SeekBar value={p.pos} duration={p.duration} onseek={(ms) => void p.seek(ms)} />
      <span class="time">{fmtTime(p.duration)}</span>
    </div>
  </div>

  <div class="right" use:fitSlot={'right'}>
    {#each bar as b (b.id)}
      {#if !b.visible}
        <!-- hidden in Settings > Layout -->
      {:else if isPluginBarId(b.id)}
        <div class="slot"><PluginOutlet entries={rightItems.filter((x) => pluginBarId(x.pluginId) === b.id)} compact /></div>
      {:else if b.id === 'sleep'}
        <button class="icon-btn" class:on={sleepActive} onclick={sleepMenu} aria-label="Sleep timer" title={sleepActive ? 'Sleep timer active' : 'Sleep timer'}><Timer size={17} /></button>
      {:else if b.id === 'lyrics'}
        <button class="icon-btn" class:on={layout.d.rightOpen && layout.d.rightTab === 'lyrics'} onclick={() => layout.openRight('lyrics')} aria-label="Lyrics" title="Lyrics ({MOD}+L)"><Mic2 size={17} /></button>
      {:else if b.id === 'queue'}
        <button class="icon-btn" class:on={layout.d.rightOpen && layout.d.rightTab === 'queue'} onclick={() => layout.openRight('queue')} aria-label="Queue" title="Queue ({MOD}+Q)"><ListMusic size={17} /></button>
      {:else if b.id === 'mini'}
        <button class="icon-btn" onclick={() => void guard(windowApi.toggleMini())} aria-label="Mini player" title="Mini player"><PictureInPicture2 size={16} /></button>
      {:else if b.id === 'fullscreen'}
        <button class="icon-btn" onclick={() => void toggleFullscreen()} aria-label="Fullscreen player" title="Fullscreen (F)"><Maximize size={16} /></button>
      {:else if b.id === 'volume'}
        <div class="vol" onwheel={wheel} role="group" aria-label="Volume">
          <button class="icon-btn" onclick={() => void p.toggleMute()} aria-label={p.s.muted ? 'Unmute' : 'Mute'} title="Mute (M)">
            {#if vol === 0}<VolumeX size={17} />{:else if vol < 0.5}<Volume1 size={17} />{:else}<Volume2 size={17} />{/if}
          </button>
          <Slider value={vol} min={0} max={1} step={0.01} label="Volume" oninput={(v) => void p.setVolume(v)} />
        </div>
      {/if}
    {/each}
  </div>
</footer>

<style>
  .bar { height: var(--player-h); display: grid; grid-template-columns: minmax(0, 1fr) minmax(300px, 2fr) minmax(0, 1fr); align-items: center; gap: 16px; padding: 0 20px; background: var(--playerbar-bg); backdrop-filter: blur(var(--blur-strong)) saturate(var(--saturate)); border-top: var(--border-w) solid var(--playerbar-border); position: relative; z-index: 30; flex: none; }
  .bar.top { border-top: 0; border-bottom: var(--border-w) solid var(--playerbar-border); }
  /* compact: one slim row, transport and seek side by side */
  .bar.compact { height: 64px; grid-template-columns: minmax(0, 1fr) minmax(320px, 2.4fr) minmax(0, 1.3fr); gap: 12px; padding: 0 14px; }
  .compact .center { flex-direction: row; gap: 10px; }
  .compact .ctrls { gap: 2px; }
  .compact .play { width: 36px; height: 36px; }
  .compact .seekrow { max-width: none; flex: 1; }
  /* floating: a rounded dock hovering over the content */
  .bar.floating { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); width: min(1100px, calc(100% - 32px)); border: var(--border-w) solid var(--playerbar-border); border-radius: var(--radius-xl); box-shadow: var(--shadow-lg); background: var(--menu-bg); z-index: 40; }
  .bar.floating.top { bottom: auto; top: 12px; }
  .bar.left { grid-template-columns: minmax(0, 1.2fr) minmax(300px, 2fr) minmax(0, 1.2fr); }
  .now { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .cv { border-radius: var(--radius-cover); transition: transform var(--t); }
  .slot { display: flex; align-items: center; gap: 2px; flex: none; min-width: 0; }
  .now .slot { flex: 0 1 auto; max-width: 45%; }
  .now .slot > :global(*) { flex: 0 1 auto; min-width: 0; }
  .cv:hover { transform: scale(1.04); }
  .meta { display: flex; flex-direction: column; min-width: 0; align-items: flex-start; flex: 1; }
  .trow { display: flex; align-items: center; gap: 8px; max-width: 100%; min-width: 0; }
  .mv { width: 22px; height: 16px; flex: none; }
  .ttl { font-weight: 600; font-size: 14px; max-width: 100%; text-align: left; }
  .art { color: var(--text-2); font-size: 12.5px; max-width: 100%; text-align: left; }
  .ttl:hover, .art:hover { text-decoration: underline; }
  .center { display: flex; flex-direction: column; gap: 2px; align-items: center; min-width: 0; }
  .left .center { align-items: stretch; }
  .ctrls { display: flex; align-items: center; gap: 6px; }
  .left .ctrls { justify-content: flex-start; }
  .play { width: 42px; height: 42px; border-radius: 50%; background: var(--play-bg); color: var(--play-fg); display: grid; place-items: center; transition: transform var(--t), box-shadow var(--t); margin: 0 4px; }
  .play:hover { transform: scale(1.07); box-shadow: 0 4px 18px var(--accent-glow); }
  .play:active { transform: scale(0.95); }
  .seekrow { display: flex; align-items: center; gap: 10px; width: 100%; max-width: 640px; }
  .left .seekrow { max-width: none; }
  .time { font-size: 11.5px; color: var(--text-2); width: 40px; text-align: center; font-variant-numeric: tabular-nums; }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: 2px; }
  .vol { display: flex; align-items: center; width: 110px; gap: 2px; margin-left: 4px; flex: none; }
  .right { min-width: 0; }
  .now :global(.icon-btn) { flex: none; }
  /* Narrow bars (a floating dock next to a wide side panel, small windows): drop the least important controls
     so the three groups never run into each other. Tiers come from the bar's own width (see barW). */
  .bar.nw1 .vol :global(input) { display: none; }
  .bar.nw1 .vol { width: auto; }
  .bar.nw2 .right :global([aria-label="Mini player"]), .bar.nw2 .right :global([aria-label="Sleep timer"]) { display: none; }
  .bar.nw3, .bar.nw3.compact, .bar.nw3.left { grid-template-columns: minmax(0, 1fr) minmax(250px, 2fr) minmax(0, 1fr); }
  .bar.nw3 .right :global([aria-label="Fullscreen player"]) { display: none; }
  .bar.nw3 .now > :global(.icon-btn) { display: none; }
  .bar.nw3 .ctrls { gap: 2px; }
  .bar.nw4, .bar.nw4.compact, .bar.nw4.left { grid-template-columns: auto minmax(0, 1fr) auto; gap: 8px; padding: 0 12px; }
  .bar.nw4 .meta, .bar.nw4 .vol, .bar.nw4 .right :global([aria-label="Lyrics"]) { display: none; }
  .bar.nw4 .ctrls > :global(.icon-btn:first-child), .bar.nw4 .ctrls > :global(.icon-btn:last-child) { display: none; }
  .bar.nw4 .time { width: 32px; }
  .bar.nw4 .slot { display: none; }
  .bar.nw5, .bar.nw5.compact, .bar.nw5.left { grid-template-columns: minmax(0, 1fr); padding: 0 8px; }
  .bar.nw5 .now, .bar.nw5 .right, .bar.nw5 .seekrow { display: none; }
  @media (max-width: 1180px) { .vol { width: 76px; } .bar { gap: 10px; padding: 0 14px; } }
  @media (max-width: 1040px) { .vol :global(input) { display: none; } .vol { width: auto; } }
  .none { font-size: 13px; }
  :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
