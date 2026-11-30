import type { PluginApi } from '../../types'

export interface GoalSettings {
  readonly goalMin: number
  readonly placement: string
  readonly confetti: boolean
  readonly celebrate: boolean
}

export interface Badge { days: number; label: string }
export const BADGES: readonly Badge[] = [
  { days: 1, label: 'First goal' },
  { days: 3, label: 'On a roll' },
  { days: 7, label: 'Week streak' },
  { days: 14, label: 'Fortnight' },
  { days: 30, label: 'Month of music' },
]

export const dayKey = (d = new Date()) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

/**
 * Tracks today's listening, the current goal streak and the earned badges.
 * Today's time = what the backend has recorded + what we saw playing since the last refresh,
 * kept monotonic per day so the ring never jumps backwards when a play gets committed.
 */
export function createGoals(api: PluginApi, s: GoalSettings) {
  let todayMs = $state(0)
  let streak = $state(0)
  let burst = $state(0) // bumps on every celebration; the confetti overlay reacts to it
  let burstLabel = $state('')
  let earned = $state<Record<string, string>>(api.storage.get('badges', {}))
  let hitDay = api.storage.get<string>('hitDay', '')
  let day = dayKey()
  let byDay = new Map<string, number>()
  let loaded = $state(false)
  let busy = false

  const goalMs = () => Math.max(1, s.goalMin) * 60000

  function computeStreak() {
    const g = goalMs()
    let n = 0
    // Today only counts once it is met; otherwise the streak is still alive through yesterday.
    if (todayMs >= g) n++
    for (let i = 1; i < 400; i++) {
      const d = new Date()
      d.setHours(12, 0, 0, 0)
      d.setDate(d.getDate() - i)
      if ((byDay.get(dayKey(d)) ?? 0) >= g) n++
      else break
    }
    streak = n
  }

  function celebrate(label: string) {
    if (s.celebrate) api.toast.success(label)
    burstLabel = label
    if (s.confetti) burst += 1
  }

  function checkMilestones(silent = false) {
    if (!loaded) return
    const g = goalMs()
    if (todayMs >= g && hitDay !== day) {
      hitDay = day
      api.storage.set('hitDay', day)
      computeStreak()
      const next = { ...earned }
      let newBadge: Badge | null = null
      for (const b of BADGES) {
        if (streak >= b.days && !next[b.days]) { next[b.days] = day; newBadge = b }
      }
      if (newBadge) {
        earned = next
        api.storage.set('badges', next)
        if (!silent) celebrate(`Badge unlocked: ${newBadge.label} (${newBadge.days}-day streak)`)
      } else if (!silent) {
        celebrate(`Daily goal reached: ${s.goalMin} minutes of music`)
      }
    }
  }

  async function refresh() {
    if (busy || api.signal.aborted) return
    busy = true
    try {
      // The long range only on the first load (and after midnight); later refreshes just merge the recent days.
      const o = await api.invoke.stats.overview(loaded ? 'week' : 'year')
      if (api.signal.aborted) return
      const map = loaded ? new Map(byDay) : new Map<string, number>()
      for (const d of o.byDay) map.set(d.date, d.listenedMs)
      byDay = map
      const k = dayKey()
      if (k !== day) { day = k; todayMs = 0 }
      const rec = map.get(k) ?? 0
      todayMs = Math.max(todayMs, rec) // our own live count may run ahead of what is committed
      const first = !loaded
      loaded = true
      computeStreak()
      checkMilestones(first) // already met when the plugin starts: record it, do not celebrate
    } catch (e) {
      api.log('stats refresh failed', e)
    } finally {
      busy = false
    }
  }

  return {
    get todayMs() { return todayMs },
    get goalMs() { return goalMs() },
    get progress() { return Math.min(1, todayMs / goalMs()) },
    get met() { return todayMs >= goalMs() },
    get streak() { return streak },
    get earned() { return earned },
    get burst() { return burst },
    get burstLabel() { return burstLabel },
    get loaded() { return loaded },
    refresh,
    /** Called once a second. */
    tick() {
      const k = dayKey()
      if (k !== day) { day = k; todayMs = 0; loaded = false; void refresh(); return }
      if (!api.player.playing) return
      todayMs += 1000
      checkMilestones()
    },
    /** Fire the celebration without touching any progress (command palette preview). */
    preview() { celebrate('Goal celebration preview') },
  }
}
