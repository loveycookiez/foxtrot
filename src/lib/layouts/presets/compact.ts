import { Rows3 } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Compact: as much library as fits on a laptop screen. Narrow sidebar, slim one-row player
 * with transport on the left and a mini visualizer, tight rows, small covers, content that
 * uses the full width. Home drops the big "Continue" hero (the player bar already shows it).
 */
export default defineLayout({
  id: 'compact',
  name: 'Compact',
  description: 'Narrow 200px sidebar, slim player with left-aligned controls, tight rows, small covers and full-width pages.',
  icon: Rows3,
  order: 10,
  tags: ['dense', 'laptop', 'small screen'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'left',
    sidebarWidth: 200,
    sidebarCollapsed: false,
    sidebarSections: ['nav', 'playlists'],
    rightOpen: false,
    rightWidth: 280,
    rightTab: 'queue',
    playerBarPos: 'bottom',
    playerBarVariant: 'compact',
    playerBar: 'left',
    contentMaxWidth: 0,
    contentAlign: 'start',
    density: 'compact',
    coverScale: 0.8,
    miniViz: true,
    homeWidgets: [
      { id: 'recent', visible: true },
      { id: 'added', visible: true },
      { id: 'top', visible: true },
      { id: 'playlists', visible: true },
      { id: 'suggestions', visible: true },
      { id: 'continue', visible: false },
    ],
    columns: [
      { id: 'index', visible: true, width: 40 },
      { id: 'title', visible: true, width: 260 },
      { id: 'artist', visible: true, width: 160 },
      { id: 'album', visible: true, width: 160 },
      { id: 'year', visible: true, width: 52 },
      { id: 'duration', visible: true, width: 58 },
      { id: 'genre', visible: false, width: 96 },
      { id: 'plays', visible: false, width: 54 },
      { id: 'added', visible: false, width: 92 },
      { id: 'format', visible: false, width: 64 },
    ],
  },
})
