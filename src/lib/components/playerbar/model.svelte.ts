/**
 * Logic shared by every player bar (the default one and the skins' bars): narrow-window tiers, plugin
 * slots, the user's right-hand button order, the sleep timer menu and the plugin-chip fitter.
 * A skin's bar brings its own markup and style and reuses these pieces.
 */
import { layout } from '../../stores/layout.svelte'
import { playerStore as p } from '../../stores/player.svelte'
import { ui, type MenuItem } from '../../stores/ui.svelte'
import { slots } from '../../plugins/slots.svelte'
import { arrangeBar, pluginBarVisible } from '../../layouts/playerBar'

export function wheel(e: WheelEvent) {
  e.preventDefault()
  void p.setVolume(p.s.volume + (e.deltaY < 0 ? 0.05 : -0.05))
}

export function sleepMenu(e: MouseEvent) {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
  const items: MenuItem[] = [
    ...[15, 30, 45, 60, 90].map((m) => ({ label: `${m} minutes`, action: () => void p.setSleep(m, false) })),
    { label: 'End of this track', action: () => void p.setSleep(null, true) },
    { sep: true },
    { label: 'Off', action: () => void p.setSleep(null, false), disabled: !p.s.sleepTimerMs && !p.s.sleepAtEndOfTrack },
  ]
  ui.openMenuAt(r.left - 60, r.top - items.length * 34 - 10, items)
}

/**
 * Plugin chips must never collide with the built-in controls. When a group (left: cover/title,
 * right: transport buttons) runs out of room, hide plugin items one by one, last in order first,
 * until it fits again. Re-runs on resize and whenever the plugin content changes.
 */
export function fitSlot(node: HTMLElement, side: 'left' | 'right') {
  const MIN_TITLE = 130
  let raf = 0
  function fits(): boolean {
    const g = node.getBoundingClientRect()
    if (side === 'left') {
      const meta = node.querySelector<HTMLElement>('.meta')
      if (meta && meta.getBoundingClientRect().width < MIN_TITLE) return false
    }
    for (const c of Array.from(node.children)) {
      const r = c.getBoundingClientRect()
      if (r.width && (r.left < g.left - 1 || r.right > g.right + 1)) return false
    }
    return true
  }
  function run() {
    raf = 0
    const kids = Array.from(node.querySelectorAll<HTMLElement>(':scope > .slot > *'))
    if (!kids.length) return
    for (const k of kids) k.style.removeProperty('display')
    for (let i = kids.length - 1; i >= 0 && !fits(); i--) kids[i].style.setProperty('display', 'none', 'important')
  }
  const queue = () => { if (!raf) raf = requestAnimationFrame(run) }
  const ro = new ResizeObserver(queue)
  ro.observe(node)
  const mo = new MutationObserver(queue)
  mo.observe(node, { childList: true, subtree: true })
  queue()
  return { destroy() { ro.disconnect(); mo.disconnect(); if (raf) cancelAnimationFrame(raf) } }
}

/**
 * Reactive state of one bar. Bind the bar's width (`bind:clientWidth={m.width}`) and put
 * `m.tier` ("nw1 nw2 ...") on the bar element: the shared narrow-window rules hang off those classes.
 */
export class BarModel {
  width = $state(1200)
  get tier() {
    const w = this.width
    return w <= 300 ? 'nw1 nw2 nw3 nw4 nw5' : w <= 560 ? 'nw1 nw2 nw3 nw4' : w <= 720 ? 'nw1 nw2 nw3' : w <= 900 ? 'nw1 nw2' : w <= 1040 ? 'nw1' : ''
  }
  get variant() { return layout.d.playerBarVariant }
  get compact() { return layout.d.playerBarVariant === 'compact' }
  get sleepActive() { return !!p.s.sleepTimerMs || p.s.sleepAtEndOfTrack }
  get leftItems() { return slots.playerBar.filter((x) => x.side === 'left' && pluginBarVisible(layout.d.playerBarButtons, x.pluginId)) }
  get rightItems() { return slots.playerBar.filter((x) => x.side !== 'left') }
  /** Right-hand group in the user's order (Settings > Layout). Hiding by choice happens here; hiding for
      narrow widths stays in CSS (the nw tiers) and in fitSlot. */
  get bar() { return arrangeBar(layout.d.playerBarButtons, [...new Set(this.rightItems.map((x) => x.pluginId))]) }
}
