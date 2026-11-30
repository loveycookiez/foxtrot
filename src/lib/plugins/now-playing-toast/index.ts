import { BellRing, Music } from '@lucide/svelte'
import { definePlugin } from '../types'

/**
 * Example plugin: a toast (and optionally a native notification while the app is in the
 * background) whenever the track changes. Shows settings, watch(), commands and shortcuts.
 */
export default definePlugin({
  id: 'now-playing-toast',
  name: 'Now playing toast',
  description: 'Pops up the song title whenever a new track starts. Optionally sends a Windows notification while Foxtrot is in the background.',
  category: 'qol',
  icon: BellRing,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'duration', label: 'Toast duration', type: 'number', min: 1, max: 10, step: 0.5, unit: 's', default: 3.5 },
    { key: 'showAlbum', label: 'Include the album', type: 'boolean', default: false },
    { key: 'osWhenHidden', label: 'Windows notification when in the background', description: 'Uses a native notification if the Foxtrot window is not focused.', type: 'boolean', default: true },
    { key: 'hotkey', label: 'Show current track', type: 'hotkey', default: 'Ctrl+Shift+N' },
  ],
  setup(api, settings) {
    const text = () => {
      const t = api.player.current
      if (!t) return null
      return `${t.title} — ${t.artist}${settings.showAlbum && t.album ? ` (${t.album})` : ''}`
    }
    const show = () => {
      const msg = text()
      if (msg) api.toast.show(msg, { kind: 'info', ms: settings.duration * 1000 })
    }

    let lastId: number | null = api.player.current?.id ?? null
    api.watch(() => api.player.current?.id ?? null, (id) => {
      if (id === null || id === lastId) return
      lastId = id
      if (settings.osWhenHidden && !document.hasFocus()) {
        const t = api.player.current!
        void api.notify(t.title, t.artist).catch(() => show())
      } else show()
    })

    api.registerCommand({ id: 'show', label: 'Show what is playing', icon: Music, run: show })
    if (settings.hotkey) api.registerShortcut({ keys: settings.hotkey, label: 'Show what is playing', run: show })
  },
})
