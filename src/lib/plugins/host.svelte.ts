/**
 * Plugin host: starts/stops enabled plugins live, builds each plugin's sandboxed PluginApi,
 * tracks everything it registers (auto-cleaned on teardown), isolates errors (a failing plugin
 * gets an error badge and is stopped after repeated failures, the app keeps running), persists
 * the enabled set / settings in layout (settings.uiLayout) and plugin storage in
 * uiLayout.pluginData.
 */
import { untrack } from 'svelte'
import { slots, nextUid } from './slots.svelte'
import { pluginDefs, getPluginDef } from './registry'
import type { PluginApi, PluginDefinition, PluginSetting, Disposer, OverlayWindowHandle, PluginWindowOptions, Teardown } from './types'
import * as A from '../api'
import { isTauri, errMsg, type EventMap } from '../api'
import { playerStore } from '../stores/player.svelte'
import { lib } from '../stores/library.svelte'
import { toasts } from '../stores/toasts.svelte'
import { layout } from '../stores/layout.svelte'
import { ui } from '../stores/ui.svelte'
import { nav } from '../stores/router.svelte'
import { themes } from '../themes/registry'
import { themeManager } from '../themes/manager.svelte'
import { layouts, applyLayout } from '../layouts/registry'
import { visualizers } from '../visualizers/registry'
import { parseHotkey, toAccelerator } from '../util/hotkey'
import { windowLabel } from '../util/win'
import { listen as tauriListen, emit as tauriEmit } from '@tauri-apps/api/event'
import { setFullscreen as fsSet } from '../fullscreen'

export interface PluginStatus { running: boolean; error: string | null; errorCount: number; crashed: boolean }

// ---------------------------------------------------------------- persisted plugin data
const data: Record<string, Record<string, unknown>> = {}
layout.registerExtra('pluginData', {
  get: () => data,
  set: (v) => {
    if (!v || typeof v !== 'object') return
    for (const k of Object.keys(data)) delete data[k]
    for (const [k, x] of Object.entries(v as Record<string, unknown>)) if (x && typeof x === 'object') data[k] = { ...(x as Record<string, unknown>) }
  },
})

// ---------------------------------------------------------------- cross-window bus
interface BusMsg { from: string; pluginId: string; channel: string; payload: unknown }
const BUS = 'plugin-bus'
const busListeners = new Set<(m: BusMsg) => void>()
let busReady: Promise<void> | null = null
let bc: BroadcastChannel | null = null
function ensureBus() {
  if (busReady) return busReady
  busReady = (async () => {
    const me = windowLabel()
    const deliver = (m: BusMsg) => { if (m && m.from !== me) busListeners.forEach((l) => l(m)) }
    if (isTauri) {
      await tauriListen<BusMsg>(BUS, (e) => deliver(e.payload))
    } else if (typeof BroadcastChannel !== 'undefined') {
      bc = new BroadcastChannel('foxtrot-' + BUS)
      bc.onmessage = (e) => deliver(e.data as BusMsg)
    }
  })().catch((e) => console.warn('[plugins] bus unavailable', e))
  return busReady
}
async function busSend(pluginId: string, channel: string, payload: unknown) {
  await ensureBus()
  const m: BusMsg = { from: windowLabel(), pluginId, channel, payload }
  if (isTauri) await tauriEmit(BUS, m)
  else bc?.postMessage(m)
}

// ---------------------------------------------------------------- helpers
function settingValue(def: PluginDefinition, s: PluginSetting): unknown {
  const v = layout.d.pluginSettings[def.id]?.[s.key]
  switch (s.type) {
    case 'boolean': return typeof v === 'boolean' ? v : s.default
    case 'number': return typeof v === 'number' && Number.isFinite(v) ? Math.min(s.max, Math.max(s.min, v)) : s.default
    case 'select': return typeof v === 'string' && s.options.some((o) => o.value === v) ? v : s.default
    default: return typeof v === 'string' ? v : s.default
  }
}
/** A live, read-only object whose properties read the current setting values (reactive). */
function settingsView(def: PluginDefinition): Record<string, unknown> {
  const o: Record<string, unknown> = {}
  for (const s of def.settings ?? []) Object.defineProperty(o, s.key, { enumerable: true, get: () => settingValue(def, s) })
  return Object.freeze(o)
}
function settingsKey(def: PluginDefinition): string {
  return JSON.stringify((def.settings ?? []).map((s) => settingValue(def, s)))
}
const noop: Disposer = () => {}

interface Running {
  def: PluginDefinition
  ctrl: AbortController
  disposers: Set<Disposer>
  teardown?: Teardown
  windows: Set<string>
  key: string
  api: PluginApi
}

// ---------------------------------------------------------------- host
class PluginHost {
  readonly defs = pluginDefs
  status = $state<Record<string, PluginStatus>>({})
  /** QA override (?plugins=a,b in the browser mock): exactly these are enabled. */
  qa = $state<Set<string> | null>(null)
  private running = new Map<string, Running>()
  private errorTimes = new Map<string, number[]>()
  private toasted = new Set<string>()

  constructor() {
    slots.onError = (id, where, e) => this.report(id, where, e)
  }

  isEnabled(id: string): boolean {
    const def = getPluginDef(id)
    if (!def) return false
    if (this.qa) return this.qa.has(id)
    return layout.d.plugins[id] ?? !!def.defaultEnabled
  }
  setEnabled(id: string, on: boolean) {
    if (this.qa) { const n = new Set(this.qa); if (on) n.add(id); else n.delete(id); this.qa = n }
    layout.set({ plugins: { ...layout.d.plugins, [id]: on } })
    if (on) this.patchStatus(id, { crashed: false, error: null, errorCount: 0 })
  }
  setSetting(id: string, key: string, value: unknown) {
    const cur = layout.d.pluginSettings[id] ?? {}
    layout.set({ pluginSettings: { ...layout.d.pluginSettings, [id]: { ...cur, [key]: value } } })
  }
  resetSettings(id: string) {
    const next = { ...layout.d.pluginSettings }
    delete next[id]
    layout.set({ pluginSettings: next })
  }
  settingsOf(id: string): Record<string, unknown> {
    const def = getPluginDef(id)
    return def ? settingsView(def) : {}
  }
  statusOf(id: string): PluginStatus {
    return this.status[id] ?? { running: false, error: null, errorCount: 0, crashed: false }
  }
  private patchStatus(id: string, p: Partial<PluginStatus>) {
    this.status = { ...this.status, [id]: { ...this.statusOf(id), ...p } }
  }

  /** Record a plugin error; after 8 errors within 10 s the plugin is stopped (until re-enabled). */
  report(id: string, where: string, e: unknown) {
    const msg = errMsg(e)
    console.error(`[plugin ${id}] ${where}:`, e)
    const now = Date.now()
    const times = (this.errorTimes.get(id) ?? []).filter((t) => now - t < 10000)
    times.push(now)
    this.errorTimes.set(id, times)
    const st = this.statusOf(id)
    this.patchStatus(id, { error: `${where}: ${msg}`, errorCount: st.errorCount + 1 })
    const name = getPluginDef(id)?.name ?? id
    if (!this.toasted.has(id)) {
      this.toasted.add(id)
      toasts.push('error', `Plugin "${name}" hit an error: ${msg}`, 7000, { label: 'Details', run: () => nav.settings('plugins') })
    }
    if (times.length >= 8 && this.running.has(id)) {
      this.patchStatus(id, { crashed: true })
      this.stop(id)
      toasts.error(`Plugin "${name}" was stopped after repeated errors`)
    }
  }

  /** Reconcile running plugins with the enabled set and settings. Call from an $effect. */
  sync() {
    const wanted = this.defs.map((d) => [d, this.isEnabled(d.id) && !this.statusOf(d.id).crashed] as const)
    const keys = this.defs.map((d) => settingsKey(d))
    untrack(() => {
      wanted.forEach(([def, want], i) => {
        const r = this.running.get(def.id)
        if (want && !r) this.start(def)
        else if (!want && r) this.stop(def.id)
        else if (want && r && r.key !== keys[i]) {
          r.key = keys[i]
          if (def.onSettingsChange) slots.safe(def.id, 'onSettingsChange', () => def.onSettingsChange!(settingsView(def) as never, r.api))
          else { this.stop(def.id); this.start(def) }
        }
      })
    })
  }

  start(def: PluginDefinition) {
    if (this.running.has(def.id)) return
    const r: Running = { def, ctrl: new AbortController(), disposers: new Set(), windows: new Set(), key: settingsKey(def), api: null as unknown as PluginApi }
    r.api = createApi(def, 'main', r, this)
    this.running.set(def.id, r)
    this.patchStatus(def.id, { running: true, error: null })
    try {
      const res = def.setup(r.api, settingsView(def) as never)
      if (res && typeof (res as Promise<unknown>).then === 'function') {
        ;(res as Promise<void | Teardown>).then(
          (td) => { if (typeof td === 'function') { if (this.running.get(def.id) === r) r.teardown = td; else slots.safe(def.id, 'teardown', td) } },
          (e) => { this.report(def.id, 'setup', e); this.stop(def.id) },
        )
      } else if (typeof res === 'function') r.teardown = res
    } catch (e) {
      this.report(def.id, 'setup', e)
      this.stop(def.id)
    }
  }

  stop(id: string) {
    const r = this.running.get(id)
    if (!r) return
    this.running.delete(id)
    r.ctrl.abort()
    if (r.teardown) slots.safe(id, 'teardown', r.teardown)
    for (const d of r.disposers) slots.safe(id, 'dispose', d)
    r.disposers.clear()
    slots.clear(id)
    for (const label of r.windows) void A.windowApi.closeOverlay(label).catch(() => {})
    this.patchStatus(id, { running: false })
  }

  stopAll() { for (const id of [...this.running.keys()]) this.stop(id) }

  /** Build the api + settings for a plugin overlay window (no setup() is run there). */
  windowContext(pluginId: string): { def: PluginDefinition; api: PluginApi; settings: Record<string, unknown> } | null {
    const def = getPluginDef(pluginId)
    if (!def) return null
    const r: Running = { def, ctrl: new AbortController(), disposers: new Set(), windows: new Set(), key: '', api: null as unknown as PluginApi }
    r.api = createApi(def, 'window', r, this)
    // storage writes from overlay windows are forwarded to the main window, which persists them
    return { def, api: r.api, settings: settingsView(def) }
  }

  /** Main window: accept storage writes forwarded from overlay windows. */
  listenForWindowStorage() {
    void ensureBus()
    busListeners.add((m) => {
      if (m.channel !== '__storage') return
      const p = m.payload as { key: string; value?: unknown; del?: boolean }
      const bag = (data[m.pluginId] ??= {})
      if (p.del) delete bag[p.key]; else bag[p.key] = p.value
      layout.touch()
    })
  }
}

// ---------------------------------------------------------------- api factory
function createApi(def: PluginDefinition, mode: 'main' | 'window', r: Running, host: PluginHost): PluginApi {
  const id = def.id
  const name = def.name
  const main = mode === 'main'
  const track = (d: Disposer): Disposer => {
    let done = false
    const once = () => { if (done) return; done = true; r.disposers.delete(once); d() }
    r.disposers.add(once)
    return once
  }
  const guardFn = <F extends (...a: never[]) => unknown>(where: string, f: F) => ((...a: Parameters<F>) => slots.safe(id, where, () => f(...a))) as F
  const mainOnly = (what: string): Disposer => { console.warn(`[plugin ${id}] ${what} is ignored in overlay windows`); return noop }
  const base = { pluginId: id, pluginName: name }
  const myLabel = windowLabel()
  const overlayLabel = (n?: string) => 'overlay-' + id + (n && n !== 'default' ? '--' + n : '')

  const api: PluginApi = {
    id,
    signal: r.ctrl.signal,
    context: mode,
    player: {
      get state() { return playerStore.s },
      get current() { return playerStore.current },
      get playing() { return playerStore.playing },
      get position() { return playerStore.pos },
      get duration() { return playerStore.duration },
      get volume() { return playerStore.s.muted ? 0 : playerStore.s.volume },
      get queue() { return playerStore.s.queue },
      play: () => playerStore.play(),
      pause: () => playerStore.pause(),
      toggle: () => playerStore.toggle(),
      next: () => playerStore.next(),
      prev: () => playerStore.prev(),
      seek: (ms) => playerStore.seek(ms),
      seekBy: (ms) => playerStore.seekBy(ms),
      setVolume: (v) => playerStore.setVolume(v),
      toggleMute: () => playerStore.toggleMute(),
      toggleShuffle: () => playerStore.toggleShuffle(),
      cycleRepeat: () => playerStore.cycleRepeat(),
      queueAdd: async (t, next = false) => playerStore.queueAdd(t, next),
      playTracks: async (t, i = 0, ctx = null) => playerStore.playTracks(t, i, ctx),
      toggleFavorite: async (t) => { const v = !t.favorite; playerStore.markFavorite(t.id, v); await lib.setFavorite(t, v) },
    },
    library: {
      get tracks() { return lib.tracks },
      list: (q = {}) => A.library.listTracks(q),
      get: (tid) => A.library.getTrack(tid),
      artists: () => A.library.listArtists(),
      albums: (artist = null) => A.library.listAlbums(artist),
    },
    invoke: {
      player: A.player, library: A.library, playlists: A.playlists, stats: A.stats, lyrics: A.lyrics,
      radio: A.radio, downloads: A.downloads, settings: A.settingsApi, window: A.windowApi,
    },
    on<K extends keyof EventMap>(event: K, cb: (payload: EventMap[K]) => void): Disposer {
      let un: (() => void) | null = null
      let dead = false
      const safeCb = guardFn(`on(${event})`, cb)
      void A.on(event, (p) => { if (!dead) safeCb(p) }).then((u) => { if (dead) u(); else un = u }).catch((e) => host.report(id, `on(${event})`, e))
      return track(() => { dead = true; un?.() })
    },
    toast: {
      info: (m) => toasts.info(m),
      success: (m) => toasts.success(m),
      error: (m) => toasts.error(m),
      show: (m, o = {}) => toasts.push(o.kind ?? 'info', m, o.ms ?? 4200, o.action),
    },
    notify: async (title, body) => {
      try { await A.windowApi.notify(title, body ?? null) } catch (e) { toasts.info(body ? `${title}: ${body}` : title); throw e }
    },
    storage: {
      get<T>(key: string, fallback: T): T {
        const v = data[id]?.[key]
        return v === undefined ? fallback : (v as T)
      },
      set(key, value) {
        const bag = (data[id] ??= {})
        bag[key] = value
        if (main) layout.touch()
        else void busSend(id, '__storage', { key, value })
      },
      delete(key) {
        if (data[id]) delete data[id][key]
        if (main) layout.touch()
        else void busSend(id, '__storage', { key, del: true })
      },
      all: () => ({ ...(data[id] ?? {}) }),
    },
    registerCommand(cmd) {
      if (!main) return mainOnly('registerCommand')
      const e = { ...base, uid: nextUid(), cmd: { ...cmd, run: guardFn(`command ${cmd.id}`, cmd.run) } }
      slots.commands = [...slots.commands, e]
      return track(() => (slots.commands = slots.commands.filter((x) => x.uid !== e.uid)))
    },
    registerShortcut(s) {
      if (!main) return mainOnly('registerShortcut')
      const hk = parseHotkey(s.keys)
      if (!hk) { host.report(id, 'registerShortcut', new Error(`invalid keys "${s.keys}"`)); return noop }
      const e = { ...base, uid: nextUid(), keys: s.keys, hk, label: s.label, allowInInputs: !!s.allowInInputs, run: s.run }
      slots.shortcuts = [...slots.shortcuts, e]
      return track(() => (slots.shortcuts = slots.shortcuts.filter((x) => x.uid !== e.uid)))
    },
    async registerGlobalShortcut(keys, run) {
      if (!main) return mainOnly('registerGlobalShortcut')
      if (!isTauri) return api.registerShortcut({ keys, run: () => run(), label: `${keys} (global; in-app only in the browser)`, allowInInputs: true })
      const acc = toAccelerator(keys)
      const gs = await import('@tauri-apps/plugin-global-shortcut')
      try { if (await gs.isRegistered(acc)) await gs.unregister(acc) } catch { /* ignore */ }
      if (r.ctrl.signal.aborted) return noop
      await gs.register(acc, (ev) => { if (ev.state === 'Pressed') slots.safe(id, `global ${keys}`, run) })
      // the plugin may have been stopped while register() was in flight: undo it right away
      if (r.ctrl.signal.aborted) { void gs.unregister(acc).catch(() => {}); return noop }
      return track(() => { void gs.unregister(acc).catch(() => {}) })
    },
    registerTrackMenuItem(item) {
      if (!main) return mainOnly('registerTrackMenuItem')
      const e = { ...base, uid: nextUid(), item }
      slots.menuItems = [...slots.menuItems, e]
      return track(() => (slots.menuItems = slots.menuItems.filter((x) => x.uid !== e.uid)))
    },
    registerPlayerBarItem(component, props = {}, opts = {}) {
      if (!main) return mainOnly('registerPlayerBarItem')
      const e = { ...base, uid: nextUid(), component, props: { ...props, api, settings: settingsView(def) }, side: opts.side ?? 'right', order: opts.order ?? 100 }
      slots.playerBar = [...slots.playerBar, e].sort((a, b) => a.order - b.order)
      return track(() => (slots.playerBar = slots.playerBar.filter((x) => x.uid !== e.uid)))
    },
    registerHomeWidget(w) {
      if (!main) return mainOnly('registerHomeWidget')
      const e = { ...base, uid: nextUid(), id: `plugin:${id}:${w.id}`, title: w.title, component: w.component, props: { ...(w.props ?? {}), api, settings: settingsView(def) }, order: 100 }
      slots.homeWidgets = [...slots.homeWidgets.filter((x) => x.id !== e.id), e]
      return track(() => (slots.homeWidgets = slots.homeWidgets.filter((x) => x.uid !== e.uid)))
    },
    registerOverlay(component, props = {}) {
      if (!main) return mainOnly('registerOverlay')
      const e = { ...base, uid: nextUid(), component, props: { ...props, api, settings: settingsView(def) }, order: 100 }
      slots.overlays = [...slots.overlays, e]
      return track(() => (slots.overlays = slots.overlays.filter((x) => x.uid !== e.uid)))
    },
    registerSettingsSection(component, props = {}) {
      if (!main) return mainOnly('registerSettingsSection')
      const e = { ...base, uid: nextUid(), component, props: { ...props, api, settings: settingsView(def) }, order: 100 }
      slots.settingsSections = [...slots.settingsSections, e]
      return track(() => (slots.settingsSections = slots.settingsSections.filter((x) => x.uid !== e.uid)))
    },
    async openWindow(opts: PluginWindowOptions = {}): Promise<OverlayWindowHandle> {
      const n = opts.name ?? 'default'
      if (!def.windows?.[n]) throw new Error(`plugin "${id}" has no window "${n}" (declare it in definePlugin({ windows }))`)
      const label = overlayLabel(n)
      await A.windowApi.openOverlay({ width: 360, height: 200, ...opts, label, title: opts.title ?? name })
      if (main) r.windows.add(label)
      return {
        label,
        close: async () => { r.windows.delete(label); await A.windowApi.closeOverlay(label) },
        setClickThrough: (on) => A.windowApi.setClickThrough(label, on),
      }
    },
    window: {
      label: main ? null : myLabel,
      close: async () => {
        if (main) return
        if (isTauri) { const { getCurrentWindow } = await import('@tauri-apps/api/window'); await getCurrentWindow().close() }
        else window.close()
      },
      setClickThrough: async (on) => { if (!main) await A.windowApi.setClickThrough(myLabel, on) },
    },
    broadcast(channel, payload) { void busSend(id, channel, payload) },
    onBroadcast(channel, cb) {
      void ensureBus()
      const l = (m: BusMsg) => { if (m.pluginId === id && m.channel === channel) slots.safe(id, `onBroadcast(${channel})`, () => cb(m.payload)) }
      busListeners.add(l)
      return track(() => busListeners.delete(l))
    },
    clipboard: {
      readText: async () => {
        if (isTauri) { const c = await import('@tauri-apps/plugin-clipboard-manager'); return (await c.readText()) ?? '' }
        return navigator.clipboard.readText()
      },
      writeText: async (text) => {
        if (isTauri) { const c = await import('@tauri-apps/plugin-clipboard-manager'); await c.writeText(text); return }
        await navigator.clipboard.writeText(text)
      },
    },
    app: {
      get themes() { return themes },
      get activeTheme() { return themeManager.active.id },
      applyTheme: (tid) => themeManager.apply(tid),
      get layouts() { return layouts },
      applyLayout: (lid) => applyLayout(lid),
      get layout() { return layout.d },
      get visualizers() { return visualizers },
      setVisualizer: (vid) => layout.set({ vizStyle: vid }),
      get fullscreen() { return ui.fullscreen },
      setFullscreen: (on) => fsSet(on),
      nav,
    },
    watch(read, cb) {
      const stop = $effect.root(() => {
        $effect(() => {
          let v: ReturnType<typeof read>
          try { v = read() } catch (e) { host.report(id, 'watch', e); return }
          untrack(() => slots.safe(id, 'watch', () => cb(v)))
        })
      })
      return track(stop)
    },
    every(ms, fn) {
      const t = setInterval(() => slots.safe(id, 'every', fn), Math.max(16, ms))
      return track(() => clearInterval(t))
    },
    after(ms, fn) {
      let t: ReturnType<typeof setTimeout>
      // the disposer unregisters itself once the timer has fired, so repeated after() calls do not pile up
      const un = track(() => clearTimeout(t))
      t = setTimeout(() => { un(); slots.safe(id, 'after', fn) }, Math.max(0, ms))
      return un
    },
    log: (...a) => console.log(`[plugin ${id}]`, ...a),
  }
  return api
}

export const pluginHost = new PluginHost()

/**
 * Call once from the main window's root component script: applies ?plugins= (browser mock),
 * starts enabled plugins and keeps them in sync with the enabled set / settings.
 */
export function startPlugins() {
  if (!isTauri && typeof location !== 'undefined') {
    const q = new URLSearchParams(location.search).get('plugins')
    if (q !== null) pluginHost.qa = new Set(q.split(',').map((s) => s.trim()).filter(Boolean))
  }
  pluginHost.listenForWindowStorage()
  $effect(() => { pluginHost.sync() })
  $effect(() => () => pluginHost.stopAll())
}
