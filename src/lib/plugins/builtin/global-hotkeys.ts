import { Keyboard } from '@lucide/svelte'
import { definePlugin } from '../types'

export default definePlugin({
  id: 'global-hotkeys',
  name: 'Global hotkeys',
  description: 'Control playback from anywhere, even while Foxtrot is in the background. On Linux this needs an X11 session; Wayland doesn\'t allow global hotkeys.',
  category: 'qol',
  icon: Keyboard,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'playPause', label: 'Play / pause', type: 'hotkey', default: 'Ctrl+Alt+Space' },
    { key: 'next', label: 'Next song', type: 'hotkey', default: 'Ctrl+Alt+Right' },
    { key: 'prev', label: 'Previous song', type: 'hotkey', default: 'Ctrl+Alt+Left' },
    { key: 'volUp', label: 'Volume up', type: 'hotkey', default: 'Ctrl+Alt+Up' },
    { key: 'volDown', label: 'Volume down', type: 'hotkey', default: 'Ctrl+Alt+Down' },
    { key: 'like', label: 'Like / unlike current song', type: 'hotkey', default: 'Ctrl+Alt+L' },
    { key: 'mute', label: 'Mute', type: 'hotkey', default: '' },
    { key: 'step', label: 'Volume step', type: 'number', min: 1, max: 25, step: 1, unit: '%', default: 5 },
  ],
  async setup(api, settings) {
    const step = () => Math.max(1, settings.step) / 100
    const vol = (delta: number) => {
      const s = api.player.state
      if (s.muted) void api.invoke.player.setMuted(false)
      void api.player.setVolume(Math.min(1, Math.max(0, Math.round((s.volume + delta) * 100) / 100)))
    }
    const like = () => {
      const t = api.player.current
      if (!t) return
      void api.player.toggleFavorite(t).then(() => {
        const now = api.player.current
        // the store flips t.favorite optimistically; report the new state
        if (now && now.id === t.id) api.toast.show(`${now.favorite ? 'Liked' : 'Unliked'}: ${now.title}`, { kind: 'info', ms: 1800 })
      })
    }

    const actions: { key: string; label: string; run: () => void }[] = [
      { key: settings.playPause, label: 'play/pause', run: () => void api.player.toggle() },
      { key: settings.next, label: 'next', run: () => void api.player.next() },
      { key: settings.prev, label: 'previous', run: () => void api.player.prev() },
      { key: settings.volUp, label: 'volume up', run: () => vol(step()) },
      { key: settings.volDown, label: 'volume down', run: () => vol(-step()) },
      { key: settings.like, label: 'like', run: like },
      { key: settings.mute, label: 'mute', run: () => void api.player.toggleMute() },
    ]

    const used = new Set<string>()
    const failed: string[] = []
    for (const a of actions) {
      const keys = (a.key ?? '').trim()
      if (!keys) continue
      const norm = keys.toLowerCase().replace(/\s+/g, '')
      if (used.has(norm)) { failed.push(`${keys} (used twice)`); continue }
      used.add(norm)
      if (api.signal.aborted) return
      try {
        await api.registerGlobalShortcut(keys, a.run)
      } catch (e) {
        api.log(`could not register ${keys} for ${a.label}`, e)
        failed.push(`${keys} (${a.label})`)
      }
    }
    if (failed.length && !api.signal.aborted) {
      api.toast.show(`Global hotkeys unavailable, probably used by another app: ${failed.join(', ')}`, { kind: 'error', ms: 8000 })
    }
  },
})
