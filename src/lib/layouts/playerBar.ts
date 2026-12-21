/**
 * The right-hand group of the player bar as an ordered, user-editable list (`LayoutData.playerBarButtons`).
 * Built-in buttons have fixed ids; plugin chips use `plugin:<pluginId>` (one entry for all of a plugin's
 * player bar items). Play/pause, previous, next and the seek bar are not in the list: they can't be hidden.
 * Pure helpers, no Svelte imports, so they are unit-testable.
 */
export interface PlayerBarButton { id: string; visible: boolean }

export const PLAYER_BAR_META: Record<string, string> = {
  sleep: 'Sleep timer',
  lyrics: 'Lyrics',
  queue: 'Queue',
  mini: 'Mini player',
  fullscreen: 'Fullscreen',
  volume: 'Volume',
}

export const pluginBarId = (pluginId: string) => `plugin:${pluginId}`
export const isPluginBarId = (id: string) => id.startsWith('plugin:')

export function defaultPlayerBarButtons(): PlayerBarButton[] {
  return Object.keys(PLAYER_BAR_META).map((id) => ({ id, visible: true }))
}

/**
 * The list the bar renders: the stored list, minus plugin entries whose plugin has no player bar item
 * right now, with plugins that are not in the list yet put first (where plugin chips have always been).
 */
export function arrangeBar(stored: PlayerBarButton[], activePlugins: string[]): PlayerBarButton[] {
  const active = new Set(activePlugins.map(pluginBarId))
  const kept = stored.filter((b) => !isPluginBarId(b.id) || active.has(b.id))
  const known = new Set(kept.map((b) => b.id))
  const fresh = [...active].filter((id) => !known.has(id)).map((id) => ({ id, visible: true }))
  return [...fresh, ...kept]
}

/** Whether a plugin's player bar items are shown (true unless the user hid them). */
export function pluginBarVisible(stored: PlayerBarButton[], pluginId: string): boolean {
  return stored.find((b) => b.id === pluginBarId(pluginId))?.visible ?? true
}

/** Move `from` to the place of `to` in the arranged list, returning a list to store. */
export function moveBarButton(arranged: PlayerBarButton[], from: string, to: string): PlayerBarButton[] {
  const out = [...arranged]
  const a = out.findIndex((b) => b.id === from)
  const b = out.findIndex((x) => x.id === to)
  if (a < 0 || b < 0 || a === b) return arranged
  const [it] = out.splice(a, 1)
  out.splice(b, 0, it)
  return out
}

/**
 * Store an edited arranged list without losing entries for plugins that are off right now:
 * those keep their place relative to the entry that preceded them in the old stored list.
 */
export function mergeBarEdit(stored: PlayerBarButton[], edited: PlayerBarButton[]): PlayerBarButton[] {
  const out = [...edited]
  const have = new Set(out.map((b) => b.id))
  stored.forEach((b, i) => {
    if (have.has(b.id)) return
    const prev = stored.slice(0, i).reverse().find((x) => have.has(x.id))
    const at = prev ? out.findIndex((x) => x.id === prev.id) + 1 : 0
    out.splice(at, 0, b)
    have.add(b.id)
  })
  return out
}
