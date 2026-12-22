/**
 * Searchable index of the Settings page (section id + label + keywords). Used by the settings
 * search box and the command palette. Keep it in sync when adding a setting.
 */
import { nav } from './stores/router.svelte'

export interface SettingEntry { section: string; sectionLabel: string; label: string; keywords?: string }

const E = (section: string, sectionLabel: string, items: [string, string?][]): SettingEntry[] =>
  items.map(([label, keywords]) => ({ section, sectionLabel, label, keywords }))

export const SETTINGS_INDEX: SettingEntry[] = [
  ...E('library', 'Library & Downloads', [
    ['Library folders', 'scan music folder add watch subfolders'], ['Scan now', 'rescan full library'], ['Scan on startup'], ['Watch folders for new files'], ['Match songs online', 'deezer itunes tags'], ['Group duplicate copies', 'same song files'], ['Download folder', 'music directory path download location'], ['Remove deleted songs', 'missing cleanup'], ['Clean up missing songs', 'orphan'],
    ['Download format', 'opus m4a mp3 flac codec'], ['MP3 bitrate', 'kbps quality'], ['Filename template', 'naming artist title'],
    ['Concurrent downloads', 'parallel speed'], ['Matching accuracy', 'auto-accept threshold score review'], ['Prefer YouTube Music', 'official'],
    ['Skip duplicates', 'existing'], ['Embed cover art', 'tags artwork'], ['Embed lyrics', 'tags'], ['Spotify credentials', 'client id secret api'],
  ]),
  ...E('playback', 'Playback', [
    ['Output device', 'speakers audio sound card'], ['Crossfade', 'blend transition'], ['Gapless playback', 'albums silence'],
    ['Normalize loudness', 'volume lufs replaygain'], ['Fade on pause', 'click'], ['Resume on start', 'restore queue session'],
  ]),
  ...E('equalizer', 'Equalizer', [['Equalizer', 'eq bands bass treble preset preamp']]),
  ...E('lyrics', 'Lyrics', [['Fetch lyrics automatically', 'auto'], ['Lyrics sources', 'providers lrclib netease kugou youtube order']]),
  ...E('integrations', 'Integrations', [
    ['Media controls', 'media keys flyout smtc'], ['Notify on track change', 'notification toast'], ['Close to tray', 'background minimize'],
    ['Discord rich presence', 'status activity'], ['Browser extension bridge', 'firefox add-on port'], ['Pairing token', 'extension'],
    ['YouTube account', 'google sign in feed discover subscriptions liked playlists'], ['YouTube client ID', 'google oauth client secret cloud console api key credentials'], ['Channels in your feed', 'youtube subscriptions music channels include'],
  ]),
  ...E('appearance', 'Appearance', [
    ['Theme', 'dark light colors gallery mode system'], ['Accent color', 'highlight cover auto'], ['Compact mode', 'density dense'],
    ['Audio visualizer', 'spectrum viz bars'], ['Fullscreen style', 'now playing poster cinema vinyl'], ['Mini visualizer', 'player bar'],
  ]),
  ...E('layout', 'Layout', [
    ['Layout presets', 'compact focus studio gallery widescreen'], ['Sidebar position', 'left right'], ['Navigation style', 'tabs sidebar'],
    ['Player bar', 'position top bottom floating compact'], ['Player bar buttons', 'hide show order reorder sleep timer lyrics queue mini fullscreen volume'], ['Content width', 'max'], ['Cover size', 'scale'], ['Home sections', 'widgets order'],
    ['Track list columns', 'table'],
  ]),
  ...E('plugins', 'Plugins', [['Plugins', 'extensions enable disable addons'], ['Scrobbling', 'listenbrainz scrobble listens last.fm plugin']]),
  ...E('about', 'About', [['About Foxtrot', 'version paths data folder'], ['Check for updates automatically', 'update new version startup'], ['Check now', 'update latest version'], ["Show what's new after updating", 'changelog release notes'], ['View changelog', 'release notes history versions']]),
]

export function searchSettings(q: string, limit = 8): SettingEntry[] {
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean)
  if (!words.length) return []
  return SETTINGS_INDEX.filter((e) => {
    const hay = `${e.label} ${e.sectionLabel} ${e.keywords ?? ''}`.toLowerCase()
    return words.every((w) => hay.includes(w))
  }).slice(0, limit)
}

/** Navigate to a setting's section, then scroll to and flash its row (waits for the lazy view). */
export async function jumpToSetting(e: SettingEntry): Promise<void> {
  nav.settings(e.section)
  const want = e.label.toLowerCase()
  const words = want.split(' ').filter((w) => w.length > 3)
  for (let i = 0; i < 25; i++) {
    await new Promise((r) => setTimeout(r, 60))
    const cand = [...document.querySelectorAll<HTMLElement>('.set .body .lb, .set .body h2, .set .body h3')]
    if (!cand.length) continue
    const el = cand.find((c) => c.textContent?.toLowerCase().includes(want)) ?? cand.find((c) => words.some((w) => c.textContent?.toLowerCase().includes(w)))
    const row = el?.closest<HTMLElement>('.r') ?? el
    if (!row) return
    row.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' })
    row.classList.add('flash-hit')
    setTimeout(() => row.classList.remove('flash-hit'), 1800)
    return
  }
}
