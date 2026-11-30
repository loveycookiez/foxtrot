import { Trophy } from '@lucide/svelte'
import { definePlugin } from '../types'
import { rx } from './shared/rx.svelte'
import { BADGES, type AchView, type BadgeId } from './achievements/defs'
import Gallery from './achievements/Gallery.svelte'

export default definePlugin({
  id: 'achievements',
  name: 'Achievements',
  description: 'Unlockable badges for your listening: first 100 plays, night owl, marathon, explorer and more. Gallery in Settings and on Home.',
  category: 'fun',
  icon: Trophy,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'toast', label: 'Toast when a badge unlocks', type: 'boolean', default: true },
    { key: 'home', label: 'Gallery widget on Home', type: 'boolean', default: true },
    { key: 'idleReset', label: 'A session ends after a pause of', description: 'Used by the Marathon badge.', type: 'number', min: 2, max: 60, step: 1, unit: 'min', default: 10 },
  ],
  setup(api, settings) {
    const UNLOCKED = 'unlocked'
    const NIGHT = 'nightMs'
    const unlocked: Record<string, number> = { ...api.storage.get<Record<string, number>>(UNLOCKED, {}) }
    let nightMs = api.storage.get<number>(NIGHT, 0)
    const firstRun = api.storage.get<number>('since', 0) === 0
    if (firstRun) api.storage.set('since', Date.now())

    let plays = 0, artists = 0, streak = 0
    let sessionMs = 0
    let lastActive = 0
    let sinceSave = 0
    let silent = firstRun // first run: quietly claim what you already earned
    const view = rx<AchView>({ unlocked: { ...unlocked }, progress: {} })

    const values = (): Record<BadgeId, number> => {
      const tracks = api.library.tracks
      return {
        century: plays,
        thousand: plays,
        'night-owl': Math.floor(nightMs / 60000),
        marathon: Math.floor(sessionMs / 60000),
        explorer: artists,
        streak,
        collector: tracks.length,
        devoted: tracks.reduce((n, t) => n + (t.favorite ? 1 : 0), 0),
      }
    }

    const evaluate = () => {
      const v = values()
      const fresh: string[] = []
      for (const b of BADGES) {
        if (unlocked[b.id] === undefined && v[b.id] >= b.goal) { unlocked[b.id] = Date.now(); fresh.push(b.id) }
      }
      view.value = { unlocked: { ...unlocked }, progress: v }
      if (!fresh.length) return
      api.storage.set(UNLOCKED, { ...unlocked })
      if (silent) return
      for (const id of fresh) {
        const b = BADGES.find((x) => x.id === id)
        if (!b || !settings.toast) continue
        api.toast.show(`Achievement unlocked: ${b.name}. ${b.blurb}.`, { kind: 'success', ms: 6000, action: { label: 'See all', run: () => api.app.nav.settings('plugins') } })
      }
    }

    const refreshStats = async () => {
      try {
        const o = await api.invoke.stats.overview('allTime')
        if (api.signal.aborted) return
        plays = o.totalPlays
        artists = o.uniqueArtists
        streak = Math.max(o.currentStreakDays, o.longestStreakDays >= 7 ? 7 : 0)
      } catch { /* stats unavailable */ }
      evaluate()
      if (silent) {
        silent = false
        const n = Object.keys(unlocked).length
        if (n > 0 && settings.toast) api.toast.show(`Achievements is on: you already hold ${n} badge${n === 1 ? '' : 's'}.`, { kind: 'info', ms: 4500 })
      }
    }

    api.every(1000, () => {
      const now = Date.now()
      if (api.player.playing) {
        sessionMs += 1000
        lastActive = now
        if (new Date(now).getHours() < 5) nightMs += 1000
        if (++sinceSave >= 20) { sinceSave = 0; api.storage.set(NIGHT, nightMs); evaluate() }
      } else if (lastActive && now - lastActive > settings.idleReset * 60000) {
        sessionMs = 0
        lastActive = 0
      }
    })
    api.watch(() => api.player.current?.id ?? null, () => { api.after(4000, () => void refreshStats()) })
    api.every(5 * 60000, () => void refreshStats())
    api.watch(() => api.library.tracks.length, () => evaluate())
    void refreshStats()

    api.registerSettingsSection(Gallery, { view, compact: false })
    if (settings.home) api.registerHomeWidget({ id: 'badges', title: 'Achievements', component: Gallery, props: { view, compact: true } })
    api.registerCommand({ id: 'show', label: 'Achievements: show my badges', icon: Trophy, keywords: 'badges trophies progress', run: () => api.app.nav.settings('plugins') })

    return () => { try { api.storage.set(NIGHT, nightMs) } catch { /* ignore */ } }
  },
})
