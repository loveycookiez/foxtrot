import { defineAppearance } from '../types'
import StudioBar from '../skins/studio/StudioBar.svelte'
import StudioRow from '../skins/studio/StudioRow.svelte'
import StudioNavItem from '../skins/studio/StudioNavItem.svelte'
import css from '../skins/studio/studio.css?raw'

/**
 * Clean and spacious. References and rules: Apple HIG (materials, sidebars, typography), iTunes 11/12,
 * Apple Music on macOS (centred now-playing capsule), Braun/Rams restraint. Principles only, no assets.
 */
export default defineAppearance({
  id: 'studio',
  name: 'Studio',
  description: 'Clean and airy: frosted sidebar, centred now-playing capsule, system font and soft rows.',
  order: 20,
  tags: ['clean'],
  preview: { bg: '#ffffff', surface: '#f2f2f4', text: '#1d1d1f', accent: '#fa2d48', sketch: 'capsule' },
  themes: { dark: 'studio-dark', light: 'studio-light' },
  layout: 'classic',
  overrides: { sidebarWidth: 232, density: 'comfortable', miniViz: false },
  components: { PlayerBar: StudioBar, TrackRow: StudioRow, NavItem: StudioNavItem },
  rowHeight: { comfortable: 56, compact: 38 },
  words: { 'section.nav': 'Browse', 'bar.nothing': 'Not playing', 'bar.queue': 'Up next' },
  css,
})
