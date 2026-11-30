<script lang="ts">
  import { win } from '../util/win'
  import { layout } from '../stores/layout.svelte'
  import { router, nav } from '../stores/router.svelte'
  import { ui } from '../stores/ui.svelte'
  import { MOD } from '../util/platform'
  import AppearancePopover from './AppearancePopover.svelte'
  import logoMark from '../assets/logo-mark.svg'
  import { Minus, Square, X, ChevronLeft, ChevronRight, PanelLeft, Search, Palette } from '@lucide/svelte'

  function submit(e: Event) {
    e.preventDefault()
    nav.search()
  }
</script>

<header class="tb" data-tauri-drag-region>
  <div class="left" data-tauri-drag-region>
    <div class="logo" data-tauri-drag-region>
      <img src={logoMark} width="20" height="20" alt="" draggable="false" data-tauri-drag-region />
      <span data-tauri-drag-region>Foxtrot</span>
    </div>
    <button class="icon-btn sm" onclick={() => (layout.d.sidebarVisible ? layout.set({ sidebarCollapsed: !layout.d.sidebarCollapsed }) : layout.set({ sidebarVisible: true, sidebarCollapsed: false }))} aria-label="Toggle sidebar" title="Toggle sidebar"><PanelLeft size={16} /></button>
    <button class="icon-btn sm" onclick={() => router.back()} aria-label="Back" title="Back"><ChevronLeft size={17} /></button>
    <button class="icon-btn sm" onclick={() => history.forward()} aria-label="Forward" title="Forward"><ChevronRight size={17} /></button>
  </div>

  <form class="search" onsubmit={submit} data-tauri-drag-region>
    <Search size={14} />
    <input
      placeholder="Search your library"
      aria-label="Search"
      bind:value={ui.searchQuery}
      onfocus={() => router.name !== 'search' && nav.search()}
      oninput={() => router.name !== 'search' && nav.search()}
    />
    <button type="button" class="kbd" onclick={() => (ui.palette = true)} title="Command palette ({MOD}+K)" aria-label="Command palette">{MOD} K</button>
  </form>

  <div class="right" data-tauri-drag-region>
    <button class="wc pal" data-appearance-toggle onclick={() => (ui.appearance = !ui.appearance)} aria-label="Appearance" aria-haspopup="dialog" aria-expanded={ui.appearance} title="Appearance: theme, layout, visualizer ({MOD}+Shift+A)"><Palette size={15} /></button>
    <button class="wc" onclick={() => win.minimize()} aria-label="Minimize"><Minus size={15} /></button>
    <button class="wc" onclick={() => win.toggleMaximize()} aria-label="Maximize"><Square size={12} /></button>
    <button class="wc close" onclick={() => win.close()} aria-label="Close"><X size={16} /></button>
  </div>
</header>
{#if ui.appearance}<AppearancePopover />{/if}

<style>
  .tb { height: var(--titlebar-h); display: grid; grid-template-columns: 1fr minmax(260px, 420px) 1fr; align-items: center; padding-left: 12px; background: var(--titlebar-bg); backdrop-filter: blur(var(--blur)); border-bottom: var(--border-w) solid var(--titlebar-border); position: relative; z-index: 40; flex: none; }
  .left { display: flex; align-items: center; gap: 4px; }
  .logo { display: flex; align-items: center; gap: 8px; font-weight: 700; letter-spacing: -0.01em; margin-right: 12px; color: var(--accent); }
  .logo span { color: var(--text); font-size: 13px; font-family: var(--font-display); }
  .search { display: flex; align-items: center; gap: 8px; height: 26px; padding: 0 6px 0 10px; border-radius: var(--radius-pill); background: var(--input-bg); border: var(--border-w) solid var(--border); color: var(--text-3); transition: border-color var(--t), background var(--t); }
  .search:focus-within { border-color: var(--accent); background: var(--surface-2); color: var(--text); }
  .search input { flex: 1; background: none; border: 0; outline: none; font-size: 12.5px; min-width: 0; }
  .kbd { display: inline-flex; align-items: center; gap: 2px; font-size: 10.5px; padding: 1px 6px; border-radius: var(--radius-xs); background: var(--surface-2); color: var(--text-2); }
  .right { display: flex; justify-content: flex-end; height: 100%; }
  .wc { width: 46px; height: 100%; display: grid; place-items: center; color: var(--text-2); transition: background var(--t), color var(--t); }
  .wc:hover { background: var(--hover); color: var(--text); }
  .wc.pal { width: 38px; }
  .wc.close:hover { background: var(--close-hover); color: #fff; }
</style>
