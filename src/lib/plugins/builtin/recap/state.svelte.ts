import type { StatsRange } from '../../../api'

import { rollingPeriod, type Period } from './periods'

export type RecapRange = StatsRange

/** Shared between the home widget, the year-end card, the command palette and the full-screen story overlay. */
export const recapUi = $state<{ open: boolean; period: Period }>({ open: false, period: rollingPeriod('month') })

export function openRecap(period: Period) {
  recapUi.period = period
  recapUi.open = true
}

export const RANGE_LABEL: Record<RecapRange, string> = {
  week: 'Your week',
  month: 'Your month',
  year: 'Your year',
  allTime: 'All time',
}

export function hourLabel(h: number): string {
  const ap = h < 12 ? 'AM' : 'PM'
  const hh = h % 12 === 0 ? 12 : h % 12
  return `${hh} ${ap}`
}

export const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'] as const

export function persona(hour: number): { name: string; blurb: string } {
  if (hour < 5) return { name: 'Night owl', blurb: 'The best songs show up after midnight.' }
  if (hour < 11) return { name: 'Early bird', blurb: 'You start the day with a soundtrack.' }
  if (hour < 17) return { name: 'Daytime listener', blurb: 'Music keeps you company through the day.' }
  if (hour < 22) return { name: 'Evening ritualist', blurb: 'Winding down means turning it up.' }
  return { name: 'Late-night listener', blurb: 'The night is for headphones.' }
}

export function argMax(a: readonly number[]): number {
  let b = 0
  for (let i = 1; i < a.length; i++) if (a[i] > a[b]) b = i
  return b
}
