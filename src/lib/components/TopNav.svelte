<script lang="ts">
  /** Horizontal navigation strip used when layout.navStyle === 'tabs'. */
  import { layout, NAV_META } from '../stores/layout.svelte'
  import { router, nav } from '../stores/router.svelte'
  import { updates } from '../stores/updates.svelte'
  import { ui } from '../stores/ui.svelte'
  import { dl } from '../stores/downloads.svelte'
  import { Home, Search, Compass, Library, Download, BarChart3, Settings, ArrowUpCircle } from '@lucide/svelte'
  import type { Component } from 'svelte'

  const ICONS: Record<string, Component<any>> = { home: Home, search: Search, discover: Compass, library: Library, downloads: Download, stats: BarChart3, settings: Settings }
  function active(id: string) {
    const n = router.name
    return n === id || (id === 'library' && ['artist', 'album'].includes(n)) || (id === 'home' && n === 'now')
  }
</script>

<nav class="tn" aria-label="Main">
  {#each layout.d.navOrder as id (id)}
    {@const I = ICONS[id]}
    <button class="tab" class:active={active(id)} onclick={() => (id === 'library' ? nav.library() : router.go(id))} aria-current={active(id) ? 'page' : undefined}>
      <I size={16} strokeWidth={active(id) ? 2.3 : 1.9} />
      <span>{NAV_META[id]}</span>
      {#if id === 'downloads' && dl.badge > 0}<span class="badge">{dl.badge}</span>{/if}
    </button>
  {/each}
  {#if updates.showNotice && updates.available && !layout.d.sidebarVisible}
    <button class="upd icon-btn sm" onclick={() => (ui.updateModal = true)} title="Update available: {updates.available.version}" aria-label="Update available"><ArrowUpCircle size={16} /></button>
  {/if}
</nav>

<style>
  .upd { margin-left: auto; color: var(--text-3); flex: none; }
  .tn { display: flex; align-items: center; gap: 4px; padding: 6px 14px; background: var(--titlebar-bg); backdrop-filter: blur(var(--blur)); border-bottom: var(--border-w) solid var(--titlebar-border); overflow-x: auto; position: relative; z-index: 35; scrollbar-width: none; }
  .tab { display: inline-flex; align-items: center; gap: 8px; padding: 7px 14px; border-radius: var(--radius-pill); color: var(--text-2); font-weight: 600; font-size: 13px; white-space: nowrap; transition: background var(--t), color var(--t); }
  .tab:hover { background: var(--hover); color: var(--text); }
  .tab.active { background: var(--sidebar-active-bg); color: var(--sidebar-active-fg); }
  .badge { min-width: 18px; height: 18px; padding: 0 5px; border-radius: calc(9px * var(--radius-scale)); background: var(--accent); color: var(--on-accent); font-size: 10.5px; display: grid; place-items: center; font-weight: 700; }
</style>
