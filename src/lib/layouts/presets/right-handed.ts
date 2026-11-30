import { PanelRight } from '@lucide/svelte'
import { defineLayout } from '../types'

/**
 * Right-handed: Classic mirrored. The sidebar moves to the right edge, next to the scrollbar and
 * the mouse hand, with playlists listed above the navigation. The full player stays at the
 * bottom; the side panel (when opened) sits between the content and the sidebar.
 */
export default defineLayout({
  id: 'right-handed',
  name: 'Right-handed',
  description: 'Sidebar on the right with playlists above navigation, full player bar at the bottom, centred content.',
  icon: PanelRight,
  order: 70,
  tags: ['mirrored', 'ergonomic'],
  layout: {
    navStyle: 'sidebar',
    sidebarVisible: true,
    sidebarSide: 'right',
    sidebarWidth: 264,
    sidebarCollapsed: false,
    sidebarSections: ['playlists', 'nav'],
    rightOpen: false,
    rightWidth: 360,
    rightTab: 'queue',
    playerBarPos: 'bottom',
    playerBarVariant: 'full',
    playerBar: 'center',
    contentMaxWidth: 1500,
    contentAlign: 'center',
    density: 'auto',
    coverScale: 1,
    miniViz: false,
  },
})
