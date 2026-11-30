import { BellRing } from '@lucide/svelte'
import { definePlugin } from '../types'

export default definePlugin({
  id: 'track-notifications',
  name: 'Track notifications',
  description: 'A Windows notification with the title and artist whenever the song changes.',
  category: 'qol',
  icon: BellRing,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'onlyInBackground', label: 'Only when Foxtrot is not focused', description: 'Turn off to also notify while the window is in front.', type: 'boolean', default: true },
    { key: 'showAlbum', label: 'Include the album', type: 'boolean', default: false },
    { key: 'delay', label: 'Wait before notifying', description: 'Skipping through songs quickly will not spam you.', type: 'number', min: 0, max: 5, step: 0.5, unit: 's', default: 1 },
  ],
  setup(api, settings) {
    let lastId: number | null = api.player.current?.id ?? null
    let cancel: (() => void) | null = null

    const unfocused = () => document.hidden || !document.hasFocus()

    api.watch(() => api.player.current?.id ?? null, (id) => {
      if (id === null || id === lastId) return
      lastId = id
      cancel?.()
      cancel = null
      const fire = () => {
        const t = api.player.current
        if (!t || t.id !== id || api.player.state.status === 'stopped') return
        if (settings.onlyInBackground && !unfocused()) return
        const body = settings.showAlbum && t.album ? `${t.artist} — ${t.album}` : t.artist
        void api.notify(t.title, body).catch(() => { /* notifications unavailable */ })
      }
      const ms = Math.max(0, settings.delay) * 1000
      if (ms === 0) fire()
      else cancel = api.after(ms, fire)
    })
  },
})
