import { Clapperboard } from '@lucide/svelte'
import { definePlugin } from '../types'
import Story from './recap/Story.svelte'
import Widget from './recap/Widget.svelte'
import { recapUi, openRecap, RANGE_LABEL, type RecapRange } from './recap/state.svelte'
import { monthPeriod, rollingPeriod, yearPeriod } from './recap/periods'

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
  setup(api, settings) {
    recapUi.open = false
    api.registerOverlay(Story, {})
    api.registerHomeWidget({ id: 'card', title: 'Recap', component: Widget })

    api.registerCommand({
      id: 'open',
      label: 'Open my listening recap',
      icon: Clapperboard,
      keywords: 'wrapped stats story year review',
      run: () => openRecap(rollingPeriod(settings.range as RecapRange)),
    })
    const now = new Date()
    api.registerCommand({ id: 'open-this-month', label: 'Recap: this month so far', keywords: 'wrapped stats story calendar', run: () => openRecap(monthPeriod(now.getFullYear(), now.getMonth())) })
    api.registerCommand({ id: 'open-this-year', label: `Recap: ${now.getFullYear()} so far`, keywords: 'wrapped stats story calendar year', run: () => openRecap(yearPeriod(new Date().getFullYear())) })
    api.registerCommand({ id: 'open-last-year', label: `Recap: ${now.getFullYear() - 1}`, keywords: 'wrapped stats story calendar year', run: () => openRecap(yearPeriod(new Date().getFullYear() - 1)) })
    for (const r of Object.keys(RANGE_LABEL) as RecapRange[]) {
      api.registerCommand({
        id: `open-${r}`,
        label: `Recap: ${RANGE_LABEL[r].toLowerCase()}`,
        keywords: 'wrapped stats story',
        run: () => openRecap(rollingPeriod(r)),
      })
    }
    return () => { recapUi.open = false }
  },
})
