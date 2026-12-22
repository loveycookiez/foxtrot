import { defineAppearance } from '../types'
import DeckBar from '../skins/deck/DeckBar.svelte'
import DeckRow from '../skins/deck/DeckRow.svelte'
import DeckNavItem from '../skins/deck/DeckNavItem.svelte'
import css from '../skins/deck/deck.css?raw'

/**
 * Hi-fi deck. References and rules: Winamp 2 classic, Technics SL-1200 face plate, Sony Discman LCD,
 * iPod classic selection bar, Win98/Mac OS 9 bevels. Principles only, no assets.
 */
export default defineAppearance({
  id: 'deck',
  name: 'Deck',
  description: 'A hi-fi deck: green LCD readout, bevelled transport keys, labelled buttons and a dense playlist.',
  order: 10,
  tags: ['retro'],
  preview: { bg: '#1c1d20', surface: '#2a2c31', text: '#d8dbe0', accent: '#4ee06a', sketch: 'deck' },
  themes: { dark: 'deck', light: 'deck-beige' },
  layout: 'classic',
  overrides: { sidebarWidth: 220, miniViz: true, contentMaxWidth: 0, contentAlign: 'start', density: 'comfortable' },
  components: { PlayerBar: DeckBar, TrackRow: DeckRow, NavItem: DeckNavItem },
  rowHeight: { comfortable: 24, compact: 21 },
  words: { 'section.nav': 'Function', 'section.playlists': 'Programs', 'bar.nothing': 'NOTHING LOADED', 'bar.queue': 'Queue', 'bar.lyrics': 'Lyrics' },
  css,
})
