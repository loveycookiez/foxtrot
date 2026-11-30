import type { PluginApi } from '../../types'

export type Phase = 'focus' | 'short' | 'long'

export interface TimerSettings {
  readonly focusMin: number
  readonly shortMin: number
  readonly longMin: number
  readonly rounds: number
  readonly pauseOnBreak: boolean
  readonly resumeAfterBreak: boolean
  readonly autoStart: boolean
  readonly notify: boolean
}

const dayKey = () => {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

/**
 * Pomodoro state machine. Time is wall-clock based (`endsAt`), so a throttled or sleeping window
 * can never drift: tick() just compares against Date.now().
 */
export function createTimer(api: PluginApi, s: TimerSettings) {
  let phase = $state<Phase>('focus')
  let running = $state(false)
  let started = $state(false) // false until the user begins a session
  let round = $state(1) // 1-based focus round within the cycle
  let endsAt = 0
  let leftMs = $state(0) // remaining while paused or idle
  let now = $state(Date.now())
  let weHaltedMusic = false

  const saved = api.storage.get<{ day: string; n: number }>('done', { day: dayKey(), n: 0 })
  let doneToday = $state(saved.day === dayKey() ? saved.n : 0)

  const lenMs = (p: Phase) => Math.max(1, p === 'focus' ? s.focusMin : p === 'short' ? s.shortMin : s.longMin) * 60000
  leftMs = lenMs('focus')

  // While idle, follow settings edits so the chip shows the new length.
  const remaining = $derived(running ? Math.max(0, endsAt - now) : started ? leftMs : lenMs(phase))

  function enter(p: Phase, go: boolean) {
    phase = p
    leftMs = lenMs(p)
    if (go) {
      endsAt = Date.now() + leftMs
      now = Date.now()
      running = true
    } else running = false
  }

  function advance(credit: boolean) {
    const wasFocus = phase === 'focus'
    if (wasFocus && credit) {
      doneToday += 1
      api.storage.set('done', { day: dayKey(), n: doneToday })
    }
    let next: Phase
    if (wasFocus) {
      next = round >= s.rounds ? 'long' : 'short'
    } else {
      round = phase === 'long' ? 1 : round + 1
      next = 'focus'
    }
    enter(next, s.autoStart)

    if (credit && s.notify) {
      const msg = next === 'focus' ? 'Break is over. Time to focus.' : next === 'long' ? 'Long break. You earned it.' : 'Short break. Stretch for a moment.'
      void api.notify('Focus timer', msg).catch(() => api.toast.info(msg))
    }
    if (next !== 'focus' && s.autoStart && s.pauseOnBreak && api.player.playing) {
      weHaltedMusic = true
      void api.player.pause()
    } else if (next === 'focus' && weHaltedMusic) {
      weHaltedMusic = false
      if (s.resumeAfterBreak && s.autoStart && !api.player.playing && api.player.current) void api.player.play()
    }
  }

  return {
    get phase() { return phase },
    get running() { return running },
    get started() { return started },
    get round() { return round },
    get rounds() { return s.rounds },
    get remaining() { return remaining },
    get progress() { return 1 - Math.min(1, remaining / lenMs(phase)) },
    get doneToday() { return doneToday },
    tick() {
      if (!running) return
      now = Date.now()
      if (now >= endsAt) advance(true)
    },
    toggle() {
      if (running) {
        leftMs = Math.max(0, endsAt - Date.now())
        running = false
        return
      }
      if (!started) { started = true; leftMs = lenMs(phase) }
      if (leftMs <= 0) leftMs = lenMs(phase)
      endsAt = Date.now() + leftMs
      now = Date.now()
      running = true
    },
    /** Skipping a focus round does not count it as completed. */
    skip() {
      started = true
      advance(false)
    },
    reset() {
      running = false
      started = false
      round = 1
      phase = 'focus'
      weHaltedMusic = false
      leftMs = lenMs('focus')
    },
    dispose() { running = false },
  }
}
