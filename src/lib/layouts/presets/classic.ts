import { PanelLeft } from '@lucide/svelte'
import { defineLayout } from '../types'

/** The original Foxtrot arrangement. Every structural key uses its default. */
export default defineLayout({
  id: 'classic',
  name: 'Classic',
  description: 'Sidebar on the left, full player bar at the bottom, centred content.',
  icon: PanelLeft,
  order: 0,
  layout: {},
})
