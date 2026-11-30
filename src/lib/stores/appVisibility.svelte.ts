import { isTauri } from '../api'

/**
 * Whether the app is actually on screen: document not hidden AND window not minimised AND window
 * visible (not tray-hidden). WebView2 keeps `document.visibilityState === 'visible'` when the
 * window is minimised, so the native window state is polled (debounced) on window events.
 * While hidden, `<html data-app-hidden>` pauses every CSS animation (see app.css).
 */
class AppVisibility {
  visible = $state(true)
  private docVisible = true
  private winVisible = true
  private timer: ReturnType<typeof setTimeout> | null = null
  private started = false
  private subs = new Set<(v: boolean) => void>()

  /** Non-reactive subscription (for rAF loops and intervals). Returns an unsubscribe function. */
  subscribe(fn: (v: boolean) => void) { this.subs.add(fn); return () => { this.subs.delete(fn) } }

  private apply() {
    const v = this.docVisible && this.winVisible
    if (v === this.visible) return
    this.visible = v
    if (v) this.flush()
    if (v) delete document.documentElement.dataset.appHidden
    else document.documentElement.dataset.appHidden = '1'
    for (const fn of this.subs) { try { fn(v) } catch { /* ignore */ } }
  }

  // While hidden, requestAnimationFrame callbacks are parked (every rAF loop in the app goes quiet)
  // and replayed on the next real frame after the window becomes visible again.
  private parked = new Map<number, FrameRequestCallback>()
  private nextId = -1
  private flush() {
    if (!this.parked.size) return
    const cbs = [...this.parked.values()]
    this.parked.clear()
    requestAnimationFrame((t) => { for (const cb of cbs) { try { cb(t) } catch (e) { console.error(e) } } })
  }
  private patchRaf() {
    const raw = window.requestAnimationFrame.bind(window)
    const rawCancel = window.cancelAnimationFrame.bind(window)
    window.requestAnimationFrame = (cb: FrameRequestCallback) => {
      if (this.visible) return raw(cb)
      const id = this.nextId--
      this.parked.set(id, cb)
      return id
    }
    window.cancelAnimationFrame = (id: number) => { if (id < 0) this.parked.delete(id); else rawCancel(id) }
  }

  start() {
    if (this.started || typeof document === 'undefined') return
    this.started = true
    this.patchRaf()
    const doc = () => { this.docVisible = !document.hidden; this.apply() }
    document.addEventListener('visibilitychange', doc)
    doc()
    if (!isTauri) return
    void import('@tauri-apps/api/window').then(async ({ getCurrentWindow }) => {
      const w = getCurrentWindow()
      const query = async () => {
        try {
          const [min, vis] = await Promise.all([w.isMinimized(), w.isVisible()])
          this.winVisible = !min && vis
          this.apply()
        } catch { /* keep last known */ }
      }
      const poke = () => { if (this.timer) clearTimeout(this.timer); this.timer = setTimeout(() => { this.timer = null; void query() }, 150) }
      await Promise.all([w.onResized(poke), w.onFocusChanged(poke), w.onMoved(poke)])
      void query()
    }).catch(() => { /* no window api */ })
  }
}
export const appVisibility = new AppVisibility()
