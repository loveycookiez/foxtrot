import { describe, expect, it } from 'vitest'
import { allTimePeriod, busiestMonth, choices, monthPeriod, oneSentence, pctChange, rollingPeriod, yearEndYear, yearPeriod } from './periods'

const d = (s: string) => { const [y, m, day] = s.split('-').map(Number); return new Date(y, m - 1, day) }

describe('yearEndYear', () => {
  it('is the current year in December and the year just ended in the first week of January', () => {
    expect(yearEndYear(d('2026-12-01'))).toBe(2026)
    expect(yearEndYear(d('2026-12-31'))).toBe(2026)
    expect(yearEndYear(d('2027-01-01'))).toBe(2026)
    expect(yearEndYear(d('2027-01-07'))).toBe(2026)
    expect(yearEndYear(d('2027-01-08'))).toBeNull()
    expect(yearEndYear(d('2026-11-30'))).toBeNull()
    expect(yearEndYear(d('2026-06-15'))).toBeNull()
  })
})

describe('periods', () => {
  it('builds a finished year with a full previous year', () => {
    const p = yearPeriod(2025, d('2026-12-21'))
    expect([p.from, p.to]).toEqual(['2025-01-01', '2025-12-31'])
    expect(p.prev).toEqual({ from: '2024-01-01', to: '2024-12-31' })
    expect(p.title).toBe('Your 2025 in music')
  })
  it('compares the current year with the same stretch of the year before', () => {
    const p = yearPeriod(2026, d('2026-12-21'))
    expect(p.to).toBe('2026-12-21')
    expect(p.prev).toEqual({ from: '2025-01-01', to: '2025-12-21' })
    // 29 February does not exist in the previous year
    expect(yearPeriod(2024, d('2024-02-29')).prev?.to).toBe('2023-02-28')
  })
  it('builds months, including the current one', () => {
    const past = monthPeriod(2026, 2, d('2026-12-21'))
    expect([past.from, past.to]).toEqual(['2026-03-01', '2026-03-31'])
    expect(past.prev).toEqual({ from: '2026-02-01', to: '2026-02-28' })
    const now = monthPeriod(2026, 11, d('2026-12-21'))
    expect([now.from, now.to]).toEqual(['2026-12-01', '2026-12-21'])
    expect(now.prev).toEqual({ from: '2026-11-01', to: '2026-11-21' })
    // January looks back to the previous December; March 31 clamps to the end of February
    expect(monthPeriod(2027, 0, d('2027-03-01')).prev).toEqual({ from: '2026-12-01', to: '2026-12-31' })
    expect(monthPeriod(2026, 2, d('2026-03-31')).prev).toEqual({ from: '2026-02-01', to: '2026-02-28' })
  })
  it('builds rolling windows with an equally long previous window', () => {
    const w = rollingPeriod('week', d('2026-12-21'))
    expect(w.prev).toEqual({ from: '2026-12-08', to: '2026-12-14' })
    expect(rollingPeriod('month', d('2026-12-21')).prev).toEqual({ from: '2026-10-23', to: '2026-11-21' })
    expect(allTimePeriod().prev).toBeNull()
    expect(allTimePeriod().from).toBeUndefined()
  })
  it('lists months and years with plays, newest first, always offering now', () => {
    const c = choices([
      { month: '2025-11', listenedMs: 5, plays: 1 },
      { month: '2026-02', listenedMs: 5, plays: 1 },
      { month: '2026-03', listenedMs: 0, plays: 0 },
    ], d('2026-12-21'))
    expect(c.months.map((m) => m.id)).toEqual(['month-2026-12', 'month-2026-02', 'month-2025-11'])
    expect(c.years.map((y) => y.label)).toEqual(['2026', '2025'])
    expect(choices([], d('2026-12-21')).months).toHaveLength(1)
  })
})

describe('busiestMonth / pctChange', () => {
  const months = [
    { month: '2025-12', listenedMs: 900, plays: 9 },
    { month: '2026-01', listenedMs: 100, plays: 1 },
    { month: '2026-04', listenedMs: 500, plays: 5 },
    { month: '2026-09', listenedMs: 300, plays: 3 },
  ]
  it('only looks inside the period', () => {
    expect(busiestMonth(months, { from: '2026-01-01', to: '2026-12-31' })?.name).toBe('April')
    expect(busiestMonth(months, {})?.name).toBe('December')
    expect(busiestMonth(months, { from: '2030-01-01', to: '2030-12-31' })).toBeNull()
    expect(busiestMonth([], {})).toBeNull()
  })
  it('computes a change', () => {
    expect(pctChange(150, 100)).toBe(50)
    expect(pctChange(50, 100)).toBe(-50)
    expect(pctChange(50, 0)).toBeNull()
  })
})

describe('oneSentence', () => {
  const base = { noun: '2026', minutes: 6420, topArtist: 'Lumen Drift', topGenre: 'Indie', topTrack: 'Paper Moons', personaName: 'Night owl', busiest: 'March', change: 18, discovered: 40, hasEarlierHistory: true, isYear: true }
  it('uses every part when there is data', () => {
    expect(oneSentence(base)).toBe('2026 was an Indie-leaning year of 6,420 minutes, mostly after midnight, with Lumen Drift on repeat and a peak in March, plus 18% more listening than before and 40 songs new to you.')
  })
  it('copes with a bare minimum', () => {
    const s = oneSentence({ ...base, topArtist: null, topGenre: null, busiest: null, change: null, discovered: 0, minutes: 1, personaName: '?' })
    expect(s).toBe('2026 was a year of 1 minute.')
  })
  it('reads naturally for rolling windows and all time', () => {
    expect(oneSentence({ ...base, isYear: false, noun: 'the last 30 days', change: null, discovered: 0 })).toBe('In the last 30 days, you spent 6,420 minutes with your music, leaning Indie, mostly after midnight, with Lumen Drift on repeat and a peak in March.')
    expect(oneSentence({ ...base, isYear: false, noun: 'all time', topGenre: null, busiest: null, topArtist: null, change: null, discovered: 0 })).toBe('Overall, you spent 6,420 minutes with your music, mostly after midnight.')
  })
  it('stays quiet about tiny changes and first-period discoveries', () => {
    const s = oneSentence({ ...base, change: 2, hasEarlierHistory: false })
    expect(s).not.toContain('%')
    expect(s).not.toContain('new to you')
  })
})
