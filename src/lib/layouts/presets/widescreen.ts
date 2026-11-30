import { Columns3 } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Widescreen: three real columns for 1440p and ultrawide monitors. A roomy 300px sidebar,
 * unlimited content width with larger covers, and a wide 520px Info panel always open on the
 * right. The track list shows genre, year, play count and date added with generous widths.
 */
export default defineLayout({
  id: 'widescreen',
  name: 'Widescreen',
  description: '3 columns for big monitors: 300px sidebar, unlimited content, 520px Info panel always open, extra list columns.',
  icon: Columns3,
  order: 60,
  tags: ['ultrawide', '1440p', 'big monitor'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'left',
    sidebarWidth: 300,
    sidebarCollapsed: false,
    sidebarSections: ['nav', 'playlists'],
    rightOpen: true,
    rightWidth: 520,
    rightTab: 'info',
    playerBarPos: 'bottom',
    playerBarVariant: 'full',
    playerBar: 'center',
    contentMaxWidth: 0,
    contentAlign: 'center',
    density: 'comfortable',
    coverScale: 1.15,
    miniViz: true,
    homeWidgets: [
      { id: 'continue', visible: true },
      { id: 'top', visible: true },
      { id: 'recent', visible: true },
      { id: 'added', visible: true },
      { id: 'playlists', visible: true },
      { id: 'suggestions', visible: true },
    ],
    columns: [
      { id: 'index', visible: true, width: 52 },
      { id: 'title', visible: true, width: 380 },
      { id: 'artist', visible: true, width: 230 },
      { id: 'album', visible: true, width: 230 },
      { id: 'genre', visible: true, width: 130 },
      { id: 'year', visible: true, width: 66 },
      { id: 'plays', visible: true, width: 66 },
      { id: 'added', visible: true, width: 116 },
      { id: 'duration', visible: true, width: 74 },
      { id: 'format', visible: false, width: 76 },
    ],
  },
})
