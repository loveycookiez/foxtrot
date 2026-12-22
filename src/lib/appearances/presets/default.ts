import { defineAppearance } from '../types'

/** The built-in look: every surface uses its default component. */
export default defineAppearance({
  id: 'default',
  name: 'Foxtrot',
  description: 'The original look: glass panels, round buttons, Foxfire and Daylight colours.',
  order: 0,
  preview: { bg: '#09090d', surface: '#16161f', text: '#f3f3f8', accent: '#f26a28', sketch: 'classic' },
  themes: { dark: 'foxfire', light: 'daylight' },
  layout: 'classic',
})
