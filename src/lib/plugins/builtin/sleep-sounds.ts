import { Moon } from '@lucide/svelte'
import { definePlugin } from '../types'
import { rx } from './shared/rx.svelte'
import SleepButton from './sleep-sounds/SleepButton.svelte'

export interface SleepView {
  /** Epoch ms when playback pauses, or null when no timer runs. */
  endAt: number | null
  totalMs: number
  /** 0..1 volume factor currently applied (1 = untouched). */
  factor: number
}

export default definePlugin({
  id: 'sleep-sounds',
  name: 'Sleep sounds',
  description: 'A bedtime timer that eases the volume down gently, then pauses. Moon button in the player bar.',
  category: 'qol',
  icon: Moon,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'minutes', label: 'Default timer', type: 'number', min: 1, max: 240, step: 5, unit: 'min', default: 30 },
    { key: 'ramp', label: 'Fade out over the last', description: 'The volume eases down during this stretch (capped at the timer length).', type: 'number', min: 1, max: 60, step: 1, unit: 'min', default: 10 },
    { key: 'floor', label: 'Fade down to', type: 'number', min: 0, max: 30, step: 1, unit: '%', default: 0 },
    { key: 'restore', label: 'Restore the volume after pausing', type: 'boolean', default: true },
    { key: 'presets', label: 'Quick presets (minutes, comma separated)', type: 'string', placeholder: '15, 30, 45, 60, 90', default: '15, 30, 45, 60, 90' },
    { key: 'hotkey', label: 'Start or cancel the default timer', type: 'hotkey', default: '' },
  ],
  setup(api, settings) {
    const view = rx<SleepView>({ endAt: null, totalMs: 0, factor: 1 })
    let base = api.player.volume // the volume the fade is relative to
    let lastSet: number | null = null
    let ramping = false

    // The timer survives settings edits (which restart the plugin) and app restarts.
    const saved = api.storage.get<{ endAt: number; totalMs: number } | null>('timer', null)
    if (saved && typeof saved.endAt === 'number' && saved.endAt > Date.now()) view.value = { endAt: saved.endAt, totalMs: saved.totalMs, factor: 1 }
    let persisted = ''
    api.watch(() => `${view.value.endAt}|${view.value.totalMs}`, (key) => {
      if (key === persisted) return
      persisted = key
      if (view.value.endAt === null) api.storage.delete('timer')
      else api.storage.set('timer', { endAt: view.value.endAt, totalMs: view.value.totalMs })
    })

    const presets = (): number[] => {
      const out = String(settings.presets).split(/[,\s]+/).map((s) => Math.round(Number(s))).filter((n) => n > 0 && n <= 600)
      return out.length ? Array.from(new Set(out)).slice(0, 8) : [15, 30, 45, 60]
    }

    const setVol = (v: number) => {
      const n = Math.max(0, Math.min(1, Math.round(v * 1000) / 1000))
      lastSet = n
      void api.player.setVolume(n)
    }

    const start = (minutes: number) => {
      const m = Math.max(1, Math.min(600, minutes))
      if (ramping) { ramping = false; setVol(base) }
      base = api.player.volume
      lastSet = null
      view.value = { endAt: Date.now() + m * 60000, totalMs: m * 60000, factor: 1 }
      api.toast.show(`Sleep timer: ${m} min. Sweet dreams.`, { kind: 'info', ms: 2500 })
    }
    const cancel = () => {
      const wasOn = view.value.endAt !== null
      if (ramping && settings.restore) setVol(base)
      ramping = false
      lastSet = null
      view.value = { endAt: null, totalMs: 0, factor: 1 }
      if (wasOn) api.toast.info('Sleep timer cancelled')
    }
    const extend = (minutes: number) => {
      const v = view.value
      if (v.endAt === null) return start(minutes)
      view.value = { ...v, endAt: v.endAt + minutes * 60000, totalMs: v.totalMs + minutes * 60000 }
    }

    // Gentle curve: slow at first, then a soft landing.
    const curve = (t: number) => { const s = t * t * (3 - 2 * t); return s * s * 0.35 + s * 0.65 }

    const tick = () => {
      const v = view.value
      if (v.endAt === null) return
      const left = v.endAt - Date.now()
      if (left <= 0) {
        void api.player.pause()
        const wasRamping = ramping
        view.value = { endAt: null, totalMs: 0, factor: 1 }
        if (wasRamping && settings.restore) api.after(1500, () => { setVol(base); ramping = false; lastSet = null })
        else { ramping = false; lastSet = null }
        api.toast.show('Sleep timer finished. Good night.', { kind: 'success', ms: 4000 })
        return
      }
      const rampMs = Math.min(settings.ramp * 60000, v.totalMs)
      if (left > rampMs) { if (v.factor !== 1) view.value = { ...v, factor: 1 }; return }
      if (!api.player.playing) return
      const t = Math.max(0, Math.min(1, left / rampMs)) // 1 -> 0
      const floor = settings.floor / 100
      const f = floor + (1 - floor) * curve(t)
      if (!ramping) { ramping = true; base = Math.max(api.player.volume, 0.05) }
      else if (lastSet !== null && Math.abs(api.player.volume - lastSet) > 0.04) {
        // The user nudged the volume mid-fade: treat it as the new loudness to fade from.
        base = Math.max(0.05, Math.min(1, api.player.volume / Math.max(f, 0.15)))
      }
      view.value = { ...v, factor: f }
      const target = base * f
      if (lastSet === null || Math.abs(target - lastSet) >= 0.01) setVol(target)
    }
    api.every(1000, tick)

    api.registerCommand({ id: 'start', label: 'Sleep timer: start default timer', icon: Moon, keywords: 'sleep timer bedtime fade', run: () => start(settings.minutes) })
    for (const m of presets()) {
      api.registerCommand({ id: `m${m}`, label: `Sleep timer: ${m} minutes`, icon: Moon, keywords: 'sleep timer bedtime', run: () => start(m) })
    }
    api.registerCommand({ id: 'extend', label: 'Sleep timer: add 15 minutes', keywords: 'sleep timer extend', run: () => extend(15) })
    api.registerCommand({ id: 'cancel', label: 'Sleep timer: cancel', keywords: 'sleep timer stop', run: () => cancel() })
    if (settings.hotkey) api.registerShortcut({
      keys: settings.hotkey, label: 'Start or cancel the sleep timer',
      run: (e) => { e.preventDefault(); if (view.value.endAt === null) start(settings.minutes); else cancel() },
    })
    api.registerPlayerBarItem(SleepButton, { view, presets: presets(), defaultMinutes: settings.minutes, start, cancel, extend }, { side: 'right', order: 20 })

    // Teardown mid-fade: put the volume back so it is not left whispering.
    return () => { if (ramping && settings.restore) { try { setVol(base) } catch { /* ignore */ } } }
  },
})
