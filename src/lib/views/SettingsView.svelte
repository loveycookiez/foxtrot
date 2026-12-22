<script lang="ts">
  import SettingRow from '../components/SettingRow.svelte'
  import ThemeGallery from '../components/settings/ThemeGallery.svelte'
  import AppearanceGallery from '../components/settings/AppearanceGallery.svelte'
  import LayoutSettings from '../components/settings/LayoutSettings.svelte'
  import VisualizerPicker from '../components/settings/VisualizerPicker.svelte'
  import LibraryFolders from '../components/settings/LibraryFolders.svelte'
  import YtSettings from '../components/youtube/YtSettings.svelte'
  import PluginsSettings from '../components/plugins/PluginsSettings.svelte'
  import { themeManager } from '../themes/manager.svelte'
  import { fsStyles } from '../fullscreen'
  import Slider from '../components/Slider.svelte'
  import { settings } from '../stores/settings.svelte'
  import { layout } from '../stores/layout.svelte'
  import { nav } from '../stores/router.svelte'
  import { player, library, settingsApi, bridgeApi, isTauri, type Settings, type BridgeStatus } from '../api'
  import { guard, toasts } from '../stores/toasts.svelte'
  import { parseFilename } from '../util/format'
  import { openExternal, openPath } from '../util/win'
  import { ui } from '../stores/ui.svelte'
  import { updates } from '../stores/updates.svelte'
  import { fmtAgo } from '../util/format'
  import { searchSettings, jumpToSetting, type SettingEntry } from '../settingsIndex'
  import { Search, FolderOpen, Library, Headphones, SlidersVertical, Mic2, Plug, Palette, LayoutGrid, Puzzle, Info, ExternalLink, RotateCcw, Check, GripVertical, ChevronUp, ChevronDown } from '@lucide/svelte'
  import type { Component } from 'svelte'

  let { section = 'library' }: { section?: string } = $props()
  const s = $derived(settings.value)
  const set = (p: Partial<Settings>) => settings.update(p)

  const SECTIONS: [string, string, Component<any>][] = [
    ['library', 'Library & Downloads', Library], ['playback', 'Playback', Headphones], ['equalizer', 'Equalizer', SlidersVertical],
    ['lyrics', 'Lyrics', Mic2], ['integrations', 'Integrations', Plug], ['appearance', 'Appearance', Palette],
    ['layout', 'Layout', LayoutGrid], ['plugins', 'Plugins', Puzzle], ['about', 'About', Info],
  ]

  // ---- settings search: jumps to the section and flashes the matching row
  let sq = $state('')
  let sIdx = $state(0)
  const hits = $derived(searchSettings(sq))
  $effect(() => { hits; sIdx = 0 })
  const jump = (e: SettingEntry) => { sq = ''; return jumpToSetting(e) }
  function skey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') { e.preventDefault(); sIdx = (sIdx + 1) % Math.max(1, hits.length) }
    else if (e.key === 'ArrowUp') { e.preventDefault(); sIdx = (sIdx - 1 + hits.length) % Math.max(1, hits.length) }
    else if (e.key === 'Enter' && hits[sIdx]) { e.preventDefault(); void jump(hits[sIdx]) }
    else if (e.key === 'Escape' && sq) { e.stopPropagation(); sq = '' }
  }

  const updStatus = $derived.by(() => {
    const u = updates.status
    if (u.phase === 'checking') return 'Checking…'
    if (u.phase === 'downloading' || u.phase === 'installing') return 'Updating…'
    if (u.available) return `Version ${u.available.version} is available`
    if (u.lastError) return `Couldn't check: ${u.lastError}`
    return u.lastCheckAt ? `Up to date · checked ${fmtAgo(u.lastCheckAt)}` : 'Not checked yet'
  })
  let devices = $state<string[]>([])
  let paths = $state<Record<string, string>>({})
  $effect(() => {
    if (section === 'playback') void player.listDevices().then((d) => (devices = d)).catch(() => (devices = []))
    if (section === 'about') void settingsApi.paths().then((p) => (paths = p)).catch(() => (paths = {}))
  })

  let bridge = $state<BridgeStatus | null>(null)
  async function loadBridge() { bridge = await bridgeApi.status().catch(() => null) }
  $effect(() => {
    if (section !== 'integrations') return
    void loadBridge()
    // The server restarts asynchronously after a settings change; re-read shortly after.
    const t = setInterval(() => void loadBridge(), 2000)
    return () => clearInterval(t)
  })
  async function copyToken() {
    try { await navigator.clipboard.writeText(s.bridgeToken); toasts.success('Token copied') } catch { toasts.error('Could not copy the token') }
  }
  async function regenToken() {
    const r = await ui.confirm({ title: 'Regenerate token?', message: 'The browser extension will need the new token before it can add songs again.', confirmLabel: 'Regenerate' })
    if (r.ok) { await guard(bridgeApi.regenerateToken(), 'Token'); toasts.success('New token generated') }
  }
  async function cleanMissing() {
    const ids = await guard(library.findMissing(), 'Library')
    if (!ids) return
    if (!ids.length) { toasts.info('No missing songs'); return }
    const r = await ui.confirm({ title: 'Clean up missing songs?', message: `${ids.length} song${ids.length === 1 ? '' : 's'} no longer exist${ids.length === 1 ? 's' : ''} on disk. Remove ${ids.length === 1 ? 'it' : 'them'} from the library?`, confirmLabel: 'Remove', danger: true })
    if (!r.ok) return
    await guard(library.deleteTracks(ids, false), 'Library')
    toasts.success(`Removed ${ids.length} missing song${ids.length === 1 ? '' : 's'}`)
  }
  function setPort(v: string) {
    const n = Math.round(Number(v))
    if (!Number.isFinite(n) || n < 1024 || n > 65535) { toasts.error('Port must be between 1024 and 65535'); return }
    set({ bridgePort: n })
  }

  async function pickDir() {
    if (!isTauri) { toasts.info('Folder picker is available in the desktop app'); return }
    const { open } = await import('@tauri-apps/plugin-dialog')
    const d = await open({ directory: true, multiple: false, defaultPath: s.musicDir || undefined })
    if (typeof d === 'string') set({ musicDir: d })
  }

  const sampleName = $derived(parseFilename(s.filenameTemplate || '{artist} - {title}', { artist: 'Daft Punk', title: 'One More Time', album: 'Discovery', year: '2001', track: '01' }) + '.' + (s.downloadFormat === 'm4a' ? 'm4a' : s.downloadFormat))

  // ---- EQ
  const BANDS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k']
  const PRESETS: Record<string, number[]> = {
    Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    'Bass Boost': [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
    Treble: [0, 0, 0, 0, 0, 1, 3, 5, 6, 6],
    Vocal: [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1],
    Rock: [5, 4, 2, -1, -2, 0, 2, 4, 5, 5],
    Pop: [-1, 2, 4, 4, 2, 0, -1, -1, 1, 2],
    Electronic: [5, 4, 1, 0, -2, 2, 1, 1, 4, 5],
    Acoustic: [4, 3, 2, 1, 2, 2, 3, 3, 3, 2],
    Loudness: [6, 4, 0, 0, -1, 0, -1, 0, 4, 2],
  }
  function setBand(i: number, v: number) {
    const b = [...s.eqBands]; b[i] = v
    set({ eqBands: b, eqPreset: 'Custom' })
  }
  const curve = $derived.by(() => {
    const pts = s.eqBands.map((g, i) => [(i / 9) * 280, 40 - (g / 12) * 36] as const)
    return pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x},${y}`).join(' ')
  })

  // ---- lyrics providers (order = priority, absent = disabled)
  const PROVIDERS: Record<string, { label: string; desc: string }> = {
    lrclib: { label: 'LRCLIB', desc: 'Open community database of synced lyrics. Best for Western music.' },
    netease: { label: 'NetEase Cloud Music', desc: 'Best for Asian music (Chinese, Japanese, Korean). Synced lyrics.' },
    kugou: { label: 'Kugou', desc: 'Best for Asian music, large catalogue with synced lyrics.' },
    youtube: { label: 'YouTube', desc: "Captions from the song's video. Last resort, often unsynced or auto-generated." },
  }
  let provLocal = $state<string[] | null>(null)
  let provDrag = $state('')
  let provOver = $state('')
  const provOrder = $derived(provLocal ?? [...s.lyricsProviders, ...Object.keys(PROVIDERS).filter((k) => !s.lyricsProviders.includes(k))])
  function commitProviders(order: string[], enabled: Set<string>) {
    provLocal = order
    set({ lyricsProviders: order.filter((id) => enabled.has(id)) })
  }
  function moveProvider(from: string, to: string) {
    const o = [...provOrder]
    const a = o.indexOf(from), b = o.indexOf(to)
    if (a < 0 || b < 0 || a === b) return
    const [x] = o.splice(a, 1)
    o.splice(b, 0, x)
    commitProviders(o, new Set(s.lyricsProviders))
  }
  function nudgeProvider(id: string, d: number) {
    const o = [...provOrder]
    const a = o.indexOf(id), b = a + d
    if (b < 0 || b >= o.length) return
    const t = o[a]; o[a] = o[b]; o[b] = t
    commitProviders(o, new Set(s.lyricsProviders))
  }
  function toggleProvider(id: string, on: boolean) {
    const en = new Set(s.lyricsProviders)
    if (on) en.add(id); else en.delete(id)
    commitProviders(provOrder, en)
  }

  const SWATCHES = ['#7c5cff', '#ff5c8a', '#ff8a3d', '#f5c542', '#34d399', '#22b8f0', '#3b82f6', '#e879f9']
  const HELP_MATCH = 'Each candidate gets a confidence score from title, artist, duration and channel signals. At or above the auto-accept threshold, it downloads straight away. Between the minimum and auto-accept, you are asked to review. Below the minimum, the job fails and shows candidates.'
</script>

<div class="set">
  <nav class="sn">
    <h1 class="page-title" style="margin-bottom:12px">Settings</h1>
    <div class="ssearch" role="search">
      <Search size={14} />
      <input placeholder="Search settings" aria-label="Search settings" bind:value={sq} onkeydown={skey} role="combobox" aria-expanded={hits.length > 0} aria-controls="set-hits" aria-autocomplete="list" />
    </div>
    {#if sq.trim()}
      <div class="shits" id="set-hits" role="listbox" aria-label="Settings results">
        {#each hits as h, i}
          <button role="option" aria-selected={i === sIdx} class:sel={i === sIdx} onmouseenter={() => (sIdx = i)} onclick={() => void jump(h)}><b>{h.label}</b><span class="dim">{h.sectionLabel}</span></button>
        {:else}
          <div class="dim none">No matching settings</div>
        {/each}
      </div>
    {/if}
    {#each SECTIONS as [id, label, I]}
      <button class:on={section === id} onclick={() => nav.settings(id)}><I size={16} /> {label}</button>
    {/each}
  </nav>

  <div class="body fade-in">
    {#if section === 'library'}
      <h2>Library & Downloads</h2>
      <h3 class="first">Your music</h3>
      <LibraryFolders />

      <h3>Downloads</h3>
      <div class="card sec">
        <SettingRow label="Download folder" desc="Downloaded songs are saved here. It is always part of your library.">
          <input class="input" value={s.musicDir} onchange={(e) => set({ musicDir: e.currentTarget.value })} />
          <button class="btn" onclick={pickDir}><FolderOpen size={15} /> Browse</button>
        </SettingRow>
        <SettingRow label="Remove deleted songs" desc="Remove songs from the library when their files are deleted.">
          <label class="switch"><input type="checkbox" checked={s.removeMissingTracks} onchange={(e) => set({ removeMissingTracks: e.currentTarget.checked })} /><span></span></label>
        </SettingRow>
        <SettingRow label="Clean up missing songs" desc="Find songs whose files no longer exist and remove them from the library.">
          <button class="btn" onclick={cleanMissing}>Clean up</button>
        </SettingRow>
        <SettingRow label="Format" desc="Opus and M4A are saved without re-encoding when possible.">
          <select class="input" value={s.downloadFormat} onchange={(e) => set({ downloadFormat: e.currentTarget.value as Settings['downloadFormat'] })}>
            <option value="opus">Opus (best quality per size)</option><option value="m4a">M4A (AAC)</option><option value="mp3">MP3</option><option value="flac">FLAC (lossless container)</option>
          </select>
        </SettingRow>
        {#if s.downloadFormat === 'mp3'}
          <SettingRow label="MP3 bitrate">
            <select class="input" value={s.mp3Bitrate} onchange={(e) => set({ mp3Bitrate: Number(e.currentTarget.value) })}>{#each [128, 192, 256, 320] as b}<option value={b}>{b} kbps</option>{/each}</select>
          </SettingRow>
        {/if}
        <SettingRow label="Filename template" desc="Placeholders: {'{artist} {title} {album} {year} {track}'}">
          <div class="col"><input class="input" value={s.filenameTemplate} onchange={(e) => set({ filenameTemplate: e.currentTarget.value })} /><span class="dim small">Preview: {sampleName}</span></div>
        </SettingRow>
        <SettingRow label="Concurrent downloads" desc="How many songs download at the same time.">
          <Slider value={s.concurrentDownloads} min={1} max={8} step={1} always oninput={(v) => set({ concurrentDownloads: v })} /><span class="val">{s.concurrentDownloads}</span>
        </SettingRow>
      </div>

      <h3>Matching accuracy</h3>
      <div class="card sec">
        <p class="dim help">{HELP_MATCH}</p>
        <SettingRow label="Auto-accept threshold" desc="Higher is safer but sends more songs to review.">
          <div class="sl"><Slider value={s.matchAutoAccept} min={0.5} max={1} step={0.01} always oninput={(v) => set({ matchAutoAccept: v, matchMinScore: Math.min(s.matchMinScore, v) })} /></div><span class="val">{Math.round(s.matchAutoAccept * 100)}%</span>
        </SettingRow>
        <SettingRow label="Minimum score" desc="Below this a match is rejected outright.">
          <div class="sl"><Slider value={s.matchMinScore} min={0.1} max={0.9} step={0.01} always oninput={(v) => set({ matchMinScore: Math.min(v, s.matchAutoAccept) })} /></div><span class="val">{Math.round(s.matchMinScore * 100)}%</span>
        </SettingRow>
        <SettingRow label="Prefer YouTube Music" desc="Search official song uploads first; they usually match studio versions."><label class="switch"><input type="checkbox" checked={s.preferYoutubeMusic} onchange={(e) => set({ preferYoutubeMusic: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Skip duplicates" desc="Do not download songs that already exist in your library."><label class="switch"><input type="checkbox" checked={s.skipDuplicates} onchange={(e) => set({ skipDuplicates: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Embed cover art"><label class="switch"><input type="checkbox" checked={s.embedCover} onchange={(e) => set({ embedCover: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Embed lyrics"><label class="switch"><input type="checkbox" checked={s.embedLyrics} onchange={(e) => set({ embedLyrics: e.currentTarget.checked })} /><span></span></label></SettingRow>
      </div>

      <h3>Spotify</h3>
      <div class="card sec">
        <p class="dim help">Optional. Adding your own API credentials makes Spotify playlists and albums more reliable. Create an app in the <button class="link" onclick={() => openExternal('https://developer.spotify.com/dashboard')}>Spotify developer dashboard <ExternalLink size={11} /></button> and paste the client ID and secret here.</p>
        <SettingRow label="Client ID"><input class="input" value={s.spotifyClientId} onchange={(e) => set({ spotifyClientId: e.currentTarget.value.trim() })} autocomplete="off" /></SettingRow>
        <SettingRow label="Client secret"><input class="input" type="password" value={s.spotifyClientSecret} onchange={(e) => set({ spotifyClientSecret: e.currentTarget.value.trim() })} autocomplete="off" /></SettingRow>
      </div>

    {:else if section === 'playback'}
      <h2>Playback</h2>
      <div class="card sec">
        <SettingRow label="Output device" desc="Takes effect immediately.">
          <select class="input" value={s.outputDevice ?? ''} onchange={(e) => set({ outputDevice: e.currentTarget.value || null })}>
            <option value="">System default</option>{#each devices as d}<option value={d}>{d}</option>{/each}
          </select>
        </SettingRow>
        <SettingRow label="Crossfade" desc="Blend the end of one song into the next.">
          <div class="sl"><Slider value={s.crossfadeMs} min={0} max={12000} step={500} always oninput={(v) => set({ crossfadeMs: v })} /></div><span class="val">{s.crossfadeMs ? (s.crossfadeMs / 1000).toFixed(1) + ' s' : 'Off'}</span>
        </SettingRow>
        <SettingRow label="Gapless playback" desc="Pre-load the next track so albums play without silence."><label class="switch"><input type="checkbox" checked={s.gapless} onchange={(e) => set({ gapless: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Normalize loudness" desc="Keeps songs at a similar volume using EBU R128 measurements."><label class="switch"><input type="checkbox" checked={s.normalize} onchange={(e) => set({ normalize: e.currentTarget.checked })} /><span></span></label></SettingRow>
        {#if s.normalize}
          <SettingRow label="Target loudness" desc="−14 LUFS matches most streaming services.">
            <div class="sl"><Slider value={s.normalizeTargetLufs} min={-23} max={-8} step={1} always oninput={(v) => set({ normalizeTargetLufs: v })} /></div><span class="val">{s.normalizeTargetLufs} LUFS</span>
          </SettingRow>
        {/if}
        <SettingRow label="Fade on pause / play" desc="Avoids clicks when pausing.">
          <div class="sl"><Slider value={s.fadeOnPauseMs} min={0} max={1000} step={50} always oninput={(v) => set({ fadeOnPauseMs: v })} /></div><span class="val">{s.fadeOnPauseMs} ms</span>
        </SettingRow>
        <SettingRow label="Resume on start" desc="Restore your queue and position when the app opens."><label class="switch"><input type="checkbox" checked={s.resumeOnStart} onchange={(e) => set({ resumeOnStart: e.currentTarget.checked })} /><span></span></label></SettingRow>
      </div>

    {:else if section === 'equalizer'}
      <h2>Equalizer</h2>
      <div class="card sec">
        <SettingRow label="Enable equalizer" desc="Changes apply live while music is playing."><label class="switch"><input type="checkbox" checked={s.eqEnabled} onchange={(e) => set({ eqEnabled: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Preset">
          <select class="input" value={s.eqPreset} onchange={(e) => { const n = e.currentTarget.value; if (PRESETS[n]) set({ eqBands: [...PRESETS[n]], eqPreset: n, eqEnabled: true }) }}>
            {#if !PRESETS[s.eqPreset]}<option value={s.eqPreset}>{s.eqPreset}</option>{/if}
            {#each Object.keys(PRESETS) as n}<option value={n}>{n}</option>{/each}
          </select>
          <button class="btn sm ghost" onclick={() => set({ eqBands: Array(10).fill(0), eqPreampDb: 0, eqPreset: 'Flat' })}><RotateCcw size={13} /> Reset</button>
        </SettingRow>
        <div class="eq" class:off={!s.eqEnabled}>
          <svg class="curve" viewBox="0 0 280 80" preserveAspectRatio="none"><line x1="0" x2="280" y1="40" y2="40" stroke="var(--border)" /><path d={curve} fill="none" stroke="var(--accent)" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" /></svg>
          <div class="bands">
            <div class="band pre">
              <span class="db">{s.eqPreampDb > 0 ? '+' : ''}{s.eqPreampDb.toFixed(1)}</span>
              <input type="range" class="vs" min="-12" max="12" step="0.5" value={s.eqPreampDb} oninput={(e) => set({ eqPreampDb: Number(e.currentTarget.value) })} aria-label="Preamp" />
              <span class="hz">Preamp</span>
            </div>
            {#each BANDS as hz, i}
              <div class="band">
                <span class="db">{s.eqBands[i] > 0 ? '+' : ''}{(s.eqBands[i] ?? 0).toFixed(1)}</span>
                <input type="range" class="vs" min="-12" max="12" step="0.5" value={s.eqBands[i] ?? 0} oninput={(e) => setBand(i, Number(e.currentTarget.value))} ondblclick={() => setBand(i, 0)} aria-label="{hz} Hz" />
                <span class="hz">{hz}</span>
              </div>
            {/each}
          </div>
        </div>
      </div>

    {:else if section === 'lyrics'}
      <h2>Lyrics</h2>
      <div class="card sec">
        <SettingRow label="Fetch lyrics automatically" desc="Looks up synced lyrics from your enabled sources when a song plays. You can still search, edit or re-fetch from the lyrics panel."><label class="switch"><input type="checkbox" checked={s.lyricsAutoFetch} onchange={(e) => set({ lyricsAutoFetch: e.currentTarget.checked })} /><span></span></label></SettingRow>
      </div>
      <h3>Sources</h3>
      <p class="help dim">Sources are tried from top to bottom. Drag to reorder, or untick a source to skip it.</p>
      <ul class="card provs">
        {#each provOrder as id, i (id)}
          {@const on = s.lyricsProviders.includes(id)}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <li
            class="prov" class:off={!on} class:over={provOver === id && provDrag !== id}
            draggable="true"
            ondragstart={(e) => { provDrag = id; e.dataTransfer!.setData('text/plain', id); e.dataTransfer!.effectAllowed = 'move' }}
            ondragover={(e) => { if (provDrag) { e.preventDefault(); provOver = id } }}
            ondrop={() => { if (provDrag) moveProvider(provDrag, id); provDrag = provOver = '' }}
            ondragend={() => (provDrag = provOver = '')}
          >
            <GripVertical size={16} class="dim grip" />
            <span class="rank dim">{i + 1}</span>
            <div class="pm"><div class="pl">{PROVIDERS[id]?.label ?? id}</div><div class="pd dim">{PROVIDERS[id]?.desc ?? ''}</div></div>
            <button class="icon-btn sm" onclick={() => nudgeProvider(id, -1)} disabled={i === 0} aria-label="Move {PROVIDERS[id]?.label ?? id} up"><ChevronUp size={15} /></button>
            <button class="icon-btn sm" onclick={() => nudgeProvider(id, 1)} disabled={i === provOrder.length - 1} aria-label="Move {PROVIDERS[id]?.label ?? id} down"><ChevronDown size={15} /></button>
            <label class="switch"><input type="checkbox" checked={on} onchange={(e) => toggleProvider(id, e.currentTarget.checked)} aria-label="Enable {PROVIDERS[id]?.label ?? id}" /><span></span></label>
          </li>
        {/each}
      </ul>

    {:else if section === 'integrations'}
      <h2>Integrations</h2>
      <div class="card sec">
        <SettingRow label="Media controls" desc="Show Foxtrot in the Windows media flyout and respond to hardware media keys."><label class="switch"><input type="checkbox" checked={s.mediaControls} onchange={(e) => set({ mediaControls: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Notify on track change"><label class="switch"><input type="checkbox" checked={s.notifyOnTrackChange} onchange={(e) => set({ notifyOnTrackChange: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Close to tray" desc="Keep playing in the background when the window is closed."><label class="switch"><input type="checkbox" checked={s.closeToTray} onchange={(e) => set({ closeToTray: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Discord rich presence" desc="Show what you are listening to on your Discord profile."><label class="switch"><input type="checkbox" checked={s.discordPresence} onchange={(e) => set({ discordPresence: e.currentTarget.checked })} /><span></span></label></SettingRow>
        {#if s.discordPresence}
          <SettingRow label="Discord application ID" desc="Create an application in the Discord developer portal and copy its Application ID.">
            <input class="input" value={s.discordClientId} onchange={(e) => set({ discordClientId: e.currentTarget.value.trim() })} />
            <button class="btn sm" onclick={() => openExternal('https://discord.com/developers/applications')}><ExternalLink size={13} /> Portal</button>
          </SettingRow>
        {/if}
      </div>
      <YtSettings />
      <h3>Browser extension</h3>
      <div class="card sec">
        <SettingRow label="Enable browser bridge" desc="Lets the Foxtrot Firefox add-on add songs to your library. Listens on 127.0.0.1 only.">
          <label class="switch"><input type="checkbox" checked={s.bridgeEnabled} onchange={(e) => set({ bridgeEnabled: e.currentTarget.checked })} /><span></span></label>
        </SettingRow>
        <SettingRow label="Port">
          <input class="input" type="number" min="1024" max="65535" style="min-width: 0; width: 100px" value={s.bridgePort} onchange={(e) => setPort(e.currentTarget.value)} />
          {#if !isTauri}<span class="chip">Desktop app only</span>
          {:else if !s.bridgeEnabled}<span class="chip">Disabled</span>
          {:else if bridge?.running}<span class="chip ok">Running on 127.0.0.1:{bridge.port}</span>
          {:else if bridge?.error}<span class="chip" title={bridge.error}>Error: {bridge.error}</span>
          {:else}<span class="chip">Starting...</span>{/if}
        </SettingRow>
        <SettingRow label="Pairing token" desc="Paste this token into the Foxtrot Firefox add-on to pair it." stack>
          <input class="input tok" readonly value={s.bridgeToken} onfocus={(e) => e.currentTarget.select()} />
          <button class="btn sm" onclick={copyToken}>Copy</button>
          <button class="btn sm" onclick={regenToken}>Regenerate</button>
        </SettingRow>
      </div>

    {:else if section === 'appearance'}
      <h2>Appearance</h2>
      <h3 class="first">Appearance</h3>
      <div class="card sec"><AppearanceGallery /></div>
      <h3>Theme</h3>
      <div class="card sec"><ThemeGallery /></div>
      <h3>Accent</h3>
      <div class="card sec">
        <SettingRow label="Accent color" desc={themeManager.active.accent === 'fixed' ? `${themeManager.active.name} uses its own fixed accent.` : 'Auto picks a vibrant color from the current album cover.'}>
          <div class="sw" class:off={themeManager.active.accent === 'fixed'}>
            <button class="auto" class:on={s.accentColor === 'auto'} onclick={() => set({ accentColor: 'auto' })} title="Auto (from cover)">Auto</button>
            {#each SWATCHES as c}
              <button class="dot" class:on={s.accentColor.toLowerCase() === c} style:background={c} onclick={() => set({ accentColor: c })} aria-label="Accent {c}">{#if s.accentColor.toLowerCase() === c}<Check size={13} color="#fff" />{/if}</button>
            {/each}
            <input type="color" value={s.accentColor.startsWith('#') ? s.accentColor : '#7c5cff'} oninput={(e) => set({ accentColor: e.currentTarget.value })} aria-label="Custom accent" />
          </div>
        </SettingRow>
        <SettingRow label="Compact mode" desc="Denser lists and a slimmer player bar (unless the layout sets its own density)."><label class="switch"><input type="checkbox" checked={s.compactMode} onchange={(e) => { set({ compactMode: e.currentTarget.checked }); if (layout.d.density !== 'auto') layout.set({ density: 'auto' }) }} /><span></span></label></SettingRow>
      </div>
      <h3>Visualizer</h3>
      <div class="card sec">
        <SettingRow label="Audio visualizer" desc="Live spectrum in Now Playing and the fullscreen player. Analysis only runs while a visualizer is on screen. In fullscreen, V cycles through the styles."><label class="switch"><input type="checkbox" checked={layout.d.vizEnabled} onchange={(e) => layout.set({ vizEnabled: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <VisualizerPicker />
        <SettingRow label="Mini visualizer in the player bar" desc="Tiny animated bars next to the track title."><label class="switch"><input type="checkbox" checked={layout.d.miniViz} onchange={(e) => layout.set({ miniViz: e.currentTarget.checked })} /><span></span></label></SettingRow>
      </div>
      <h3>Fullscreen player</h3>
      <div class="card sec">
        <p class="dim help">Press F for fullscreen, then T to cycle styles, L for lyrics and V for visualizers.</p>
        <div class="fsg">
          {#each fsStyles as st (st.id)}
            <button class="fsc" class:on={layout.d.fsStyle === st.id} onclick={() => layout.set({ fsStyle: st.id })} aria-pressed={layout.d.fsStyle === st.id}>
              <span class="fn">{st.name}{#if layout.d.fsStyle === st.id}<Check size={13} />{/if}</span>
              <span class="dim fd">{st.description}</span>
            </button>
          {/each}
        </div>
      </div>

    {:else if section === 'layout'}
      <LayoutSettings />

    {:else if section === 'plugins'}
      <PluginsSettings />

    {:else if section === 'about'}
      <h2>About</h2>
      <div class="card sec">
        <SettingRow label="Foxtrot" desc="A local-first music player and downloader."><span class="chip accent">v{paths.version ?? '…'}</span></SettingRow>
        {#each [['appData', 'App data'], ['covers', 'Covers'], ['tools', 'Tools'], ['musicDir', 'Music folder']] as [k, l]}
          {#if paths[k]}
            <SettingRow label={l} desc={paths[k]}><button class="btn sm" onclick={() => openPath(paths[k])}><FolderOpen size={13} /> Open</button></SettingRow>
          {/if}
        {/each}
        <SettingRow label="Keyboard shortcuts"><button class="btn sm" onclick={() => (ui.shortcuts = true)}>View shortcuts</button></SettingRow>
      </div>

      <h3>Updates</h3>
      <div class="card sec">
        <SettingRow label="Check for updates automatically" desc="At startup and every 12 hours. Foxtrot only lets you know; it never installs anything by itself."><label class="switch"><input type="checkbox" checked={s.checkUpdates} onchange={(e) => set({ checkUpdates: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Version {paths.version ?? '…'}" desc={updStatus}>
          {#if updates.available}<button class="btn sm" onclick={() => (ui.updateModal = true)}>View</button>{/if}
          <button class="btn sm" onclick={() => updates.check()} disabled={updates.status.phase === 'checking' || updates.busy}>Check now</button>
        </SettingRow>
        {#if updates.status.skippedVersion}
          <SettingRow label="You skipped version {updates.status.skippedVersion}"><button class="btn sm" onclick={() => updates.skip(null)}>Undo</button></SettingRow>
        {/if}
        <SettingRow label="Show what's new after updating" desc="Shows the changelog once, the first time Foxtrot opens after an update."><label class="switch"><input type="checkbox" checked={s.showChangelog} onchange={(e) => set({ showChangelog: e.currentTarget.checked })} /><span></span></label></SettingRow>
        <SettingRow label="Changelog"><button class="btn sm" onclick={() => (ui.changelog = { since: null, title: 'Changelog' })}>View changelog</button></SettingRow>
      </div>
    {/if}
  </div>
</div>

<style>
  .set { display: grid; grid-template-columns: minmax(160px, 220px) minmax(0, 1fr); gap: 28px; padding: 24px 32px 40px; max-width: 1200px; margin: 0 auto; }
  .body { min-width: 0; }
  .ssearch { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 10px; margin-bottom: 8px; border-radius: var(--radius-pill); background: var(--input-bg); border: var(--border-w) solid var(--border); color: var(--text-3); }
  .ssearch:focus-within { border-color: var(--accent); color: var(--text); }
  .ssearch input { flex: 1; min-width: 0; background: none; border: 0; outline: none; font-size: 13px; }
  .shits { display: flex; flex-direction: column; gap: 1px; margin-bottom: 8px; padding: 4px; border-radius: var(--radius-md); background: var(--card-bg); border: var(--border-w) solid var(--border); }
  .sn .shits button { flex-direction: column; align-items: flex-start; gap: 0; padding: 6px 10px; font-size: 13px; }
  .sn .shits button b { font-weight: 600; color: var(--text); }
  .sn .shits button span { font-size: 11.5px; }
  .sn .shits button.sel { background: var(--accent-soft); }
  .shits .none { padding: 10px; font-size: 12.5px; text-align: center; }
  :global(.flash-hit) { animation: flashhit 1.8s var(--ease); border-radius: var(--radius); }
  @keyframes flashhit { 0%, 60% { background: var(--accent-soft); box-shadow: 0 0 0 6px var(--accent-soft); } 100% { background: transparent; box-shadow: 0 0 0 6px transparent; } }
  .sn { display: flex; flex-direction: column; gap: 2px; position: sticky; top: 0; align-self: start; }
  .sn button { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border-radius: var(--radius-md); color: var(--text-2); font-weight: 550; text-align: left; transition: background var(--t), color var(--t); }
  .sn button:hover { background: var(--hover); color: var(--text); }
  .sn button.on { background: var(--sidebar-active-bg); color: var(--sidebar-active-fg); }
  h2 { font-size: 22px; margin-bottom: 16px; }
  h3 { font-size: 14px; margin: 24px 0 10px; color: var(--text-2); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  h3.first { margin-top: 4px; }
  .sw.off { opacity: 0.45; pointer-events: none; }
  .fsg { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; padding: 4px 0 16px; }
  .fsc { display: flex; flex-direction: column; gap: 4px; padding: 12px 14px; text-align: left; border-radius: var(--radius-lg); border: var(--border-w) solid var(--border); background: var(--card-bg); transition: border-color var(--t), box-shadow var(--t); }
  .fsc.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .fn { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-weight: 650; font-size: 13.5px; }
  .fn :global(svg) { color: var(--accent); }
  .fd { font-size: 12px; line-height: 1.4; }
  .sec { padding: 4px 22px; }
  .help { font-size: 12.5px; padding: 14px 0 4px; max-width: 700px; }
  .help .link { color: var(--accent); display: inline-flex; gap: 3px; align-items: center; }
  .col { display: flex; flex-direction: column; gap: 4px; }
  .small { font-size: 12px; }
  .sl { width: 220px; }
  .tok { font-family: var(--font-mono); font-size: 12.5px; flex: 1; }
  .val { min-width: 62px; font-size: 12.5px; font-variant-numeric: tabular-nums; color: var(--text-2); text-align: right; }
  .sw { display: flex; gap: 8px; align-items: center; }
  .dot { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; transition: transform var(--t); }
  .dot:hover { transform: scale(1.15); }
  .dot.on { box-shadow: 0 0 0 2px var(--bg-2), 0 0 0 4px currentColor; }
  .auto { padding: 3px 12px; border-radius: var(--radius-pill); background: linear-gradient(90deg, #ff5c8a, #7c5cff, #22b8f0); color: #fff; font-size: 12px; font-weight: 700; }
  .auto.on { box-shadow: 0 0 0 2px var(--bg-2), 0 0 0 4px var(--text-2); }
  input[type='color'] { width: 28px; height: 28px; padding: 0; border: 0; border-radius: 50%; background: none; cursor: pointer; }
  .eq { padding: 8px 0 18px; transition: opacity var(--t); }
  .eq.off { opacity: 0.45; }
  .curve { width: 100%; max-width: 760px; height: 70px; display: block; margin: 0 auto 6px; padding: 0 4%; }
  .bands { display: flex; justify-content: center; gap: 2px; width: 100%; }
  .band { display: flex; flex-direction: column; align-items: center; gap: 8px; flex: 1 1 0; min-width: 0; max-width: 56px; }
  .band.pre { margin-right: 8px; padding-right: 8px; border-right: var(--border-w) solid var(--border); max-width: 66px; }
  .db { font-size: 11px; font-variant-numeric: tabular-nums; color: var(--text-2); }
  .hz { font-size: 11px; color: var(--text-3); font-weight: 600; }
  input.vs { -webkit-appearance: slider-vertical; appearance: slider-vertical; writing-mode: vertical-lr; direction: rtl; width: 22px; height: 160px; accent-color: var(--accent); cursor: pointer; }
  .provs { padding: 6px; display: flex; flex-direction: column; gap: 2px; }
  .prov { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: var(--radius); cursor: grab; transition: background var(--t), opacity var(--t); }
  .prov:hover { background: var(--surface); }
  .prov.off { opacity: 0.55; }
  .prov.over { box-shadow: 0 -3px 0 var(--accent); }
  .prov :global(.grip) { flex: none; }
  .rank { width: 16px; text-align: center; font-weight: 700; flex: none; }
  .pm { flex: 1; min-width: 0; }
  .pl { font-weight: 600; font-size: 13.5px; }
  .pd { font-size: 12.5px; }
  @container vp (max-width: 900px) {
    .set { grid-template-columns: minmax(0, 1fr); gap: 12px; padding: 20px 20px 32px; }
    .sn { flex-direction: row; flex-wrap: wrap; position: static; gap: 4px; }
    .sn .page-title { flex-basis: 100%; }
  }
</style>
