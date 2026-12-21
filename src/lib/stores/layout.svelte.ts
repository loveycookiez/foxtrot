import { settings } from './settings.svelte'
import { debounce } from '../util/format'
import { defaultPlayerBarButtons, isPluginBarId, type PlayerBarButton } from '../layouts/playerBar'

export type RightTab = 'queue' | 'lyrics' | 'info'
export interface ColumnDef { id: string; visible: boolean; width: number }
export interface WidgetDef { id: string; visible: boolean }

/**
 * The frontend-owned UI state, persisted as `settings.uiLayout` (and mirrored to localStorage
 * for a flicker-free start). Layout presets (src/lib/layouts/presets) are `Partial<LayoutData>`.
 * Unknown/old fields are repaired by `normalize`, so adding a field only needs a default here.
 */
export interface LayoutData {
  /** Schema version. 2: "Made for you" (suggestions) widget promoted to the top of Home. */
  v: 2
  /** Id of the last applied layout preset (informational; manual tweaks keep it). */
  preset: string | null
  /** Id of the active appearance (skin), see src/lib/appearances. 'default' = the built-in look. */
  appearance: string

  // ---- sidebar / navigation
  sidebarSide: 'left' | 'right'
  /** Hide the sidebar completely (useful with navStyle 'tabs'). */
  sidebarVisible: boolean
  sidebarWidth: number
  sidebarCollapsed: boolean
  sidebarSections: string[]
  navOrder: string[]
  /** 'sidebar': navigation lives in the sidebar. 'tabs': a top tab strip below the titlebar. */
  navStyle: 'sidebar' | 'tabs'

  // ---- right panel
  rightWidth: number
  rightOpen: boolean
  rightTab: RightTab

  // ---- player bar
  /** Transport alignment inside the bar. */
  playerBar: 'center' | 'left'
  playerBarPos: 'bottom' | 'top'
  /** 'full': classic 3-column bar. 'compact': one slim row. 'floating': a rounded dock over the content. */
  playerBarVariant: 'full' | 'compact' | 'floating'
  /** Right-hand player bar buttons in display order, each shown or hidden (see layouts/playerBar.ts). */
  playerBarButtons: PlayerBarButton[]

  // ---- content
  /** Max width of page content in px; 0 = no limit. */
  contentMaxWidth: number
  contentAlign: 'center' | 'start'
  /** 'auto' follows the Settings "Compact mode" switch. */
  density: 'auto' | 'comfortable' | 'compact'
  /** Multiplier for cover-card sizes (0.7 to 1.6). */
  coverScale: number
  /** Home widgets in display order. Plugin widgets use ids "plugin:<pluginId>:<widgetId>". */
  homeWidgets: WidgetDef[]
  columns: ColumnDef[]

  // ---- fullscreen + visualizer
  /** Fullscreen style id (src/lib/fullscreen/styles). */
  fsStyle: string
  fsLyrics: boolean
  /** Visualizer on/off per fullscreen style id. */
  fsViz: Record<string, boolean>
  /** Visualizer preset id (src/lib/visualizers/presets). */
  vizStyle: string
  /** Master visualizer switch (Now Playing + fullscreen). */
  vizEnabled: boolean
  /** Tiny visualizer in the player bar. */
  miniViz: boolean

  // ---- themes (settings.theme picks dark / light / system; these pick the preset per mode)
  themeDark: string
  themeLight: string

  // ---- plugins
  /** Explicit enable/disable per plugin id (absent = the plugin's defaultEnabled). */
  plugins: Record<string, boolean>
  /** Values of each plugin's declared settings. */
  pluginSettings: Record<string, Record<string, unknown>>
}

export const COLUMN_META: Record<string, { label: string; min: number; align?: 'right' }> = {
  index: { label: '#', min: 40 },
  title: { label: 'Title', min: 160 },
  artist: { label: 'Artist', min: 100 },
  album: { label: 'Album', min: 100 },
  genre: { label: 'Genre', min: 70 },
  year: { label: 'Year', min: 50 },
  plays: { label: 'Plays', min: 50, align: 'right' },
  added: { label: 'Added', min: 80 },
  format: { label: 'Format', min: 60 },
  duration: { label: 'Time', min: 56, align: 'right' },
}
export const WIDGET_META: Record<string, string> = {
  continue: 'Continue listening',
  suggestions: 'Made for you',
  recent: 'Recently played',
  added: 'Recently added',
  top: 'Top this week',
  playlists: 'Your playlists',
}
export const NAV_META: Record<string, string> = {
  home: 'Home', search: 'Search', discover: 'Discover', library: 'Library', downloads: 'Downloads', stats: 'Stats', settings: 'Settings',
}
export const SECTION_META: Record<string, string> = { nav: 'Navigation', playlists: 'Playlists' }

export function defaultLayout(): LayoutData {
  return {
    v: 2, preset: 'classic', appearance: 'default',
    sidebarSide: 'left', sidebarVisible: true, sidebarWidth: 248, sidebarCollapsed: false,
    sidebarSections: ['nav', 'playlists'],
    navOrder: ['home', 'search', 'discover', 'library', 'downloads', 'stats', 'settings'],
    navStyle: 'sidebar',
    rightWidth: 340, rightOpen: false, rightTab: 'queue',
    playerBar: 'center', playerBarPos: 'bottom', playerBarVariant: 'full',
    playerBarButtons: defaultPlayerBarButtons(),
    contentMaxWidth: 1500, contentAlign: 'center', density: 'auto', coverScale: 1,
    homeWidgets: Object.keys(WIDGET_META).map((id) => ({ id, visible: true })),
    columns: [
      { id: 'index', visible: true, width: 48 }, { id: 'title', visible: true, width: 320 }, { id: 'artist', visible: true, width: 190 },
      { id: 'album', visible: true, width: 190 }, { id: 'genre', visible: false, width: 110 }, { id: 'year', visible: false, width: 64 },
      { id: 'plays', visible: false, width: 64 }, { id: 'added', visible: true, width: 110 }, { id: 'format', visible: false, width: 72 },
      { id: 'duration', visible: true, width: 70 },
    ],
    fsStyle: 'immersive', fsLyrics: false, fsViz: { immersive: true, simple: false },
    vizStyle: 'bars', vizEnabled: true, miniViz: false,
    themeDark: 'foxfire', themeLight: 'daylight',
    plugins: {}, pluginSettings: {},
  }
}

const isObj = (x: unknown): x is Record<string, unknown> => !!x && typeof x === 'object' && !Array.isArray(x)
const oneOf = <T extends string>(v: unknown, allowed: readonly T[], def: T): T => (allowed.includes(v as T) ? (v as T) : def)
const num = (v: unknown, min: number, max: number, def: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : def)
const str = (v: unknown, def: string) => (typeof v === 'string' && v ? v : def)
const bool = (v: unknown, def: boolean) => (typeof v === 'boolean' ? v : def)

/** Merge a stored (or preset) blob over a base, repairing types and keeping list ids valid. */
export function normalize(raw: unknown, base: LayoutData = defaultLayout()): LayoutData {
  const d = defaultLayout()
  if (!isObj(raw)) return base
  const r = raw as Partial<LayoutData>
  const b = base
  const mergeList = <T extends { id: string }>(stored: T[] | undefined, def: T[], keep?: (id: string) => boolean) => {
    if (!Array.isArray(stored)) return def
    const known = new Set(def.map((x) => x.id))
    const seen = new Set<string>()
    const kept = stored.filter((x) => isObj(x) && typeof x.id === 'string' && (known.has(x.id) || keep?.(x.id)) && !seen.has(x.id) && seen.add(x.id))
    return [...kept, ...def.filter((x) => !seen.has(x.id))]
  }
  const mergeIds = (stored: string[] | undefined, def: string[]) => {
    if (!Array.isArray(stored)) return def
    const kept = stored.filter((x, i) => def.includes(x) && stored.indexOf(x) === i)
    return [...kept, ...def.filter((x) => !kept.includes(x))]
  }
  /** Like mergeIds, but ids the stored list lacks (new nav items) slot in after their default predecessor. */
  const mergeNav = (stored: string[] | undefined, def: string[]) => {
    if (!Array.isArray(stored)) return def
    const out = stored.filter((x, i) => def.includes(x) && stored.indexOf(x) === i)
    for (const id of def) {
      if (out.includes(id)) continue
      const prev = def[def.indexOf(id) - 1]
      const at = prev ? out.indexOf(prev) : -1
      out.splice(at >= 0 ? at + 1 : out.length, 0, id)
    }
    return out
  }
  const homeWidgets = mergeList(r.homeWidgets, mergeList(b.homeWidgets, d.homeWidgets, (id) => id.startsWith('plugin:')), (id) => id.startsWith('plugin:'))
  // v1 -> v2: older saved layouts had "Made for you" last, where nobody saw it. Move it right
  // after "Continue listening" (or to the top) and make it visible, once.
  if ((r as { v?: unknown }).v === 1) { // only saved v1 blobs; presets carry no version
    const i = homeWidgets.findIndex((w) => w.id === 'suggestions')
    if (i >= 0) {
      const [w] = homeWidgets.splice(i, 1)
      const c = homeWidgets.findIndex((x) => x.id === 'continue')
      homeWidgets.splice(c >= 0 ? c + 1 : 0, 0, { ...w, visible: true })
    }
  }
  return {
    v: 2,
    preset: typeof r.preset === 'string' ? r.preset : r.preset === null ? null : b.preset,
    appearance: str(r.appearance, b.appearance),
    sidebarSide: oneOf(r.sidebarSide, ['left', 'right'], b.sidebarSide),
    sidebarVisible: bool(r.sidebarVisible, b.sidebarVisible),
    sidebarWidth: num(r.sidebarWidth, 200, 420, b.sidebarWidth),
    sidebarCollapsed: bool(r.sidebarCollapsed, b.sidebarCollapsed),
    sidebarSections: mergeIds(r.sidebarSections, b.sidebarSections.length ? mergeIds(b.sidebarSections, d.sidebarSections) : d.sidebarSections),
    navOrder: mergeNav(r.navOrder, mergeNav(b.navOrder, d.navOrder)),
    navStyle: oneOf(r.navStyle, ['sidebar', 'tabs'], b.navStyle),
    rightWidth: num(r.rightWidth, 260, 620, b.rightWidth),
    rightOpen: bool(r.rightOpen, b.rightOpen),
    rightTab: oneOf(r.rightTab, ['queue', 'lyrics', 'info'], b.rightTab),
    playerBar: oneOf(r.playerBar, ['center', 'left'], b.playerBar),
    playerBarPos: oneOf(r.playerBarPos, ['bottom', 'top'], b.playerBarPos),
    playerBarVariant: oneOf(r.playerBarVariant, ['full', 'compact', 'floating'], b.playerBarVariant),
    playerBarButtons: mergeList(r.playerBarButtons, mergeList(b.playerBarButtons, d.playerBarButtons, isPluginBarId), isPluginBarId).map((x) => ({ id: x.id, visible: bool(x.visible, true) })),
    contentMaxWidth: num(r.contentMaxWidth, 0, 4000, b.contentMaxWidth),
    contentAlign: oneOf(r.contentAlign, ['center', 'start'], b.contentAlign),
    density: oneOf(r.density, ['auto', 'comfortable', 'compact'], b.density),
    coverScale: num(r.coverScale, 0.7, 1.6, b.coverScale),
    homeWidgets,
    columns: mergeList(r.columns, mergeList(b.columns, d.columns)),
    fsStyle: str(r.fsStyle, b.fsStyle),
    fsLyrics: bool(r.fsLyrics, b.fsLyrics),
    fsViz: { ...b.fsViz, ...(isObj(r.fsViz) ? (Object.fromEntries(Object.entries(r.fsViz).filter(([, v]) => typeof v === 'boolean')) as Record<string, boolean>) : {}) },
    vizStyle: str(r.vizStyle, b.vizStyle),
    vizEnabled: bool(r.vizEnabled, b.vizEnabled),
    miniViz: bool(r.miniViz, b.miniViz),
    themeDark: str(r.themeDark, b.themeDark),
    themeLight: str(r.themeLight, b.themeLight),
    plugins: isObj(r.plugins) ? (Object.fromEntries(Object.entries(r.plugins).filter(([, v]) => typeof v === 'boolean')) as Record<string, boolean>) : b.plugins,
    pluginSettings: isObj(r.pluginSettings) ? (Object.fromEntries(Object.entries(r.pluginSettings).filter(([, v]) => isObj(v))) as Record<string, Record<string, unknown>>) : b.pluginSettings,
  }
}

/**
 * Extra JSON blobs that live next to the layout inside `settings.uiLayout` but outside the
 * reactive layout object (e.g. plugin storage), so frequent writes do not re-render the UI.
 */
export interface LayoutExtra { get: () => unknown; set: (v: unknown) => void }

const LS_KEY = 'foxtrot.layout'

/** Browser mock + QA params (?theme, ?layout, ...) start from defaults so screenshots are reproducible. */
function qaMode(): boolean {
  if (typeof window === 'undefined' || '__TAURI_INTERNALS__' in window) return false
  const q = new URLSearchParams(location.search)
  return ['theme', 'layout', 'appearance', 'fs', 'viz', 'plugins', 'fresh'].some((k) => q.has(k))
}

function fromLocal(): { d: LayoutData; raw: unknown } {
  if (qaMode()) return { d: defaultLayout(), raw: null }
  try {
    const raw = JSON.parse(localStorage.getItem(LS_KEY) ?? 'null')
    return { d: normalize(raw), raw }
  } catch { return { d: defaultLayout(), raw: null } }
}

class LayoutStore {
  d = $state<LayoutData>(defaultLayout())
  private extras = new Map<string, LayoutExtra>()
  private pendingExtras: Record<string, unknown> = {}

  constructor() {
    const { d, raw } = fromLocal()
    this.d = d
    if (isObj(raw)) this.pendingExtras = raw
    settings.onExternalLayout = (l) => {
      if (!isObj(l)) return
      for (const [k, ex] of this.extras) if (k in l) ex.set(l[k])
      const n = normalize(l)
      if (JSON.stringify(n) !== JSON.stringify($state.snapshot(this.d))) this.d = n
    }
  }

  /** True when lists should render dense (layout density or the Settings switch). */
  get compact(): boolean {
    return this.d.density === 'compact' || (this.d.density === 'auto' && settings.value.compactMode)
  }

  set(patch: Partial<LayoutData>) {
    this.d = { ...this.d, ...patch }
    this.persist()
  }

  /** Replace the whole layout (used by presets and undo). */
  replace(next: LayoutData) {
    this.d = normalize(next)
    this.persist()
  }

  reset() {
    const keep = this.d
    // reset structure, keep personal choices that are not "layout" (theme, plugins, visualizer)
    this.replace({
      ...defaultLayout(),
      themeDark: keep.themeDark, themeLight: keep.themeLight, plugins: keep.plugins, pluginSettings: keep.pluginSettings,
      vizStyle: keep.vizStyle, vizEnabled: keep.vizEnabled, fsStyle: keep.fsStyle,
    })
  }

  /** Register an extra blob stored under `key` in settings.uiLayout (see LayoutExtra). */
  registerExtra(key: string, ex: LayoutExtra) {
    this.extras.set(key, ex)
    if (key in this.pendingExtras) ex.set(this.pendingExtras[key])
  }
  /** Call after an extra's value changed so it gets saved. */
  touch() { this.persist() }

  private persist = debounce(() => {
    const snap: Record<string, unknown> = { ...$state.snapshot(this.d) }
    for (const [k, ex] of this.extras) snap[k] = ex.get()
    try { localStorage.setItem(LS_KEY, JSON.stringify(snap)) } catch { /* ignore */ }
    settings.update({ uiLayout: snap })
  }, 400)

  setColumn(id: string, patch: Partial<ColumnDef>) {
    this.set({ columns: this.d.columns.map((c) => (c.id === id ? { ...c, ...patch } : c)) })
  }
  moveColumn(from: string, to: string) {
    const cols = [...this.d.columns]
    const a = cols.findIndex((c) => c.id === from)
    const b = cols.findIndex((c) => c.id === to)
    if (a < 0 || b < 0 || a === b) return
    const [c] = cols.splice(a, 1)
    cols.splice(b, 0, c)
    this.set({ columns: cols })
  }
  openRight(tab: RightTab) {
    if (this.d.rightOpen && this.d.rightTab === tab) this.set({ rightOpen: false })
    else this.set({ rightOpen: true, rightTab: tab })
  }
}
export const layout = new LayoutStore()
