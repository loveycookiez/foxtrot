<script lang="ts">
  import { ui } from '../stores/ui.svelte'
  import { nav } from '../stores/router.svelte'
  import { discover } from '../stores/discover.svelte'
  import { lib } from '../stores/library.svelte'
  import { playlistsStore } from '../stores/playlists.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { layout } from '../stores/layout.svelte'
  import { settings } from '../stores/settings.svelte'
  import { windowApi } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { toggleFullscreen, fsStyles, fsToggles } from '../fullscreen'
  import { slots } from '../plugins/slots.svelte'
  import { layouts, applyLayout } from '../layouts/registry'
  import { appearances, applyAppearance } from '../appearances/registry'
  import { themeManager } from '../themes/manager.svelte'
  import { pickableVisualizers } from '../visualizers/registry'
  import { pluginHost } from '../plugins/host.svelte'
  import { searchSettings, jumpToSetting } from '../settingsIndex'
  import { pairingFor, applyPairing } from '../themes/pairings'
  import Cover from './Cover.svelte'
  import { Search, Play, ListMusic, User, Compass, Zap, Palette, AudioLines, LayoutTemplate, Puzzle, RefreshCw, BookOpen, Settings as SettingsIcon, Moon, Sun, MonitorSmartphone, PanelLeft, Mic2 } from '@lucide/svelte'
  import type { Component } from 'svelte'
  import type { Track } from '../api'

  interface Item { label: string; sub?: string; icon: Component<any>; run: () => void; track?: Track; group: string; keywords?: string }
  let q = $state('')
  let sel = $state(0)
  let input: HTMLInputElement | undefined = $state()
  $effect(() => { input?.focus() })

  const commands: Item[] = $derived([
    { label: 'Go to Home', icon: Compass, run: () => nav.home(), group: 'Navigate' },
    { label: 'Go to Library', icon: Compass, run: () => nav.library(), group: 'Navigate' },
    { label: 'Go to Albums', icon: Compass, run: () => nav.library('albums'), group: 'Navigate' },
    { label: 'Go to Artists', icon: Compass, run: () => nav.library('artists'), group: 'Navigate' },
    { label: 'Go to Search', icon: Compass, run: () => nav.search(), group: 'Navigate' },
    { label: 'Discover', sub: 'Made for you: recommendations', icon: Compass, run: () => nav.discover(), group: 'Navigate', keywords: 'go to recommendations made for you discover new music' },
    { label: 'Refresh recommendations', icon: RefreshCw, run: () => { nav.discover(); void discover.refresh() }, group: 'Action', keywords: 'discover made for you reload' },
    { label: 'Go to Downloads', icon: Compass, run: () => nav.downloads(), group: 'Navigate' },
    { label: 'Go to Stats', icon: Compass, run: () => nav.stats(), group: 'Navigate' },
    { label: 'Go to Settings', icon: Compass, run: () => nav.settings(), group: 'Navigate' },
    { label: 'Open Now Playing', icon: Compass, run: () => nav.now(), group: 'Navigate' },
    { label: p.playing ? 'Pause' : 'Play', icon: Zap, run: () => void p.toggle(), group: 'Action' },
    { label: 'Next track', icon: Zap, run: () => void p.next(), group: 'Action' },
    { label: 'Previous track', icon: Zap, run: () => void p.prev(), group: 'Action' },
    { label: 'Toggle shuffle', icon: Zap, run: () => void p.toggleShuffle(), group: 'Action' },
    { label: 'Toggle queue panel', icon: Zap, run: () => layout.openRight('queue'), group: 'Action' },
    { label: 'Toggle lyrics panel', icon: Zap, run: () => layout.openRight('lyrics'), group: 'Action' },
    { label: 'Enter fullscreen player', icon: Zap, run: () => void toggleFullscreen(), group: 'Action' },
    { label: 'Search lyrics for current track', icon: Zap, run: () => { if (p.current) ui.lyricsSearch = true }, group: 'Action' },
    { label: 'Switch to mini player', icon: Zap, run: () => void guard(windowApi.toggleMini()), group: 'Action' },
    { label: 'Toggle light / dark theme', icon: Zap, run: () => settings.update({ theme: settings.value.theme === 'light' ? 'dark' : 'light' }), group: 'Action' },
    { label: 'Toggle compact mode', icon: Zap, run: () => settings.update({ compactMode: !settings.value.compactMode }), group: 'Action' },
    { label: 'Reset layout', icon: Zap, run: () => layout.reset(), group: 'Action' },
    { label: 'Keyboard shortcuts', icon: Zap, run: () => (ui.shortcuts = true), group: 'Action' },
    { label: 'Manage plugins', icon: Puzzle, run: () => nav.settings('plugins'), group: 'Action' },
    { label: 'Open Appearance menu', icon: Palette, run: () => (ui.appearance = true), group: 'Action', keywords: 'theme layout quick switcher' },
    { label: "What's new / feature tour", icon: BookOpen, run: () => (ui.whatsNew = true), group: 'Action', keywords: 'onboarding welcome tour help' },
    { label: 'Theme mode: Dark', icon: Moon, run: () => settings.update({ theme: 'dark' }), group: 'Appearance' },
    { label: 'Theme mode: Light', icon: Sun, run: () => settings.update({ theme: 'light' }), group: 'Appearance' },
    { label: 'Theme mode: Follow system', icon: MonitorSmartphone, run: () => settings.update({ theme: 'system' }), group: 'Appearance' },
    { label: 'Accent: automatic from cover', icon: Palette, run: () => settings.update({ accentColor: 'auto' }), group: 'Appearance', keywords: 'color' },
    ...(pairingFor(themeManager.active.id) ? [{ label: 'Apply suggested visualizer + fullscreen style for this theme', icon: Palette, run: () => { applyPairing(themeManager.active.id) }, group: 'Appearance', keywords: 'pairing recommend' }] : []),
    { label: 'Toggle sidebar', icon: PanelLeft, run: () => (layout.d.sidebarVisible ? layout.set({ sidebarCollapsed: !layout.d.sidebarCollapsed }) : layout.set({ sidebarVisible: true, sidebarCollapsed: false })), group: 'Appearance' },
    { label: layout.d.vizEnabled ? 'Turn visualizer off' : 'Turn visualizer on', icon: AudioLines, run: () => layout.set({ vizEnabled: !layout.d.vizEnabled }), group: 'Appearance' },
    { label: layout.d.miniViz ? 'Hide player bar visualizer' : 'Show player bar visualizer', icon: AudioLines, run: () => layout.set({ miniViz: !layout.d.miniViz }), group: 'Appearance' },
    { label: layout.d.fsLyrics ? 'Fullscreen: hide lyrics' : 'Fullscreen: show lyrics', icon: Mic2, run: () => layout.set({ fsLyrics: !layout.d.fsLyrics }), group: 'Fullscreen' },
    ...pluginHost.defs.map((d) => {
      const on = pluginHost.isEnabled(d.id)
      return { label: (on ? 'Disable plugin: ' : 'Enable plugin: ') + d.name, sub: d.description, icon: d.icon as Component<any>, run: () => pluginHost.setEnabled(d.id, !on), group: 'Plugins', keywords: 'plugin extension ' + d.category }
    }),
    ...slots.commands.map((c) => ({ label: c.cmd.label, sub: c.pluginName, icon: c.cmd.icon ?? Puzzle, run: () => void c.cmd.run(), group: c.cmd.group ?? 'Plugins', keywords: c.cmd.keywords })),
    ...appearances.map((a) => ({ label: 'Appearance: ' + a.name, sub: a.description, icon: Palette, run: () => void applyAppearance(a.id), group: 'Appearance' })),
    ...layouts.map((l) => ({ label: 'Layout: ' + l.name, sub: l.description, icon: l.icon, run: () => void applyLayout(l.id), group: 'Layouts' })),
    ...themeManager.all.map((t) => ({ label: 'Theme: ' + t.name, sub: t.mode === 'dark' ? 'Dark' : 'Light', icon: Palette, run: () => void themeManager.apply(t.id), group: 'Themes' })),
    ...pickableVisualizers.map((v) => ({ label: 'Visualizer: ' + v.name, sub: v.description, icon: AudioLines, run: () => layout.set({ vizStyle: v.id, vizEnabled: true }), group: 'Visualizers' })),
    ...fsStyles.map((s) => ({ label: 'Fullscreen style: ' + s.name, sub: s.description, icon: LayoutTemplate, run: () => fsToggles.setStyle(s.id), group: 'Fullscreen' })),
  ])

  const items = $derived.by<Item[]>(() => {
    const s = q.trim().toLowerCase()
    const words = s.split(/\s+/).filter(Boolean)
    const match = (str: string) => words.every((w) => str.toLowerCase().includes(w))
    const out: Item[] = commands.filter((c) => !s || match(c.label + ' ' + (c.keywords ?? '') + ' ' + c.group)).slice(0, s ? 16 : 8)
    if (s) {
      for (const e of searchSettings(s, 4)) out.push({ label: e.label, sub: 'Settings · ' + e.sectionLabel, icon: SettingsIcon, run: () => void jumpToSetting(e), group: 'Settings' })
      for (const pl of playlistsStore.list) if (match(pl.name)) out.push({ label: pl.name, sub: 'Playlist', icon: ListMusic, run: () => nav.playlist(pl.id), group: 'Playlists' })
      let n = 0
      for (const a of lib.artists) { if (n >= 4) break; if (match(a.name)) { n++; out.push({ label: a.name, sub: 'Artist', icon: User, run: () => nav.artist(a.name), group: 'Artists' }) } }
      n = 0
      for (const t of lib.tracks) {
        if (n >= 8) break
        if (match(`${t.title} ${t.artist} ${t.album ?? ''}`)) { n++; out.push({ label: t.title, sub: t.artist, icon: Play, track: t, run: () => void p.playTracks([t], 0, 'library'), group: 'Tracks' }) }
      }
    }
    return out
  })
  $effect(() => { items; sel = 0 })
  $effect(() => { document.getElementById(`pal-${sel}`)?.scrollIntoView({ block: 'nearest' }) })

  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') { sel = (sel + 1) % Math.max(1, items.length); e.preventDefault() }
    else if (e.key === 'ArrowUp') { sel = (sel - 1 + items.length) % Math.max(1, items.length); e.preventDefault() }
    else if (e.key === 'Enter') { run(items[sel]) }
    else if (e.key === 'Escape') ui.palette = false
  }
  function run(it?: Item) { if (!it) return; ui.palette = false; it.run() }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="bd" onmousedown={(e) => e.target === e.currentTarget && (ui.palette = false)}>
  <div class="pal" role="dialog" aria-label="Command palette">
    <div class="inp"><Search size={17} /><input bind:this={input} bind:value={q} onkeydown={key} placeholder="Type a command, song, artist, playlist or setting…" role="combobox" aria-expanded="true" aria-controls="pal-list" aria-autocomplete="list" aria-activedescendant={items.length ? `pal-${sel}` : undefined} aria-label="Command palette" /></div>
    <div class="list" id="pal-list" role="listbox" aria-label="Results" tabindex="-1">
      {#each items as it, i}
        {#if i === 0 || items[i - 1].group !== it.group}<div class="grp" role="presentation">{it.group}</div>{/if}
        <button class="row" id="pal-{i}" role="option" aria-selected={i === sel} tabindex="-1" class:sel={i === sel} onmouseenter={() => (sel = i)} onclick={() => run(it)}>
          {#if it.track}<Cover path={it.track.coverPath} title={it.track.title} size={28} radius={6} />{:else}<span class="ic"><it.icon size={15} /></span>{/if}
          <span class="ellip lb">{it.label}</span>
          {#if it.sub}<span class="dim ellip sb">{it.sub}</span>{/if}
        </button>
      {:else}
        <div class="dim none">No results</div>
      {/each}
    </div>
  </div>
</div>

<style>
  .bd { position: fixed; inset: 0; z-index: 950; background: var(--scrim); backdrop-filter: blur(4px); display: flex; justify-content: center; padding-top: 14vh; animation: fadein 120ms both; }
  .pal { width: 600px; max-width: calc(100vw - 40px); max-height: 60vh; display: flex; flex-direction: column; background: var(--menu-bg); backdrop-filter: blur(var(--blur-strong)); border: var(--border-w) solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg); align-self: flex-start; overflow: hidden; }
  .inp { display: flex; gap: 12px; align-items: center; padding: 14px 18px; border-bottom: var(--border-w) solid var(--border); color: var(--text-2); }
  .inp input { flex: 1; background: none; border: 0; outline: none; font-size: 16px; color: var(--text); }
  .list { overflow-y: auto; padding: 6px; }
  .grp { font-size: 11px; text-transform: var(--label-transform); letter-spacing: var(--label-tracking); color: var(--text-3); padding: 10px 10px 4px; font-weight: 700; }
  .row { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 10px; border-radius: var(--radius); text-align: left; }
  .row.sel { background: var(--accent-soft); }
  .ic { width: 28px; height: 28px; border-radius: var(--radius-sm); display: grid; place-items: center; background: var(--surface-2); color: var(--text-2); }
  .lb { font-weight: 550; }
  .sb { margin-left: auto; font-size: 12px; }
  .none { padding: 24px; text-align: center; }
</style>
