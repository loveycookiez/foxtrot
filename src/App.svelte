<script lang="ts">
  import { onMount } from 'svelte'
  import Titlebar from './lib/components/Titlebar.svelte'
  import TopNav from './lib/components/TopNav.svelte'
  import Sidebar from './lib/components/Sidebar.svelte'
  import RightPanel from './lib/components/RightPanel.svelte'
  import PlayerBar from './lib/components/PlayerBar.svelte'
  import Mini from './lib/components/Mini.svelte'
  import ContextMenu from './lib/components/ContextMenu.svelte'
  import Toasts from './lib/components/Toasts.svelte'
  import Dialogs from './lib/components/Dialogs.svelte'
  import CommandPalette from './lib/components/CommandPalette.svelte'
  import Fullscreen from './lib/components/Fullscreen.svelte'
  import PluginOutlet from './lib/components/plugins/PluginOutlet.svelte'
  import PluginWindow from './lib/components/plugins/PluginWindow.svelte'
  import Home from './lib/views/Home.svelte'
  import Library from './lib/views/Library.svelte'
  import ArtistView from './lib/views/ArtistView.svelte'
  import AlbumView from './lib/views/AlbumView.svelte'
  import PlaylistView from './lib/views/PlaylistView.svelte'
  import SearchView from './lib/views/SearchView.svelte'
  import Discover from './lib/views/Discover.svelte'

  import { settings } from './lib/stores/settings.svelte'
  import { playerStore as p } from './lib/stores/player.svelte'
  import { lib } from './lib/stores/library.svelte'
  import { playlistsStore } from './lib/stores/playlists.svelte'
  import { dl } from './lib/stores/downloads.svelte'
  import { scan } from './lib/stores/scan.svelte'
  import { updates } from './lib/stores/updates.svelte'
  import { layout } from './lib/stores/layout.svelte'
  import { router, nav } from './lib/stores/router.svelte'
  import { ui } from './lib/stores/ui.svelte'
  import { windowLabel } from './lib/util/win'
  import { toggleFavorite } from './lib/actions'
  import { setFullscreen, toggleFullscreen, fsToggles, getFsStyle } from './lib/fullscreen'
  import { isTauri, updatesApi } from './lib/api'
  import { startThemeManager, themeManager } from './lib/themes/manager.svelte'
  import { getTheme } from './lib/themes/registry'
  import { applyLayout } from './lib/layouts/registry'
  import { applyAppearance, skinComponent } from './lib/appearances/registry'
  import { startSkinManager } from './lib/appearances/manager.svelte'
  import { getVisualizer } from './lib/visualizers/registry'
  import { startPlugins } from './lib/plugins/host.svelte'
  import { slots } from './lib/plugins/slots.svelte'

  const label = windowLabel()
  const isMini = label === 'mini'
  const isOverlay = label.startsWith('overlay-')
  const isMain = !isMini && !isOverlay

  startThemeManager()
  startSkinManager()
  if (isMain) startPlugins()

  onMount(() => {
    void settings.init()
    void p.init()
    if (isMain) { void lib.init(); void playlistsStore.init(); void dl.init(); void scan.init(); void updates.init() }
    if (!isTauri && isMain) applyQaParams()
    if (isMain) void startupDialogs()
  })

  let changelogCurrent = $state<string | null>(null)
  /** After an update (previous launch version differs) show the changelog once; otherwise the usual tour. */
  async function startupDialogs() {
    try {
      const [v] = await Promise.all([updatesApi.versionInfo(), waitFor(() => settings.loaded)])
      if (v.previous && v.previous !== v.current && settings.value.showChangelog) {
        changelogCurrent = v.current
        ui.changelog = { since: v.previous, title: `What's new in Foxtrot ${v.current}` }
        return
      }
    } catch { /* fall through to the tour */ }
    maybeShowWhatsNew()
  }
  function waitFor(cond: () => boolean, ms = 8000) {
    return new Promise<void>((resolve) => {
      const t0 = Date.now()
      const i = setInterval(() => { if (cond() || Date.now() - t0 > ms) { window.clearInterval(i); resolve() } }, 50)
    })
  }

  /** Bump when a release deserves the tour; each value is shown once per install. */
  const WHATS_NEW = '2'
  function maybeShowWhatsNew() {
    try {
      const q = new URLSearchParams(location.search)
      if (!isTauri && ['theme', 'layout', 'appearance', 'fs', 'viz', 'plugins', 'fresh', 'play', 'lyrics'].some((k) => q.has(k))) return
      if (localStorage.getItem('foxtrot.whatsnew') === WHATS_NEW) return
      setTimeout(() => {
        if (ui.fullscreen) return
        try { localStorage.setItem('foxtrot.whatsnew', WHATS_NEW) } catch { /* storage unavailable */ }
        ui.whatsNew = true
      }, 1500)
    } catch { /* storage unavailable: skip the tour */ }
  }

  /**
   * Browser mock test hooks (see docs/EXTENDING.md > Testing): ?theme=<id> &layout=<id> &appearance=<id> &fs=<styleId>
   * &viz=<vizId> &lyrics=1 &play &plugins=a,b (&fresh ignores stored layout). ?mini and
   * ?overlay=<pluginId> render the other window kinds.
   */
  function applyQaParams() {
    const q = new URLSearchParams(location.search)
    const ap = q.get('appearance')
    if (ap && !applyAppearance(ap, { silent: true })) console.warn('[qa] unknown appearance', ap)
    const th = q.get('theme')
    if (th) { if (getTheme(th)) themeManager.preview(th); else console.warn('[qa] unknown theme', th) }
    const lay = q.get('layout')
    if (lay && !applyLayout(lay, { silent: true })) console.warn('[qa] unknown layout', lay)
    if (q.has('fs')) {
      ui.fullscreen = true
      const m = q.get('fs')
      if (m && getFsStyle(m)) layout.set({ fsStyle: m })
      else if (m) console.warn('[qa] unknown fullscreen style', m)
    }
    if (q.has('lyrics')) layout.set({ fsLyrics: q.get('lyrics') !== '0' })
    const viz = q.get('viz')
    if (viz) {
      if (viz === 'off') layout.set({ vizEnabled: false })
      else if (getVisualizer(viz)) layout.set({ vizStyle: viz, vizEnabled: true, fsViz: { ...layout.d.fsViz, [layout.d.fsStyle]: true } })
      else console.warn('[qa] unknown visualizer', viz)
    }
  }

  function typing(t: EventTarget | null) {
    const el = t as HTMLElement | null
    return !!el && (['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName) || el.isContentEditable)
  }

  /** Fields where Space must insert a space instead of toggling playback. */
  function textField(t: EventTarget | null) {
    const el = t as HTMLElement | null
    if (!el || !el.tagName) return false
    if (el.isContentEditable || el.tagName === "TEXTAREA") return true
    if (el.tagName === "INPUT") return ["text", "search", "url", "number", "password", "email", "tel", ""].includes((el as HTMLInputElement).type)
    // hotkey-capture buttons need to receive Space themselves
    return !!el.closest?.(".cap")
  }
  const isSpace = (e: KeyboardEvent) => e.code === "Space" || e.key === " "
  // Space is ALWAYS play/pause (capture phase, before focused buttons/rows see it); keyup is suppressed
  // too because that is what fires a focused button's click.
  function spaceCapture(e: KeyboardEvent) {
    if (isOverlay || !isSpace(e) || e.isComposing || e.ctrlKey || e.altKey || e.metaKey || textField(e.target)) return
    e.preventDefault(); e.stopPropagation()
    if (e.type === "keydown" && !e.repeat) void p.toggle()
  }
  onMount(() => {
    window.addEventListener("keydown", spaceCapture, true)
    window.addEventListener("keyup", spaceCapture, true)
    return () => { window.removeEventListener("keydown", spaceCapture, true); window.removeEventListener("keyup", spaceCapture, true) }
  })

  function keydown(e: KeyboardEvent) {
    if (isOverlay) return
    const ctrl = e.ctrlKey || e.metaKey
    if (ctrl && e.key.toLowerCase() === 'k') { e.preventDefault(); ui.palette = !ui.palette; return }
    if (ctrl && e.shiftKey && e.key.toLowerCase() === 'a' && isMain && !ui.fullscreen) { e.preventDefault(); ui.appearance = !ui.appearance; return }
    if (e.key === 'F11' && isMain) { e.preventDefault(); void toggleFullscreen(); return }
    const modal = ui.palette || ui.whatsNew || ui.updateModal || ui.changelog || ui.lyricsSearch || ui.shortcuts || ui.tagEditor || ui.matchTrack || ui.smartEditor || ui.reviewJobId || ui.confirmState || ui.promptState || ui.menu
    if (e.key === 'Escape' && ui.fullscreen && !modal) {
      e.preventDefault(); void setFullscreen(false); return
    }
    if (isMain && !modal && slots.handleKey(e, typing(e.target))) return
    if (typing(e.target)) return
    if (ui.fullscreen && !ctrl && !e.altKey && !e.shiftKey) {
      const lk = e.key.toLowerCase()
      if (lk === 'l') { e.preventDefault(); fsToggles.lyrics(); return }
      if (lk === 'v') { e.preventDefault(); fsToggles.viz(); return }
      if (lk === 't') { e.preventDefault(); fsToggles.style(); return }
    }
    if (isMini) return
    const k = e.key
    if (ctrl && k.toLowerCase() === 'f') { e.preventDefault(); nav.search(); ui.focusSearch++ }
    else if (ctrl && k.toLowerCase() === 'l') { e.preventDefault(); layout.openRight('lyrics') }
    else if (ctrl && k.toLowerCase() === 'q') { e.preventDefault(); layout.openRight('queue') }
    else if (ctrl && k === 'ArrowRight') { e.preventDefault(); void p.next() }
    else if (ctrl && k === 'ArrowLeft') { e.preventDefault(); void p.prev() }
    else if (ctrl && k === 'ArrowUp') { e.preventDefault(); void p.setVolume(p.s.volume + 0.05) }
    else if (ctrl && k === 'ArrowDown') { e.preventDefault(); void p.setVolume(p.s.volume - 0.05) }
    else if (e.shiftKey && k === 'ArrowRight') { e.preventDefault(); void p.seekBy(10000) }
    else if (e.shiftKey && k === 'ArrowLeft') { e.preventDefault(); void p.seekBy(-10000) }
    else if (!ctrl && !e.altKey && k.toLowerCase() === 'm') void p.toggleMute()
    else if (!ctrl && !e.altKey && k.toLowerCase() === 's') void p.toggleShuffle()
    else if (!ctrl && !e.altKey && k.toLowerCase() === 'r') void p.cycleRepeat()
    else if (k === '?') ui.shortcuts = true
    else if (!ctrl && !e.altKey && e.shiftKey && k.toLowerCase() === 'f' && p.current) void toggleFavorite(p.current)
    else if (!ctrl && !e.altKey && !e.shiftKey && k.toLowerCase() === 'f') { e.preventDefault(); void toggleFullscreen() }
  }

  const rn = $derived(router.name)
  const d = $derived(layout.d)
  const floating = $derived(d.playerBarVariant === 'floating')
  const pbTop = $derived(d.playerBarPos === 'top')
  const Bar = $derived(skinComponent('PlayerBar', PlayerBar))
  const Side = $derived(skinComponent('Sidebar', Sidebar))
</script>

<svelte:window onkeydown={keydown} oncontextmenu={(e) => { if (!typing(e.target)) e.preventDefault() }} />

{#if isOverlay}
  <PluginWindow {label} />
{:else if isMini}
  <Mini />
{:else}
  <div class="app" class:sb-right={d.sidebarSide === 'right'} class:floating class:pb-top={pbTop} data-nav={d.navStyle}>
    <Titlebar />
    {#if d.navStyle === 'tabs'}<TopNav />{/if}
    {#if pbTop && !floating}<Bar />{/if}
    <div class="mid">
      {#if d.sidebarVisible}<Side />{/if}
      <main class="view">
        {#key rn + router.route.params.join('/')}
          <div class="vp">
            {#if rn === 'home'}<Home />
            {:else if rn === 'library'}<Library tab={router.route.params[0] ?? 'tracks'} />
            {:else if rn === 'artist'}<ArtistView name={router.route.params[0] ?? ''} />
            {:else if rn === 'album'}<AlbumView artist={router.route.params[0] ?? ''} name={router.route.params[1] ?? ''} />
            {:else if rn === 'playlist'}<PlaylistView id={Number(router.route.params[0])} />
            {:else if rn === 'search'}<SearchView />
            {:else if rn === 'discover'}<Discover />
            {:else if rn === 'downloads'}{#await import('./lib/views/Downloads.svelte') then m}<m.default />{/await}
            {:else if rn === 'stats'}{#await import('./lib/views/Stats.svelte') then m}<m.default />{/await}
            {:else if rn === 'settings'}{#await import('./lib/views/SettingsView.svelte') then m}<m.default section={router.route.params[0] ?? 'library'} />{/await}
            {:else if rn === 'now'}{#await import('./lib/views/NowPlaying.svelte') then m}<m.default />{/await}
            {:else}<Home />{/if}
          </div>
        {/key}
        {#if floating}<Bar />{/if}
      </main>
      <RightPanel />
    </div>
    {#if !pbTop && !floating}<Bar />{/if}
  </div>

  <PluginOutlet entries={slots.overlays} />
  <ContextMenu />
  <Dialogs />
  {#if ui.tagEditor}{#await import('./lib/components/TagEditor.svelte') then m}<m.default track={ui.tagEditor} />{/await}{/if}
  {#if ui.matchTrack}{#await import('./lib/components/MatchModal.svelte') then m}<m.default track={ui.matchTrack!} />{/await}{/if}
  {#if ui.smartEditor}{#await import('./lib/components/SmartEditor.svelte') then m}<m.default id={ui.smartEditor!.id} />{/await}{/if}
  {#if ui.reviewJobId}{#await import('./lib/components/ReviewModal.svelte') then m}<m.default />{/await}{/if}
  {#if ui.fullscreen}<Fullscreen />{/if}
  {#if ui.lyricsSearch}{#await import('./lib/components/LyricsSearch.svelte') then m}<m.default />{/await}{/if}
  {#if ui.palette}<CommandPalette />{/if}
  {#if ui.shortcuts}{#await import('./lib/components/ShortcutsHelp.svelte') then m}<m.default />{/await}{/if}
  {#if ui.updateModal}{#await import('./lib/components/UpdateModal.svelte') then m}<m.default />{/await}{/if}
  {#if ui.changelog}{#await import('./lib/components/ChangelogModal.svelte') then m}<m.default since={ui.changelog!.since} title={ui.changelog!.title} current={changelogCurrent} />{/await}{/if}
  {#if ui.whatsNew}{#await import('./lib/components/WhatsNew.svelte') then m}<m.default />{/await}{/if}
{/if}
{#if !isOverlay}<Toasts />{/if}

<style>
  .app { height: 100vh; display: flex; flex-direction: column; background: var(--app-bg); transition: background 600ms; }
  .mid { flex: 1; display: flex; min-height: 0; }
  .view { flex: 1; min-width: 0; position: relative; overflow: hidden; }
  .vp { height: 100%; overflow-y: auto; container: vp / inline-size; animation: fadein 200ms var(--ease) both; }
  .floating .vp { padding-bottom: calc(var(--player-h) + 28px); }
  .floating.pb-top .vp { padding-bottom: 0; padding-top: calc(var(--player-h) + 28px); }
  .sb-right .mid > :global(.side) { order: 3; }
  .sb-right .mid > :global(.rp) { order: 2; }
</style>
