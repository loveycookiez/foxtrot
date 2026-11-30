import { Target } from '@lucide/svelte'
import { definePlugin } from '../types'
import BarRing from './goals/BarRing.svelte'
import Widget from './goals/Widget.svelte'
import Confetti from './goals/Confetti.svelte'
import { createGoals } from './goals/state.svelte'

export default definePlugin({
  id: 'goals',
  name: 'Listening goals',
  description: 'Set a daily listening goal and watch the ring fill. Hit it on consecutive days to build a streak and unlock badges, with a little confetti.',
  category: 'stats',
  icon: Target,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'goalMin', label: 'Daily goal', type: 'number', min: 5, max: 600, step: 5, unit: 'min', default: 45 },
    { key: 'placement', label: 'Show the ring in', type: 'select', default: 'both', options: [{ value: 'both', label: 'Player bar and home' }, { value: 'bar', label: 'Player bar only' }, { value: 'widget', label: 'Home widget only' }] },
    { key: 'confetti', label: 'Confetti on completion', description: 'Skipped when the system asks for reduced motion.', type: 'boolean', default: true },
    { key: 'celebrate', label: 'Show a message when a goal is reached', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    const goals = createGoals(api, settings)

    if (settings.placement !== 'widget') api.registerPlayerBarItem(BarRing, { goals }, { side: 'right', order: 30 })
    if (settings.placement !== 'bar') api.registerHomeWidget({ id: 'goal', title: 'Daily goal', component: Widget, props: { goals } })
    api.registerOverlay(Confetti, { goals })

    void goals.refresh()
    api.every(1000, () => goals.tick())
    api.every(60000, () => { void goals.refresh() })
    // A finished track is committed to the stats shortly after it changes.
    api.watch(() => api.player.current?.id ?? null, () => { api.after(2500, () => { void goals.refresh() }) })

    api.registerCommand({
      id: 'progress',
      label: 'Goals: how am I doing today?',
      icon: Target,
      keywords: 'daily listening streak',
      run: () => {
        const m = Math.floor(goals.todayMs / 60000)
        api.toast.info(`${m} of ${settings.goalMin} min today. ${goals.streak ? `Streak: ${goals.streak} day${goals.streak === 1 ? '' : 's'}.` : 'No streak yet.'}`)
      },
    })
    api.registerCommand({ id: 'preview', label: 'Goals: preview the celebration', keywords: 'confetti test', run: () => goals.preview() })
  },
})
