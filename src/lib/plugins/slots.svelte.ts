/**
 * Reactive registration lists that the app's UI reads (palette, context menu, player bar, home,
 * app root, settings). Kept free of heavy imports so any component can read it without import
 * cycles. Only the plugin host writes here.
 */
import type { Component } from 'svelte'
import type { Track } from '../api'
import type { MenuItem } from '../stores/ui.svelte'
import type { PluginCommand, PluginTrackMenuItem } from './types'
import { matchHotkey, type Hotkey } from '../util/hotkey'

let uidSeq = 0
export const nextUid = () => ++uidSeq

interface Base { uid: number; pluginId: string; pluginName: string }
export interface CommandEntry extends Base { cmd: PluginCommand }
export interface ShortcutEntry extends Base { keys: string; hk: Hotkey | null; label?: string; allowInInputs: boolean; run: (e: KeyboardEvent) => void }
export interface MenuEntry extends Base { item: PluginTrackMenuItem }
export interface ComponentEntry extends Base {
  component: Component<any>
  /** Props passed to the component: { api, settings, ...registeredProps }. */
  props: Record<string, unknown>
  side?: 'left' | 'right'
  order: number
}
export interface WidgetEntry extends ComponentEntry { id: string; title: string }

type ErrorSink = (pluginId: string, where: string, e: unknown) => void

class Slots {
  commands = $state<CommandEntry[]>([])
  shortcuts = $state<ShortcutEntry[]>([])
  menuItems = $state<MenuEntry[]>([])
  playerBar = $state<ComponentEntry[]>([])
  homeWidgets = $state<WidgetEntry[]>([])
  overlays = $state<ComponentEntry[]>([])
  settingsSections = $state<ComponentEntry[]>([])
  onError: ErrorSink = (id, where, e) => console.error(`[plugin ${id}] ${where}`, e)

  /** Run plugin code, routing sync throws and async rejections to the host. */
  safe(pluginId: string, where: string, fn: () => unknown) {
    try {
      const r = fn()
      if (r && typeof (r as Promise<unknown>).then === 'function') (r as Promise<unknown>).catch((e) => this.onError(pluginId, where, e))
    } catch (e) { this.onError(pluginId, where, e) }
  }

  /** Context-menu items contributed by plugins for these tracks. */
  trackMenuItems(tracks: Track[]): MenuItem[] {
    const out: MenuItem[] = []
    for (const m of this.menuItems) {
      let show = true
      try { show = m.item.when ? !!m.item.when(tracks) : true } catch (e) { this.onError(m.pluginId, 'menu when()', e); show = false }
      if (!show) continue
      let label = ''
      try { label = typeof m.item.label === 'function' ? m.item.label(tracks) : m.item.label } catch (e) { this.onError(m.pluginId, 'menu label()', e); continue }
      out.push({ label, icon: m.item.icon, danger: m.item.danger, action: () => this.safe(m.pluginId, 'menu action', () => m.item.action(tracks)) })
    }
    return out
  }

  /** Try plugin shortcuts for a keydown. Returns true when one handled it. */
  handleKey(e: KeyboardEvent, typing: boolean): boolean {
    for (const s of this.shortcuts) {
      if (typing && !s.allowInInputs) continue
      if (s.hk && matchHotkey(e, s.hk)) {
        e.preventDefault()
        this.safe(s.pluginId, 'shortcut', () => s.run(e))
        return true
      }
    }
    return false
  }

  /** Remove everything a plugin registered. */
  clear(pluginId: string) {
    const f = <T extends Base>(l: T[]) => (l.some((x) => x.pluginId === pluginId) ? l.filter((x) => x.pluginId !== pluginId) : l)
    this.commands = f(this.commands)
    this.shortcuts = f(this.shortcuts)
    this.menuItems = f(this.menuItems)
    this.playerBar = f(this.playerBar)
    this.homeWidgets = f(this.homeWidgets)
    this.overlays = f(this.overlays)
    this.settingsSections = f(this.settingsSections)
  }
}
export const slots = new Slots()
