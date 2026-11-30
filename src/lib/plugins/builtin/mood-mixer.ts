import { Smile, Waves, Zap, CloudRain, Brain } from '@lucide/svelte'
import { definePlugin } from '../types'
import { MOODS, buildMix, getMood, suggestMood, type MoodId } from './mood-mixer/engine'
import MoodWidget from './mood-mixer/MoodWidget.svelte'

const ICONS = { chill: Waves, energetic: Zap, sad: CloudRain, focus: Brain } as const

export default definePlugin({
  id: 'mood-mixer',
  name: 'Mood mixer',
  description: 'Pick a mood (chill, energetic, sad, focus) and get a queue built from your library using genre, loudness, play counts and the time of day.',
  category: 'fun',
  icon: Smile,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'size', label: 'Songs per mix', type: 'number', min: 10, max: 100, step: 5, default: 25 },
    { key: 'perArtist', label: 'Max songs per artist', type: 'number', min: 1, max: 6, step: 1, default: 2 },
    { key: 'timeOfDay', label: 'Suggest a mood by the time of day', type: 'boolean', default: true },
    { key: 'replace', label: 'Replace the current queue', description: 'Off: the mix is added after the current song instead.', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    const make = async (id: MoodId) => {
      const m = getMood(id)
      let tracks = api.library.tracks
      if (!tracks.length) {
        try { tracks = await api.library.list({ sort: 'playCount', favoritesOnly: false, limit: 3000 }) } catch { tracks = [] }
      }
      if (api.signal.aborted) return
      if (tracks.length < 5) { api.toast.info('Add a few more songs to your library to build a mood mix'); return }
      const mix = buildMix(tracks, id, settings.size, { perArtist: settings.perArtist })
      if (!mix.length) { api.toast.info('Nothing fits that mood yet'); return }
      if (settings.replace) {
        await api.player.playTracks(mix, 0, `mood:${id}`)
        api.toast.show(`${m.label} mix: ${mix.length} songs`, { kind: 'success', ms: 2600 })
      } else {
        await api.player.queueAdd(mix, true)
        api.toast.show(`Added a ${m.label.toLowerCase()} mix (${mix.length} songs) up next`, { kind: 'success', ms: 2600 })
      }
    }

    for (const m of MOODS) {
      api.registerCommand({
        id: `mood-${m.id}`, label: `Mood mix: ${m.label}`, icon: ICONS[m.id],
        keywords: `mood mix ${m.id} ${m.blurb} queue playlist`, run: () => make(m.id),
      })
    }
    api.registerCommand({
      id: 'mood-now', label: 'Mood mix: best for right now', icon: Smile,
      keywords: 'mood mix suggest time of day', run: () => make(suggestMood()),
    })
    api.registerHomeWidget({ id: 'mixer', title: 'Mood mixer', component: MoodWidget, props: { make, useTime: settings.timeOfDay } })
  },
})
