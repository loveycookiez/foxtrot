import type { MonthStat, StatsRange } from '../../../api'

/** A span of time the recap can be about. `from`/`to` are inclusive local dates (YYYY-MM-DD). */
export interface Period {
  id: string
  kind: 'rolling' | 'month' | 'year' | 'all'
  /** The rolling window this falls back to when there are no explicit dates. */
  range: StatsRange
  from?: string
  to?: string
  /** The earlier span to compare with (same length), or null when there is none. */
  prev: { from: string; to: string } | null
  /** Short name for pickers and chips: "Last 30 days", "March 2026", "2026". */
  label: string
  /** Title slide / card heading: "Your 2026 in music". */
  title: string
  /** Fits in "across ...": "the last 30 days", "March 2026", "2026", "all time". */
  noun: string
  /** What the comparison is against: "2025", "February 2026", "the 30 days before". */
  prevNoun: string
  /** The dates a rolling window covers (so it can be compared). Explicit periods use `from`/`to`. */
  window?: { from: string; to: string }
  /** Calendar year for year periods. */
  year?: number
}

export const MONTH_NAMES = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'] as const

const pad = (n: number) => String(n).padStart(2, '0')
export const dayKey = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate())
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n)
const lastOfMonth = (y: number, m0: number) => new Date(y, m0 + 1, 0)

export function rollingPeriod(range: StatsRange, today = new Date()): Period {
  const t = midnight(today)
  const days = range === 'week' ? 7 : range === 'month' ? 30 : range === 'year' ? 365 : 0
  const base = { id: `rolling-${range}`, kind: 'rolling' as const, range }
  if (range === 'allTime') return { ...base, kind: 'all', id: 'all', prev: null, prevNoun: '', label: 'All time', title: 'All time in music', noun: 'all time' }
  const prev = { from: dayKey(addDays(t, -2 * days + 1)), to: dayKey(addDays(t, -days)) }
  const name = range === 'week' ? 'the last 7 days' : range === 'month' ? 'the last 30 days' : 'the last year'
  return {
    ...base, prev, noun: name, prevNoun: `the ${days} days before`, window: { from: dayKey(addDays(t, -days + 1)), to: dayKey(t) },
    label: range === 'week' ? 'Last 7 days' : range === 'month' ? 'Last 30 days' : 'Last 365 days',
    title: range === 'week' ? 'Your week in music' : range === 'month' ? 'Your month in music' : 'Your year in music',
  }
}

export function allTimePeriod(): Period {
  return rollingPeriod('allTime')
}

/** A calendar month (`m0` is 0-11). The current month runs to today and is compared with the same days of the month before. */
export function monthPeriod(y: number, m0: number, today = new Date()): Period {
  const t = midnight(today)
  const first = new Date(y, m0, 1)
  const end = lastOfMonth(y, m0)
  const current = t.getFullYear() === y && t.getMonth() === m0
  const to = current ? t : end
  const pm = new Date(y, m0 - 1, 1)
  const pEnd = current ? new Date(pm.getFullYear(), pm.getMonth(), Math.min(t.getDate(), lastOfMonth(pm.getFullYear(), pm.getMonth()).getDate())) : lastOfMonth(pm.getFullYear(), pm.getMonth())
  const nowYear = t.getFullYear()
  const name = y === nowYear ? MONTH_NAMES[m0] : `${MONTH_NAMES[m0]} ${y}`
  return {
    id: `month-${y}-${pad(m0 + 1)}`, kind: 'month', range: 'month', from: dayKey(first), to: dayKey(to),
    prev: { from: dayKey(pm), to: dayKey(pEnd) },
    prevNoun: current ? MONTH_NAMES[pm.getMonth()] : `${MONTH_NAMES[pm.getMonth()]} ${pm.getFullYear()}`,
    label: `${MONTH_NAMES[m0]} ${y}`, title: current ? 'Your month so far' : `Your ${name}`, noun: `${MONTH_NAMES[m0]} ${y}`,
  }
}

/** A calendar year. The current year runs to today and is compared with the same stretch of the year before. */
export function yearPeriod(y: number, today = new Date()): Period {
  const t = midnight(today)
  const current = t.getFullYear() === y
  const to = current ? t : new Date(y, 11, 31)
  const pTo = current ? new Date(y - 1, t.getMonth(), Math.min(t.getDate(), lastOfMonth(y - 1, t.getMonth()).getDate())) : new Date(y - 1, 11, 31)
  return {
    id: `year-${y}`, kind: 'year', range: 'year', from: `${y}-01-01`, to: dayKey(to), year: y,
    prev: { from: `${y - 1}-01-01`, to: dayKey(pTo) },
    prevNoun: String(y - 1), label: String(y), title: `Your ${y} in music`, noun: String(y),
  }
}

/**
 * The year the year-end card is about: this year during December, and the year just ended during
 * the first week of January. `null` the rest of the year.
 */
export function yearEndYear(today = new Date()): number | null {
  if (today.getMonth() === 11) return today.getFullYear()
  if (today.getMonth() === 0 && today.getDate() <= 7) return today.getFullYear() - 1
  return null
}

export interface PeriodChoices { months: Period[]; years: Period[] }

/** Months and years that have any plays, newest first (the current month and year are always offered). */
export function choices(months: readonly MonthStat[], today = new Date()): PeriodChoices {
  const t = midnight(today)
  const seen = new Set(months.filter((m) => m.plays > 0 || m.listenedMs > 0).map((m) => m.month))
  seen.add(`${t.getFullYear()}-${pad(t.getMonth() + 1)}`)
  const keys = [...seen].sort().reverse()
  const years = new Set<number>([t.getFullYear()])
  const ms: Period[] = []
  for (const k of keys) {
    const [y, m] = k.split('-').map(Number)
    if (!y || !m) continue
    years.add(y)
    ms.push(monthPeriod(y, m - 1, today))
  }
  return { months: ms, years: [...years].sort((a, b) => b - a).map((y) => yearPeriod(y, today)) }
}

/** The month with the most listening inside `p` (all months when it has no dates). */
export function busiestMonth(months: readonly MonthStat[], p: Pick<Period, 'from' | 'to'>): { name: string; month: number; year: number; listenedMs: number } | null {
  const lo = p.from?.slice(0, 7), hi = p.to?.slice(0, 7)
  let best: MonthStat | null = null
  for (const m of months) {
    if ((lo && m.month < lo) || (hi && m.month > hi)) continue
    if (!best || m.listenedMs > best.listenedMs) best = m
  }
  if (!best || best.listenedMs <= 0) return null
  const [year, mo] = best.month.split('-').map(Number)
  return { name: MONTH_NAMES[mo - 1], month: mo - 1, year, listenedMs: best.listenedMs }
}

/** Percentage change from `prev` to `cur`, rounded; null when there is nothing to compare with. */
export function pctChange(cur: number, prev: number): number | null {
  if (prev <= 0) return null
  return Math.round(((cur - prev) / prev) * 100)
}

export interface SentenceInput {
  /** "2026", "March 2026", "the last 30 days"... */
  noun: string
  minutes: number
  topArtist: string | null
  topGenre: string | null
  topTrack: string | null
  /** From `persona()`: 'Night owl' etc. */
  personaName: string
  busiest: string | null
  /** Change in minutes against the previous period, in percent. */
  change: number | null
  discovered: number
  hasEarlierHistory: boolean
  /** A calendar year: phrased as "2026 was a ... year". */
  isYear: boolean
}

const MOODS: Record<string, string> = {
  'Night owl': 'mostly after midnight',
  'Early bird': 'mostly in the mornings',
  'Daytime listener': 'mostly during the day',
  'Evening ritualist': 'mostly in the evenings',
  'Late-night listener': 'mostly late at night',
}

const num = (n: number) => n.toLocaleString('en-US')
const article = (w: string) => (/^[aeiou]/i.test(w) ? 'an' : 'a')

/**
 * "Your year in one sentence", built from the data with fixed templates (no generated text).
 * Always returns something readable, even for tiny libraries: every part is optional.
 */
export function oneSentence(i: SentenceInput): string {
  const when = MOODS[i.personaName]
  const minutes = `${num(i.minutes)} ${i.minutes === 1 ? 'minute' : 'minutes'}`
  let s: string
  if (i.isYear) {
    const flavour = i.topGenre ? `${i.topGenre}-leaning ` : ''
    s = `${i.noun} was ${article(flavour || 'year')} ${flavour}year of ${minutes}`
  } else {
    const lead = i.noun === 'all time' ? 'Overall' : `In ${i.noun}`
    s = `${lead}, you spent ${minutes} with your music${i.topGenre ? `, leaning ${i.topGenre}` : ''}`
  }
  if (when) s += `, ${when}`
  const bits: string[] = []
  if (i.topArtist) bits.push(`${i.topArtist} on repeat`)
  if (i.busiest) bits.push(`a peak in ${i.busiest}`)
  if (bits.length) s += `, with ${bits.join(' and ')}`
  const tail: string[] = []
  if (i.change !== null && Math.abs(i.change) >= 5) tail.push(i.change > 0 ? `${i.change}% more listening than before` : `a calmer ${Math.abs(i.change)}% less than before`)
  if (i.hasEarlierHistory && i.discovered >= 3) tail.push(`${num(i.discovered)} songs new to you`)
  if (tail.length) s += `, plus ${tail.join(' and ')}`
  return s + '.'
}
