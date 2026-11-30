import { GalleryVerticalEnd } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Gallery: browse by artwork. Covers are scaled up to 145%, the sidebar shrinks to an icon rail
 * so a wide 2200px canvas has room, and Home is reordered so the cover grids (recent, added,
 * playlists) come first while the text-heavy widgets step back.
 */
export default defineLayout({
  id: 'gallery',
  name: 'Gallery',
  description: 'Covers at 145%, sidebar as an icon rail, wide 2200px pages and a Home made of cover grids first.',
  icon: GalleryVerticalEnd,
  order: 40,
  tags: ['covers', 'artwork', 'browse'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'left',
    sidebarWidth: 248,
    sidebarCollapsed: true,
    sidebarSections: ['nav', 'playlists'],
    rightOpen: false,
    rightWidth: 380,
    rightTab: 'info',
    playerBarPos: 'bottom',
    playerBarVariant: 'full',
    playerBar: 'center',
    contentMaxWidth: 2200,
    contentAlign: 'center',
    density: 'comfortable',
    coverScale: 1.45,
    homeWidgets: [
      { id: 'recent', visible: true },
      { id: 'added', visible: true },
      { id: 'playlists', visible: true },
      { id: 'continue', visible: true },
      { id: 'suggestions', visible: false },
      { id: 'top', visible: false },
    ],
    columns: [
      { id: 'index', visible: true, width: 48 },
      { id: 'title', visible: true, width: 340 },
      { id: 'artist', visible: true, width: 200 },
      { id: 'album', visible: true, width: 220 },
      { id: 'year', visible: true, width: 64 },
      { id: 'duration', visible: true, width: 70 },
      { id: 'genre', visible: false, width: 110 },
      { id: 'plays', visible: false, width: 64 },
      { id: 'added', visible: false, width: 110 },
      { id: 'format', visible: false, width: 72 },
    ],
    miniViz: false,
  },
})
