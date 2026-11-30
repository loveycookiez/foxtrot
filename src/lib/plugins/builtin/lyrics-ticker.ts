import { TextCursorInput } from '@lucide/svelte'
import { definePlugin } from '../types'
import Ticker from './lyrics-ticker/Ticker.svelte'

export default definePlugin({
  id: 'lyrics-ticker',
  name: 'Lyrics ticker',
  description: 'The current synced lyric line, gliding in next to the track title in the player bar. Long lines scroll sideways.',
  category: 'fun',
  icon: TextCursorInput,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'width', label: 'Maximum width', type: 'number', min: 120, max: 520, step: 10, unit: 'px', default: 280 },
    { key: 'accent', label: 'Tint the line with the accent colour', type: 'boolean', default: true },
    { key: 'hideEmpty', label: 'Hide when the track has no synced lyrics', type: 'boolean', default: true },
  ],
  setup(api) {
    api.registerPlayerBarItem(Ticker, {}, { side: 'left', order: 50 })
  },
})
