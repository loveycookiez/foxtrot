import { Moon } from '@lucide/svelte'
import { definePlugin } from '../types'

/** "22:30" -> minutes since midnight, or null. */
function parseTime(s: string): number | null {
  const m = /^\s*(\d{1,2})(?::(\d{2}))?\s*$/.exec(s ?? '')
  if (!m) return null
  const h = +m[1], min = +(m[2] ?? 0)
  if (h > 23 || min > 59) return null
  return h * 60 + min
}

export default definePlugin({
  id: 'quiet-hours',
  name: 'Quiet hours',
  description: 'Caps the volume at night (or any hours you pick), optionally easing it down gradually.',
  category: 'qol',
  icon: Moon,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'start', label: 'Starts at', description: '24-hour time, e.g. 22:30', type: 'string', placeholder: '22:00', default: '22:00' },
    { key: 'end', label: 'Ends at', description: 'May be after midnight, e.g. 07:00', type: 'string', placeholder: '07:00', default: '07:00' },
    { key: 'maxVolume', label: 'Maximum volume', type: 'number', min: 0, max: 100, step: 5, unit: '%', default: 30 },
    { key: 'gradual', label: 'Lower gradually', description: 'Ease from the current volume to the cap instead of dropping at once.', type: 'boolean', default: true },
    { key: 'rampMinutes', label: 'Easing takes', type: 'number', min: 1, max: 120, step: 1, unit: 'min', default: 30 },
    { key: 'enforce', label: 'Keep the cap even if I raise the volume', type: 'boolean', default: true },
    { key: 'restore', label: 'Restore the volume when quiet hours end', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    const SAVED = 'saved'
    let bypass = false // "off until tomorrow" for this session
    let wasIn = false
    let ramp0 = 1 // volume when the window began (ramp start)
    let lastSet: number | null = null
    let userOverride = false
    let announced = false

    /** Minutes into the window if now is inside it, else null. */
    const inWindow = (): number | null => {
      const a = parseTime(settings.start)
      const b = parseTime(settings.end)
      if (a === null || b === null || a === b) return null
      const d = new Date()
      const now = d.getHours() * 60 + d.getMinutes() + d.getSeconds() / 60
      if (a < b) return now >= a && now < b ? now - a : null
      if (now >= a) return now - a
      if (now < b) return now + (1440 - a)
      return null
    }

    const capAt = (elapsed: number): number => {
      const max = Math.min(1, Math.max(0, settings.maxVolume / 100))
      if (!settings.gradual) return max
      const t = Math.min(1, elapsed / Math.max(1, settings.rampMinutes))
      return Math.max(max, ramp0 + (max - ramp0) * t)
    }

    const apply = (v: number) => {
      lastSet = Math.round(v * 100) / 100
      void api.player.setVolume(lastSet)
    }

    const tick = () => {
      const elapsed = bypass ? null : inWindow()
      const vol = api.player.state.volume
      if (elapsed === null) {
        if (wasIn) {
          wasIn = false
          announced = false
          userOverride = false
          const saved = api.storage.get<number | null>(SAVED, null)
          api.storage.delete(SAVED)
          // only restore if nobody touched the volume since we set it
          // after an app restart inside the window lastSet is null: restore if the volume is still at/below the cap
          const untouched = lastSet !== null
            ? Math.abs(vol - lastSet) < 0.02
            : saved !== null && saved > vol + 0.02 && vol <= settings.maxVolume / 100 + 0.02
          if (settings.restore && saved !== null && untouched) {
            apply(saved)
            api.toast.info(`Quiet hours over: volume back to ${Math.round(saved * 100)}%`)
          }
          lastSet = null
        }
        return
      }
      if (!wasIn) {
        wasIn = true
        userOverride = false
        // after an app restart inside the window the original volume is already stored
        if (api.storage.get<number | null>(SAVED, null) === null) api.storage.set(SAVED, vol)
        ramp0 = api.storage.get<number | null>(SAVED, null) ?? vol
        if (!announced) {
          announced = true
          api.toast.info(`Quiet hours: volume limited to ${Math.round(settings.maxVolume)}%`)
        }
      }
      const cap = capAt(elapsed)
      if (vol <= cap + 0.005) return
      if (settings.enforce) return apply(cap)
      // not enforcing: follow the ramp, but give up as soon as the user takes the volume back
      if (lastSet !== null && Math.abs(vol - lastSet) > 0.02) userOverride = true
      if (!userOverride) apply(cap)
    }

    tick()
    api.every(15_000, tick)
    // react quickly when the volume is raised above the cap
    api.watch(() => api.player.state.volume, () => { if (wasIn && settings.enforce) tick() })

    api.registerCommand({
      id: 'bypass',
      label: 'Quiet hours: pause until the plugin restarts',
      icon: Moon,
      run: () => {
        bypass = !bypass
        api.toast.info(bypass ? 'Quiet hours paused' : 'Quiet hours active again')
        tick()
      },
    })
  },
})
