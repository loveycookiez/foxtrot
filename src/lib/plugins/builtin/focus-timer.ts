import { Timer } from '@lucide/svelte'
import { definePlugin } from '../types'
import type { Disposer } from '../types'
import Chip from './focus-timer/Chip.svelte'
import { createTimer } from './focus-timer/timer.svelte'

let rebind: ((keys: string) => void) | null = null

export default definePlugin({
  id: 'focus-timer',
  name: 'Focus timer',
  description: 'A Pomodoro timer in the player bar. Work in focused rounds, and let the music pause itself on breaks and return when it is time to get back to it.',
  category: 'qol',
  icon: Timer,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'focusMin', label: 'Focus round', type: 'number', min: 1, max: 120, step: 1, unit: 'min', default: 25 },
    { key: 'shortMin', label: 'Short break', type: 'number', min: 1, max: 60, step: 1, unit: 'min', default: 5 },
    { key: 'longMin', label: 'Long break', type: 'number', min: 1, max: 90, step: 1, unit: 'min', default: 15 },
    { key: 'rounds', label: 'Rounds before a long break', type: 'number', min: 2, max: 10, step: 1, default: 4 },
    { key: 'pauseOnBreak', label: 'Pause the music during breaks', type: 'boolean', default: true },
    { key: 'resumeAfterBreak', label: 'Resume the music when the break ends', description: 'Only if the timer paused it.', type: 'boolean', default: true },
    { key: 'autoStart', label: 'Start the next phase automatically', type: 'boolean', default: true },
    { key: 'notify', label: 'Notify when a phase ends', type: 'boolean', default: true },
    { key: 'hotkey', label: 'Start / pause timer', type: 'hotkey', default: 'Ctrl+Alt+T' },
  ],
  // Settings are read live by the timer, so editing them never resets a running round.
  onSettingsChange(s) { rebind?.(s.hotkey) },
  setup(api, settings) {
    const timer = createTimer(api, settings)
    api.registerPlayerBarItem(Chip, { timer }, { side: 'right', order: 40 })
    api.every(250, () => timer.tick())

    api.registerCommand({ id: 'toggle', label: 'Focus timer: start / pause', icon: Timer, keywords: 'pomodoro work study', run: () => timer.toggle() })
    api.registerCommand({ id: 'skip', label: 'Focus timer: skip to next phase', keywords: 'pomodoro break', run: () => timer.skip() })
    api.registerCommand({ id: 'reset', label: 'Focus timer: reset', keywords: 'pomodoro stop', run: () => timer.reset() })
    let offKey: Disposer | null = null
    rebind = (keys: string) => {
      offKey?.()
      offKey = keys ? api.registerShortcut({ keys, label: 'Start / pause focus timer', run: () => timer.toggle() }) : null
    }
    rebind(settings.hotkey)
    return () => { rebind = null; timer.dispose() }
  },
})
