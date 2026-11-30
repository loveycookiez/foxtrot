import { Clapperboard } from '@lucide/svelte'
import { definePlugin } from '../types'
import Story from './recap/Story.svelte'
import Widget from './recap/Widget.svelte'
import { recapUi, RANGE_LABEL, type RecapRange } from './recap/state.svelte'

export default definePlugin({
  id: 'recap',
  name: 'Recap',
  description: 'Your listening as animated story slides: minutes, top artist and track, streaks and when you listen. Open it from the home page or the command palette.',
  category: 'stats',
  icon: Clapperboard,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'range', label: 'Period', type: 'select', default: 'month', options: [{ value: 'week', label: 'Last 7 days' }, { value: 'month', label: 'Last 30 days' }, { value: 'year', label: 'Last year' }, { value: 'allTime', label: 'All time' }] },
    { key: 'autoAdvance', label: 'Advance slides automatically', description: 'Always off when the system asks for reduced motion.', type: 'boolean', default: true },
    { key: 'slideSeconds', label: 'Seconds per slide', type: 'number', min: 3, max: 15, step: 1, unit: 's', default: 6 },
  ],
  onSettingsChange(s) {
    if (!recapUi.open) recapUi.range = s.range as RecapRange
  },
  setup(api, settings) {
    recapUi.range = settings.range as RecapRange
    recapUi.open = false
    api.registerOverlay(Story, {})
    api.registerHomeWidget({ id: 'card', title: 'Recap', component: Widget })

    api.registerCommand({
      id: 'open',
      label: 'Open my listening recap',
      icon: Clapperboard,
      keywords: 'wrapped stats story year review',
      run: () => { recapUi.range = settings.range as RecapRange; recapUi.open = true },
    })
    for (const r of Object.keys(RANGE_LABEL) as RecapRange[]) {
      api.registerCommand({
        id: `open-${r}`,
        label: `Recap: ${RANGE_LABEL[r].toLowerCase()}`,
        keywords: 'wrapped stats story',
        run: () => { recapUi.range = r; recapUi.open = true },
      })
    }
    return () => { recapUi.open = false }
  },
})
