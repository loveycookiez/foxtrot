/**
 * Timed-lyrics helper shared by the vinyl, cinema and karaoke fullscreen styles.
 * Not a style itself: the registry only globs `styles/*.svelte`.
 *
 *   const lyr = useLyricSync(fs, { smooth: true })   // call during component init
 *   lyr.active, lyr.line, lyr.sweep (0..1), lyr.untilNext (ms), lyr.status
 *
 * It makes sure the current track's lyrics are loaded (shared lyrics store), finds the active
 * line, and estimates how long each line is sung so a highlight can sweep across it. With
 * `smooth`, a rAF clock extrapolates the 100 ms position ticks so sweeps move at 60 fps.
 */
import { untrack } from 'svelte'
import { lyricsStore as ls } from '../../../stores/lyrics.svelte'
import type { FsProps } from '../../types'

export interface TimedLine {
  i: number
  text: string
  /** Line start (ms, lyrics time base, before the offset). */
  start: number
  /** Estimated end of the sung part (ms). */
  end: number
  /** Start of the next line, or Infinity for the last one. */
  next: number
}

export type LyricStatus = 'idle' | 'loading' | 'synced' | 'plain' | 'instrumental' | 'none'

/** Rough sung length of a line: long gaps are treated as an interlude after the line. */
function sungMs(text: string, gap: number): number {
  const chars = text.replace(/\s+/g, ' ').trim().length
  const est = 900 + chars * 140
  if (!Number.isFinite(gap)) return est
  return gap > est * 1.7 ? est : Math.max(300, gap * 0.92)
}

export function useLyricSync(fs: FsProps, opts: { smooth?: boolean } = {}) {
  // Load lyrics for the current track (the store dedupes by id).
  $effect(() => {
    const id = fs.track?.id ?? null
    untrack(() => ls.ensure(id))
  })

  // --- clock
  let now = $state(untrack(() => fs.position))
  if (opts.smooth) {
    let basePos = 0
    let baseAt = 0
    $effect(() => {
      const pos = fs.position
      basePos = pos
      baseAt = performance.now()
      // jumps (seek, track change) apply at once; small backwards corrections are absorbed
      untrack(() => { if (!fs.playing || Math.abs(pos - now) > 300 || pos > now) now = pos })
    })
    $effect(() => {
      if (!fs.playing || fs.reducedMotion) return
      let raf = 0
      const tick = () => {
        const v = basePos + Math.min(performance.now() - baseAt, 250)
        if (v > now) now = v
        raf = requestAnimationFrame(tick)
      }
      raf = requestAnimationFrame(tick)
      return () => cancelAnimationFrame(raf)
    })
  }
  const clock = $derived(opts.smooth && !fs.reducedMotion ? now : fs.position)

  // --- data
  const data = $derived(fs.track && ls.forId === fs.track.id ? ls.data : null)
  const offset = $derived(data?.offsetMs ?? 0)
  const lines = $derived.by<TimedLine[] | null>(() => {
    const raw = data?.synced
    if (!raw || raw.length === 0) return null
    // the binary search below needs ascending times
    const src = raw.every((x, k) => k === 0 || raw[k - 1].timeMs <= x.timeMs) ? raw : [...raw].sort((x, y) => x.timeMs - y.timeMs)
    return src.map((l, i) => {
      const next = i + 1 < src.length ? src[i + 1].timeMs : Infinity
      return { i, text: l.text.trim(), start: l.timeMs, end: l.timeMs + sungMs(l.text, next - l.timeMs), next }
    })
  })
  const status = $derived.by<LyricStatus>(() => {
    if (!fs.track) return 'idle'
    if (!data) return ls.loading || ls.forId !== fs.track.id ? 'loading' : 'none'
    if (data.instrumental) return 'instrumental'
    if (lines) return 'synced'
    if (data.plain?.trim()) return 'plain'
    return 'none'
  })

  const t = $derived(clock - offset)
  const active = $derived.by(() => {
    if (!lines) return -1
    let lo = 0, hi = lines.length - 1, ans = -1
    while (lo <= hi) {
      const m = (lo + hi) >> 1
      if (lines[m].start <= t) { ans = m; lo = m + 1 } else hi = m - 1
    }
    return ans
  })
  const line = $derived(lines && active >= 0 ? lines[active] : null)
  const sweep = $derived(line ? Math.min(1, Math.max(0, (t - line.start) / (line.end - line.start))) : 0)
  const upcoming = $derived(lines ? (lines[active + 1] ?? null) : null)
  const untilNext = $derived(upcoming ? upcoming.start - t : Infinity)

  return {
    get status() { return status },
    get lines() { return lines },
    get plain() { return data?.plain ?? null },
    /** Lyrics time (position minus the user's offset), smoothed if requested. */
    get t() { return t },
    get active() { return active },
    get line() { return line },
    /** 0..1 progress of the highlight across the active line. */
    get sweep() { return sweep },
    /** The active line has been sung and the next one is still a while away. */
    get resting() { return !!line && t > line.end },
    get upcoming() { return upcoming },
    get untilNext() { return untilNext },
    seekTo(l: TimedLine) { return l.start + offset },
  }
}

export type LyricSync = ReturnType<typeof useLyricSync>
