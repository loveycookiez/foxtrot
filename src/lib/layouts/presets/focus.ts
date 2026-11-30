import { Focus } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Focus: just the music. The sidebar is hidden (navigation moves to a thin tab strip under the
 * title bar), pages sit in a narrow centred 960px column, the player is a floating dock and the
 * track list keeps only title, artist and time. Fullscreen opens in the calm Simple style with
 * lyrics. The title-bar sidebar button still brings the sidebar back when needed.
 */
export default defineLayout({
  id: 'focus',
  name: 'Focus',
  description: 'No sidebar (top tabs instead), a narrow centred 960px column, floating dock player and a minimal track list.',
  icon: Focus,
  order: 20,
  tags: ['minimal', 'distraction-free'],
  layout: {
    navStyle: 'tabs',
    sidebarVisible: false,
    sidebarSide: 'left',
    sidebarWidth: 232,
    sidebarCollapsed: true,
    sidebarSections: ['nav', 'playlists'],
    rightOpen: false,
    rightWidth: 340,
    rightTab: 'lyrics',
    playerBarPos: 'bottom',
    playerBarVariant: 'floating',
    playerBar: 'center',
    contentMaxWidth: 960,
    contentAlign: 'center',
    density: 'comfortable',
    coverScale: 1.1,
    navOrder: ['home', 'library', 'search', 'discover', 'stats', 'downloads', 'settings'],
    homeWidgets: [
      { id: 'continue', visible: true },
      { id: 'recent', visible: true },
      { id: 'suggestions', visible: true },
      { id: 'added', visible: false },
      { id: 'top', visible: false },
      { id: 'playlists', visible: false },
    ],
    columns: [
      { id: 'index', visible: true, width: 44 },
      { id: 'title', visible: true, width: 380 },
      { id: 'artist', visible: true, width: 220 },
      { id: 'duration', visible: true, width: 70 },
      { id: 'album', visible: false, width: 190 },
      { id: 'genre', visible: false, width: 110 },
      { id: 'year', visible: false, width: 64 },
      { id: 'plays', visible: false, width: 64 },
      { id: 'added', visible: false, width: 110 },
      { id: 'format', visible: false, width: 72 },
    ],
    fsStyle: 'simple',
    fsLyrics: true,
    miniViz: false,
  },
})
