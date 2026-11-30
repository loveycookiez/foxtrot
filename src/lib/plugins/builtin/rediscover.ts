import { History } from '@lucide/svelte'
import { definePlugin } from '../types'
import Widget from './rediscover/Widget.svelte'

export default definePlugin({
  id: 'rediscover',
  name: 'Rediscover',
  description: 'A home widget with songs you used to love but have not played in a while. One click brings them back.',
  category: 'fun',
  icon: History,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'days', label: 'Not played for', type: 'number', min: 7, max: 365, step: 1, unit: 'days', default: 30 },
    { key: 'minPlays', label: 'Counts as loved after', description: 'Favourites always count, other songs need this many plays.', type: 'number', min: 1, max: 50, step: 1, unit: 'plays', default: 5 },
    { key: 'count', label: 'Songs shown', type: 'number', min: 3, max: 24, step: 1, default: 10 },
  ],
  setup(api, settings) {
    api.registerHomeWidget({ id: 'songs', title: 'Rediscover', component: Widget })
    api.registerCommand({
      id: 'play',
      label: 'Rediscover: play forgotten favourites',
      icon: History,
      keywords: 'old loved forgotten shuffle',
      run: async () => {
        const list = await api.library.list({ favoritesOnly: false, sort: 'playCount', limit: 600 })
        const cutoff = Date.now() - settings.days * 86400000
        const pool = list.filter((t) => t.lastPlayed !== null && t.lastPlayed < cutoff && (t.favorite || t.playCount >= settings.minPlays))
        if (!pool.length) { api.toast.info('Nothing forgotten yet. You are keeping up with your favourites.'); return }
        for (let i = pool.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [pool[i], pool[j]] = [pool[j], pool[i]] }
        await api.player.playTracks(pool.slice(0, Math.max(settings.count, 10)), 0, 'Rediscover')
      },
    })
  },
})
