/**
 * Plugin contract. One folder per plugin: `src/lib/plugins/<id>/index.ts` default-exporting
 * `definePlugin({...})`, plus any components it needs next to it. Discovered automatically.
 * See docs/EXTENDING.md > Plugins for examples.
 */
import type { Component } from 'svelte'
import type * as Api from '../api'
import type { EventMap, PlayerState, Track, TrackQuery, ArtistSummary, AlbumSummary, OverlayWindowOptions } from '../api'
import type { ThemePreset } from '../themes/types'
import type { LayoutPreset } from '../layouts/types'
import type { VisualizerPreset } from '../visualizers/types'
import type { nav } from '../stores/router.svelte'
import type { LayoutData } from '../stores/layout.svelte'

export type PluginCategory = 'qol' | 'fun' | 'integration' | 'stats'

// ---------------------------------------------------------------- settings
interface SettingBase<K extends string> { key: K; label: string; description?: string }
export type PluginSetting<K extends string = string> =
  | (SettingBase<K> & { type: 'boolean'; default: boolean })
  | (SettingBase<K> & { type: 'number'; default: number; min: number; max: number; step?: number; unit?: string })
  | (SettingBase<K> & { type: 'select'; default: string; options: readonly { value: string; label: string }[] })
  /** `secret` (tokens, passwords) masks the field and adds a show/hide button; it has no effect with `multiline`. */
  | (SettingBase<K> & { type: 'string'; default: string; placeholder?: string; multiline?: boolean; secret?: boolean })
  /** An in-app key combo like "Ctrl+Shift+K" ('' = unassigned). The form shows a "press keys" field. */
  | (SettingBase<K> & { type: 'hotkey'; default: string })
  | (SettingBase<K> & { type: 'color'; default: string })

type ValueOf<S> = S extends { type: 'boolean' } ? boolean : S extends { type: 'number' } ? number : string
/** Typed, reactive, read-only settings values derived from a plugin's `settings` declaration. */
export type SettingValues<S extends readonly PluginSetting[]> = { readonly [E in S[number] as E['key']]: ValueOf<E> }

// ---------------------------------------------------------------- registrations
export type Disposer = () => void

export interface PluginCommand {
  /** Unique within the plugin. */
  id: string
  label: string
  /** Shown under the group heading in the palette (default: the plugin name). */
  group?: string
  icon?: Component<any>
  /** Extra words that should match the palette search. */
  keywords?: string
  run: () => void | Promise<void>
}

export interface PluginShortcut {
  /** "Ctrl+Shift+K", "Alt+ArrowUp", "F8" (see util/hotkey.ts). */
  keys: string
  run: (e: KeyboardEvent) => void
  /** Shown in Settings > Plugins. */
  label?: string
  /** Also fire while typing in an input (default false). */
  allowInInputs?: boolean
}

export interface PluginTrackMenuItem {
  label: string | ((tracks: Track[]) => string)
  icon?: Component<any>
  danger?: boolean
  /** Hide the item unless this returns true. */
  when?: (tracks: Track[]) => boolean
  action: (tracks: Track[]) => void | Promise<void>
}

export interface PluginHomeWidget<P = Record<string, unknown>> {
  /** Unique within the plugin; the layout stores it as "plugin:<pluginId>:<id>". */
  id: string
  title: string
  component: Component<any>
  props?: P
}

export interface OverlayWindowHandle {
  readonly label: string
  close(): Promise<void>
  setClickThrough(enabled: boolean): Promise<void>
}

export type PluginWindowOptions = Partial<Omit<OverlayWindowOptions, 'label'>> & {
  /** Which entry of the plugin's `windows` to show (default 'default'). */
  name?: string
}

/** Props every plugin-provided component receives (plus whatever `props` you registered). */
export interface PluginComponentProps<V = Readonly<Record<string, unknown>>> {
  api: PluginApi
  settings: V
}

// ---------------------------------------------------------------- the API
export interface PluginPlayerApi {
  /** Full reactive player state (read inside $derived/$effect or markup). */
  readonly state: PlayerState
  readonly current: Track | null
  readonly playing: boolean
  /** Interpolated position (ms, updates ~10x per second) and duration. */
  readonly position: number
  readonly duration: number
  readonly volume: number
  readonly queue: Track[]
  play(): Promise<unknown>
  pause(): Promise<unknown>
  toggle(): Promise<unknown>
  next(): Promise<unknown>
  prev(): Promise<unknown>
  seek(ms: number): Promise<unknown>
  seekBy(deltaMs: number): Promise<unknown>
  setVolume(v: number): Promise<unknown>
  toggleMute(): Promise<unknown>
  toggleShuffle(): Promise<unknown>
  cycleRepeat(): Promise<unknown>
  queueAdd(tracks: Track[], playNext?: boolean): Promise<unknown>
  playTracks(tracks: Track[], startIndex?: number, context?: string | null): Promise<unknown>
  toggleFavorite(t: Track): Promise<void>
}

export interface PluginLibraryApi {
  /** Reactive list of all tracks (loaded by the app; empty in overlay windows). */
  readonly tracks: Track[]
  list(query?: Partial<TrackQuery>): Promise<Track[]>
  get(id: number): Promise<Track>
  artists(): Promise<ArtistSummary[]>
  albums(artist?: string | null): Promise<AlbumSummary[]>
}

export interface PluginStorage {
  /** Persisted per-plugin JSON (settings.uiLayout.pluginData[pluginId]). */
  get<T>(key: string, fallback: T): T
  set(key: string, value: unknown): void
  delete(key: string): void
  all(): Readonly<Record<string, unknown>>
}

export interface PluginAppApi {
  readonly themes: readonly ThemePreset[]
  readonly activeTheme: string
  applyTheme(id: string): boolean
  readonly layouts: readonly LayoutPreset[]
  applyLayout(id: string): boolean
  /** Read-only view of the current layout state. */
  readonly layout: Readonly<LayoutData>
  readonly visualizers: readonly VisualizerPreset[]
  setVisualizer(id: string): void
  readonly fullscreen: boolean
  setFullscreen(on: boolean): Promise<void>
  /** Router helpers: nav.home(), nav.artist(name), nav.playlist(id), nav.settings('plugins'), ... */
  readonly nav: typeof nav
}

export interface PluginApi {
  readonly id: string
  /** Aborted when the plugin is disabled / torn down. */
  readonly signal: AbortSignal
  /** 'main' in the app window, 'window' inside one of the plugin's overlay windows. */
  readonly context: 'main' | 'window'
  readonly player: PluginPlayerApi
  readonly library: PluginLibraryApi
  /** Typed wrappers for every backend command (see src/lib/api/index.ts). */
  readonly invoke: {
    player: typeof Api.player; library: typeof Api.library; playlists: typeof Api.playlists; stats: typeof Api.stats
    lyrics: typeof Api.lyrics; radio: typeof Api.radio; downloads: typeof Api.downloads; settings: typeof Api.settingsApi; window: typeof Api.windowApi
  }
  /** Backend event subscription; auto-removed on teardown. */
  on<K extends keyof EventMap>(event: K, cb: (payload: EventMap[K]) => void): Disposer
  readonly toast: {
    info(msg: string): void
    success(msg: string): void
    error(msg: string): void
    show(msg: string, o?: { kind?: 'info' | 'success' | 'error'; ms?: number; action?: { label: string; run: () => void } }): void
  }
  /** Native OS notification (browser mock: Notification API / console). */
  notify(title: string, body?: string): Promise<void>
  readonly storage: PluginStorage
  registerCommand(cmd: PluginCommand): Disposer
  registerShortcut(s: PluginShortcut): Disposer
  /** OS-wide shortcut (works while the app is in the background). Accelerator: "Ctrl+Alt+P". */
  registerGlobalShortcut(keys: string, run: () => void): Promise<Disposer>
  registerTrackMenuItem(item: PluginTrackMenuItem): Disposer
  /** A small component in the player bar ('right' = next to the volume, 'left' = after the title). */
  registerPlayerBarItem(component: Component<any>, props?: Record<string, unknown>, opts?: { side?: 'left' | 'right'; order?: number }): Disposer
  registerHomeWidget(w: PluginHomeWidget): Disposer
  /** A component rendered at the app root (position: fixed yourself). */
  registerOverlay(component: Component<any>, props?: Record<string, unknown>): Disposer
  /** Extra UI under the plugin's card in Settings > Plugins. */
  registerSettingsSection(component: Component<any>, props?: Record<string, unknown>): Disposer
  /** Open (or re-show) one of the plugin's `windows` as a separate OS window. */
  openWindow(opts?: PluginWindowOptions): Promise<OverlayWindowHandle>
  /** In an overlay window: this window (label null in the main window). */
  readonly window: { readonly label: string | null; close(): Promise<void>; setClickThrough(on: boolean): Promise<void> }
  /** Talk between the plugin in the main window and its overlay windows. */
  broadcast(channel: string, payload: unknown): void
  onBroadcast(channel: string, cb: (payload: unknown) => void): Disposer
  readonly clipboard: { readText(): Promise<string>; writeText(text: string): Promise<void> }
  readonly app: PluginAppApi
  /**
   * Reactive watcher (plugins run outside components, so `$effect` is not available in setup):
   * re-runs `read` whenever the reactive state it touches changes and calls `cb` with the value.
   * Example: api.watch(() => api.player.current?.id, (id) => ...). Stopped on teardown.
   */
  watch<T>(read: () => T, cb: (value: T) => void): Disposer
  /** setInterval / setTimeout that are cleared on teardown and error-isolated. */
  every(ms: number, fn: () => void): Disposer
  after(ms: number, fn: () => void): Disposer
  log(...args: unknown[]): void
}

// ---------------------------------------------------------------- definition
export type Teardown = () => void
export type SetupResult = void | Teardown | Promise<void | Teardown>

export interface PluginDefinition<S extends readonly PluginSetting[] = readonly PluginSetting[]> {
  /** Unique, kebab-case; must equal the folder name. */
  id: string
  name: string
  description: string
  category: PluginCategory
  icon: Component<any>
  /** Enabled on first run (default false). */
  defaultEnabled?: boolean
  settings?: S
  version?: string
  author?: string
  order?: number
  /** Runs in the main window when enabled. Register everything through `api`; return a teardown if you created anything else. */
  setup(api: PluginApi, settings: SettingValues<S>): SetupResult
  /** Called on settings edits instead of restarting the plugin (optional). */
  onSettingsChange?(settings: SettingValues<S>, api: PluginApi): void
  /**
   * Components for separate OS windows opened with `api.openWindow({ name })`. They receive
   * `{ api, settings }` (api.context === 'window'; register* calls are no-ops there).
   */
  windows?: Record<string, Component<any>>
}

/** Identity helper with full typing; `settings` keys become typed `settings.<key>` values. */
export function definePlugin<const S extends readonly PluginSetting[] = []>(def: PluginDefinition<S>): PluginDefinition<S> {
  return def
}
