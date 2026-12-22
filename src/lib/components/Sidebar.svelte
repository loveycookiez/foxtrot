<script lang="ts">
  import PlaylistArt from './art/PlaylistArt.svelte'
  import RulesGlyph from './art/RulesGlyph.svelte'
  import PinGlyph from './art/PinGlyph.svelte'
  import { coverDrop, coverDropTarget, initCoverFileDrop } from '../util/playlistCover.svelte'
  import Resizer from './Resizer.svelte'
  import { layout, NAV_META, SECTION_META } from '../stores/layout.svelte'
  import { router, nav } from '../stores/router.svelte'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { dl } from '../stores/downloads.svelte'
  import { ui } from '../stores/ui.svelte'
  import { updates } from '../stores/updates.svelte'
  import { playlistMenu, importPlaylist } from '../playlistActions'
  import { addToPlaylistById } from '../actions'
  import { Home, Search, Compass, Library, Download, BarChart3, Settings, Plus, GripVertical, FileUp, ListMusic, ArrowUpCircle, X } from '@lucide/svelte'
  import type { Component } from 'svelte'
  import { skinComponent, navIcon, word } from '../appearances/registry'
  import DefaultNavItem from './DefaultNavItem.svelte'
  import type { WordKey } from '../appearances/types'

  const ICONS: Record<string, Component<any>> = { home: Home, search: Search, discover: Compass, library: Library, downloads: Download, stats: BarChart3, settings: Settings }
  const collapsed = $derived(layout.d.sidebarCollapsed)
  const Item = $derived(skinComponent('NavItem', DefaultNavItem))
  const navLabel = (id: string) => word(('nav.' + id) as WordKey, NAV_META[id])
  const right = $derived(layout.d.sidebarSide === 'right')
  /** With top tabs the navigation section moves out of the sidebar. */
  const sections = $derived(layout.d.navStyle === 'tabs' ? layout.d.sidebarSections.filter((s) => s !== 'nav') : layout.d.sidebarSections)
  const width = $derived(collapsed ? 68 : layout.d.sidebarWidth)
  let w0 = 0
  let dragKind = $state<'' | 'section' | 'nav' | 'pl'>('')
  let dragId = $state<string>('')
  let overId = $state<string>('')
  let dropPl = $state<number | null>(null)

  function active(id: string) {
    const n = router.name
    return n === id || (id === 'library' && ['artist', 'album'].includes(n)) || (id === 'home' && n === 'now')
  }

  function moveIn<T>(arr: T[], from: T, to: T): T[] {
    const a = arr.indexOf(from), b = arr.indexOf(to)
    if (a < 0 || b < 0 || a === b) return arr
    const out = [...arr]
    out.splice(a, 1)
    out.splice(b, 0, from)
    return out
  }
  function startDrag(e: DragEvent, kind: typeof dragKind, id: string) {
    dragKind = kind
    dragId = id
    e.dataTransfer!.setData('application/x-foxtrot-sidebar', kind + ':' + id)
    e.dataTransfer!.effectAllowed = 'move'
  }
  function over(e: DragEvent, kind: typeof dragKind, id: string) {
    if (dragKind !== kind) return
    e.preventDefault()
    overId = id
  }
  function dropOn(kind: typeof dragKind, id: string) {
    if (dragKind !== kind) return
    if (kind === 'section') layout.set({ sidebarSections: moveIn(layout.d.sidebarSections, dragId, id) })
    else if (kind === 'nav') layout.set({ navOrder: moveIn(layout.d.navOrder, dragId, id) })
    else if (kind === 'pl') {
      const ids = playlistsStore.list.map((p) => String(p.id))
      void playlistsStore.reorder(moveIn(ids, dragId, id).map(Number))
    }
    endDrag()
  }
  function endDrag() { dragKind = ''; dragId = ''; overId = '' }

  function plDragOver(e: DragEvent, id: number, smart: boolean) {
    if (e.dataTransfer?.types.includes('application/x-foxtrot-tracks') && !smart) { e.preventDefault(); dropPl = id }
    else over(e, 'pl', String(id))
  }
  function plDrop(e: DragEvent, id: number) {
    const raw = e.dataTransfer?.getData('application/x-foxtrot-tracks')
    if (raw) {
      e.preventDefault()
      void addToPlaylistById(id, JSON.parse(raw))
      dropPl = null
      return
    }
    dropOn('pl', String(id))
  }

  async function newPlaylist() {
    const name = await ui.prompt({ title: 'New playlist', label: 'Name', confirmLabel: 'Create' })
    if (!name?.trim()) return
    const p = await playlistsStore.create(name.trim())
    if (p) nav.playlist(p.id)
  }
  $effect(() => { void initCoverFileDrop() })
  async function newSmart() {
    ui.smartEditor = { id: null }
  }
</script>

<aside class="side" class:collapsed class:right style:width={width + 'px'}>
  <div class="scroll">
    {#each sections as sec (sec)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <section
        class:over={dragKind === 'section' && overId === sec && dragId !== sec}
        ondragover={(e) => over(e, 'section', sec)}
        ondrop={() => dropOn('section', sec)}
      >
        {#if !collapsed}
          <div class="sh" draggable="true" ondragstart={(e) => startDrag(e, 'section', sec)} ondragend={endDrag} role="presentation">
            <GripVertical size={12} class="grip" />
            <span>{word(('section.' + sec) as WordKey, SECTION_META[sec])}</span>
            {#if sec === 'playlists'}
              <span class="sp"></span>
              <button class="icon-btn sm" onclick={newPlaylist} title="New playlist" aria-label="New playlist"><Plus size={15} /></button>
              <button class="icon-btn sm" onclick={newSmart} title="New smart playlist" aria-label="New smart playlist"><RulesGlyph size={14} /></button>
              <button class="icon-btn sm" onclick={importPlaylist} title="Import M3U" aria-label="Import M3U"><FileUp size={14} /></button>
            {/if}
          </div>
        {/if}

        {#if sec === 'nav'}
          <nav>
            {#each layout.d.navOrder as id (id)}
              {@const I = navIcon(id, ICONS[id])}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="drag" class:over={dragKind === 'nav' && overId === id && dragId !== id}
                draggable="true"
                ondragstart={(e) => startDrag(e, 'nav', id)} ondragover={(e) => over(e, 'nav', id)} ondrop={() => dropOn('nav', id)} ondragend={endDrag}
              >
                <button class="item" class:active={active(id)} onclick={() => (id === 'library' ? nav.library() : router.go(id))} title={navLabel(id)} aria-current={active(id) ? 'page' : undefined}>
                  <Item {id} label={navLabel(id)} icon={I} active={active(id)} {collapsed} badge={id === 'downloads' ? dl.badge : 0} index={layout.d.navOrder.indexOf(id)} />
                </button>
              </div>
            {/each}
          </nav>
        {:else if sec === 'playlists'}
          <div class="pls">
            {#each playlistsStore.list as p (p.id)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="drag" class:over={dragKind === 'pl' && overId === String(p.id) && dragId !== String(p.id)} class:drop={dropPl === p.id || coverDrop.target === p.id}
                use:coverDropTarget={() => p}
                draggable="true"
                ondragstart={(e) => startDrag(e, 'pl', String(p.id))}
                ondragover={(e) => plDragOver(e, p.id, !!p.smartRules)}
                ondragleave={() => (dropPl = null)}
                ondrop={(e) => plDrop(e, p.id)}
                ondragend={() => { endDrag(); dropPl = null }}
                oncontextmenu={(e) => ui.openMenu(e, playlistMenu(p))}
              >
                <button class="item pl" class:active={router.name === 'playlist' && router.route.params[0] === String(p.id)} onclick={() => nav.playlist(p.id)} title={p.name}>
                  <PlaylistArt playlist={p} size={collapsed ? 32 : 28} radius={5} />
                  {#if !collapsed}
                    <span class="ellip">{p.name}</span>
                    {#if p.smartRules}<span class="tag" title="Smart playlist: filled by rules">AUTO</span>{/if}
                    {#if p.pinned}<span class="tag pin" title="Pinned"><PinGlyph size={11} /></span>{/if}
                  {/if}
                </button>
              </div>
            {/each}
            {#if playlistsStore.loaded && playlistsStore.list.length === 0 && !collapsed}
              <div class="emptypl dim"><ListMusic size={16} /> No playlists yet</div>
            {/if}
          </div>
        {/if}
      </section>
    {/each}
  </div>
  {#if updates.showNotice && updates.available}
    <div class="upd" class:col={collapsed}>
      <button class="ub" onclick={() => (ui.updateModal = true)} title="Update available: {updates.available.version}">
        <ArrowUpCircle size={15} />
        {#if !collapsed}<span class="ellip">Update available · {updates.available.version}</span>{/if}
      </button>
      {#if !collapsed}<button class="icon-btn sm" onclick={() => updates.later()} title="Later" aria-label="Hide until next launch"><X size={13} /></button>{/if}
    </div>
  {/if}
  {#if !collapsed}
    <Resizer side={right ? 'left' : 'right'} onstart={() => (w0 = layout.d.sidebarWidth)} onmove={(dx) => layout.set({ sidebarWidth: Math.max(200, Math.min(420, w0 + (right ? -dx : dx))) })} />
  {/if}
</aside>

<style>
  .upd { flex: none; display: flex; align-items: center; gap: 2px; margin: 0 10px 10px; padding: 2px 4px 2px 2px; border-radius: var(--radius); color: var(--text-3); font-size: 12px; }
  .upd.col { justify-content: center; margin: 0 6px 10px; }
  .ub { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-radius: var(--radius); color: inherit; text-align: left; }
  .ub:hover { background: var(--hover); color: var(--text-2); }
  .side { position: relative; flex: none; background: var(--sidebar-bg); backdrop-filter: blur(var(--blur)); border-right: var(--border-w) solid var(--sidebar-border); display: flex; flex-direction: column; min-height: 0; transition: width 160ms var(--ease); }
  .scroll { flex: 1; overflow-y: auto; overflow-x: hidden; padding: 10px 10px 16px; }
  .side.right { border-right: 0; border-left: var(--border-w) solid var(--sidebar-border); }
  section { padding-bottom: 12px; border-radius: var(--radius); }
  section.over { box-shadow: inset 0 2px 0 var(--accent); }
  .sh { display: flex; align-items: center; gap: 2px; padding: 4px 6px 4px 2px; font-size: 11px; font-weight: 700; letter-spacing: var(--label-tracking); text-transform: var(--label-transform); color: var(--text-3); cursor: grab; }
  .sh :global(.grip) { opacity: 0; transition: opacity var(--t); }
  .sh:hover :global(.grip) { opacity: 1; }
  .sp { flex: 1; }
  .drag { border-radius: var(--radius); position: relative; }
  .drag.over { box-shadow: 0 -2px 0 var(--accent); }
  .drag.drop { background: var(--accent-soft); outline: 1.5px dashed var(--accent); }
  .item { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 10px; border-radius: var(--radius); color: var(--text-2); font-weight: 550; transition: background var(--t), color var(--t); position: relative; text-align: left; }
  .item:hover { background: var(--hover); color: var(--text); }
  .item.active { background: var(--sidebar-active-bg); color: var(--sidebar-active-fg); }
  .item.pl { padding: 5px 8px; font-weight: 500; }
  .collapsed .item { justify-content: center; padding: 8px 0; }
  .side :global(.badge) { margin-left: auto; min-width: 20px; height: 20px; padding: 0 6px; border-radius: var(--radius-md); background: var(--accent); color: var(--on-accent); font-size: 11px; display: grid; place-items: center; font-weight: 700; }
  .side :global(.badge.abs) { position: absolute; top: 2px; right: 8px; min-width: 16px; height: 16px; font-size: 10px; padding: 0 4px; }
  .tag { flex: none; font-size: 9.5px; font-weight: 700; letter-spacing: 0.08em; line-height: 1; color: var(--text-3); padding: 2px 4px; border: 1px solid var(--border-strong, var(--border)); border-radius: calc(3px * var(--radius-scale, 1)); }
  .tag.pin { border: 0; padding: 0; display: grid; place-items: center; }
  .emptypl { display: flex; gap: 8px; align-items: center; padding: 8px 10px; font-size: 12.5px; }
</style>
