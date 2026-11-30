import { MicVocal } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Now Playing: the current song is the star. A big 560px side panel opens on the Lyrics tab,
 * the player floats as a rounded dock over the content, the sidebar folds to icons and Home
 * leads with "Continue listening" and suggestions. Fullscreen shows lyrics with the visualizer.
 */
export default defineLayout({
  id: 'now-playing',
  name: 'Now Playing',
  description: 'Big 560px lyrics panel always open, floating dock player, icon-rail sidebar; fullscreen with lyrics and visualizer.',
  icon: MicVocal,
  order: 50,
  tags: ['lyrics', 'listening', 'sing-along'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'left',
    sidebarWidth: 248,
    sidebarCollapsed: true,
    sidebarSections: ['nav', 'playlists'],
    rightOpen: true,
    rightWidth: 560,
    rightTab: 'lyrics',
    playerBarPos: 'bottom',
    playerBarVariant: 'floating',
    playerBar: 'center',
    contentMaxWidth: 1100,
    contentAlign: 'center',
    density: 'comfortable',
    coverScale: 1.1,
    homeWidgets: [
      { id: 'continue', visible: true },
      { id: 'suggestions', visible: true },
      { id: 'recent', visible: true },
      { id: 'top', visible: true },
      { id: 'playlists', visible: true },
      { id: 'added', visible: false },
    ],
    fsStyle: 'immersive',
    fsLyrics: true,
    fsViz: { immersive: true },
    vizEnabled: true,
    miniViz: false,
  },
})
