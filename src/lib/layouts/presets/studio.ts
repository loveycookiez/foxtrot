import { SlidersVertical } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Studio: a working view for curating and DJ-style queueing. The full player sits at the top
 * like a transport strip, the queue panel is always open and wide, and the track list is dense
 * with every metadata column shown. Library comes first in the navigation; Home leads with stats.
 */
export default defineLayout({
  id: 'studio',
  name: 'Studio',
  description: 'Player bar on top, a wide 460px queue always open, dense track list with all ten columns, library-first nav.',
  icon: SlidersVertical,
  order: 30,
  tags: ['power user', 'queue', 'metadata'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'left',
    sidebarWidth: 220,
    sidebarCollapsed: false,
    rightOpen: true,
    rightWidth: 460,
    rightTab: 'queue',
    playerBarPos: 'top',
    playerBarVariant: 'full',
    playerBar: 'left',
    contentMaxWidth: 0,
    contentAlign: 'start',
    density: 'compact',
    coverScale: 0.75,
    miniViz: true,
    navOrder: ['library', 'search', 'discover', 'home', 'downloads', 'stats', 'settings'],
    sidebarSections: ['nav', 'playlists'],
    homeWidgets: [
      { id: 'top', visible: true },
      { id: 'recent', visible: true },
      { id: 'added', visible: true },
      { id: 'playlists', visible: true },
      { id: 'suggestions', visible: true },
      { id: 'continue', visible: false },
    ],
    columns: [
      { id: 'index', visible: true, width: 40 },
      { id: 'title', visible: true, width: 250 },
      { id: 'artist', visible: true, width: 150 },
      { id: 'album', visible: true, width: 150 },
      { id: 'genre', visible: true, width: 96 },
      { id: 'year', visible: true, width: 54 },
      { id: 'plays', visible: true, width: 56 },
      { id: 'added', visible: true, width: 92 },
      { id: 'format', visible: true, width: 66 },
      { id: 'duration', visible: true, width: 60 },
    ],
  },
})
