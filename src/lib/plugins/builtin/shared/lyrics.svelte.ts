import type { LyricLine } from '../../../api'
import type { PluginApi } from '../../types'

/** True when the user asked the OS for less motion. Safe outside the browser. */
export function prefersReducedMotion(): boolean {
  try { return !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches } catch { return false }
}

/**
 * Reactive "current synced lyric line" for the playing track. Call during component init (it
 * uses $effect). Works in the main window and in overlay windows.
 */
export function createLyricsTracker(api: PluginApi) {
  let lines = $state.raw<LyricLine[] | null>(null)
  let offset = $state(0)
  let loading = $state(false)

  $effect(() => {
    const id = api.player.current?.id ?? null
    lines = null
    offset = 0
    loading = false
    if (id === null) return
    let stale = false
    loading = true
    api.invoke.lyrics.get(id).then(
      (l) => {
        if (stale) return
        lines = l && !l.instrumental && l.synced && l.synced.length ? l.synced : null
        offset = l?.offsetMs ?? 0
        loading = false
      },
      () => { if (!stale) { lines = null; loading = false } },
    )
    return () => { stale = true }
  })

  const index = $derived.by(() => {
    const ls = lines
    if (!ls || !ls.length) return -1
    const t = api.player.position - offset
    let lo = 0
    let hi = ls.length - 1
    let ans = -1
    while (lo <= hi) {
      const mid = (lo + hi) >> 1
      if (ls[mid].timeMs <= t) { ans = mid; lo = mid + 1 } else hi = mid - 1
    }
    return ans
  })

  return {
    get has() { return !!lines },
    get loading() { return loading },
    get index() { return index },
    get current() { return index >= 0 && lines ? lines[index].text : '' },
    get next() { return lines && index + 1 < lines.length ? lines[index + 1].text : '' },
  }
}
