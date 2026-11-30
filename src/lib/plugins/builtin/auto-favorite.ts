import { Heart } from '@lucide/svelte'
import { definePlugin } from '../types'

/**
 * Counts "full plays" while the plugin is on (a song counts once you have actually listened to
 * the chosen share of it, so skipping or seeking to the end does not) and favorites a song
 * after N of them.
 */
export default definePlugin({
  id: 'auto-favorite',
  name: 'Auto favorite',
  description: 'Automatically likes a song once you have listened to it all the way through a few times.',
  category: 'qol',
  icon: Heart,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'plays', label: 'Full plays needed', type: 'number', min: 1, max: 50, step: 1, default: 5 },
    { key: 'threshold', label: 'Counts as a full play after', type: 'number', min: 50, max: 100, step: 5, unit: '%', default: 85 },
    { key: 'announce', label: 'Show a toast when a song is liked', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    const KEY = 'counts'
    const counts: Record<string, number> = api.storage.get<Record<string, number>>(KEY, {})
    let curId: number | null = null
    let listened = 0
    let counted = false
    let lastPos = 0

    const save = () => {
      const keys = Object.keys(counts)
      if (keys.length > 1000) for (const k of keys.slice(0, keys.length - 1000)) delete counts[k]
      api.storage.set(KEY, { ...counts })
    }

    const reset = (id: number | null) => { curId = id; listened = 0; counted = false; lastPos = api.player.position }

    const fullPlay = (id: number) => {
      const t = api.player.current
      if (!t || t.id !== id) return
      if (t.favorite) { if (counts[id] !== undefined) { delete counts[id]; save() } return }
      const n = (counts[id] ?? 0) + 1
      if (n >= settings.plays) {
        delete counts[id]
        save()
        void api.player.toggleFavorite(t).then(() => {
          if (settings.announce) api.toast.show(`Liked "${t.title}" after ${n} full plays`, { kind: 'success', ms: 4000 })
        })
      } else {
        counts[id] = n
        save()
      }
    }

    reset(api.player.current?.id ?? null)

    api.every(500, () => {
      const cur = api.player.current
      if (!cur) { curId = null; return }
      if (cur.id !== curId) { reset(cur.id); return }
      const pos = api.player.position
      const dur = api.player.duration
      if (!api.player.playing || dur <= 0) { lastPos = pos; return }
      const delta = pos - lastPos
      // only real, forward, continuous playback counts (seeks make bigger jumps)
      if (delta > 0 && delta < 2500) listened += delta
      // looped / restarted from the beginning: a new play begins
      if (pos < lastPos - dur / 2 && pos < 5000) { listened = 0; counted = false }
      lastPos = pos
      if (!counted && listened >= (dur * settings.threshold) / 100) {
        counted = true
        fullPlay(cur.id)
      }
    })
  },
})
