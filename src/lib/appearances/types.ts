/**
 * Appearances (skins). One file per appearance in `src/lib/appearances/presets/<id>.ts`,
 * default-exporting `defineAppearance({...})`. Discovered automatically. See docs/EXTENDING.md > Appearances.
 *
 * A theme only changes colours and fonts and a layout preset only moves the same panels. An appearance
 * goes further: it picks a theme per mode and a layout preset, and may replace the markup of a few key
 * surfaces. Everything a skin does not replace falls back to the default component. Shared logic
 * (stores, actions, router, keyboard shortcuts) is reused, skins only change markup and style.
 */
import type { Component } from 'svelte'
import type { Track } from '../api'
import type { ColumnDef } from '../stores/layout.svelte'
import type { LayoutPresetData } from '../layouts/types'

/** Props of a replacement navigation item (the content of one sidebar button). */
export interface NavItemProps {
  /** Nav id: home, search, discover, library, downloads, stats, settings. */
  id: string
  /** Display label, already passed through the skin's wording overrides. */
  label: string
  icon: Component<any>
  active: boolean
  /** The sidebar is collapsed to an icon rail: show the icon only. */
  collapsed: boolean
  /** Number badge (active downloads), 0 for none. */
  badge: number
  /** Zero-based position in the navigation list. */
  index: number
}

/** Props of a replacement track list row. It renders the cells (one root element per visible column). */
export interface TrackRowProps {
  track: Track
  /** Zero-based position in the list. */
  index: number
  /** The visible columns, in order. The row's grid already has one track per column. */
  cols: ColumnDef[]
  /** This is the current track. */
  current: boolean
  /** The current track is audibly playing. */
  playing: boolean
  /** Dense (compact) rows. */
  dense: boolean
  /** The artist column is hidden, so the title cell may show the artist as a subtitle. */
  artistInTitle: boolean
}

export interface SkinComponents {
  /** Replaces the whole player bar. Use the pieces in `components/playerbar` to keep plugin slots, the button order and narrow-window rules. */
  PlayerBar?: Component<Record<string, never>>
  /** Replaces the whole sidebar (rarely needed: `NavItem` + `words` + `css` cover most looks). */
  Sidebar?: Component<Record<string, never>>
  /** Replaces the inside of each navigation button. Drag and drop, routing and badges stay in the host. */
  NavItem?: Component<NavItemProps>
  /** Replaces the cells of a track list row. Selection, drag and drop, keyboard and virtual scrolling stay in the host. */
  TrackRow?: Component<TrackRowProps>
}

/** Texts a skin can reword. Anything missing keeps the default wording. */
export type WordKey =
  | 'nav.home' | 'nav.search' | 'nav.discover' | 'nav.library' | 'nav.downloads' | 'nav.stats' | 'nav.settings'
  | 'section.nav' | 'section.playlists'
  | 'bar.nothing' | 'bar.queue' | 'bar.lyrics'

export interface Appearance {
  /** Unique, kebab-case. Used in `?appearance=<id>`, settings and the palette ("Appearance: <name>"). */
  id: string
  name: string
  /** One or two sentences for the gallery card: say what physically changes. */
  description: string
  order?: number
  tags?: string[]
  /** Four colours for the gallery card (it also draws a small sketch of the bar and sidebar). */
  preview: { bg: string; surface: string; text: string; accent: string; /** Shape of the sketch: a plain bar, an LCD deck or a centred capsule. */ sketch?: 'classic' | 'deck' | 'capsule' }
  /** Theme ids to use in dark and light mode. A missing mode keeps the user's current theme for it. */
  themes?: { dark?: string; light?: string }
  /** Layout preset id (default 'classic'). */
  layout?: string
  /** Layout keys applied after the preset (for example `{ playerBarVariant: 'compact', miniViz: true }`). */
  overrides?: LayoutPresetData
  /** Replacement components for key surfaces. */
  components?: SkinComponents
  /** Track list row height in px; defaults to 48 comfortable and 34 compact. */
  rowHeight?: { comfortable: number; compact: number }
  /** Wording overrides. */
  words?: Partial<Record<WordKey, string>>
  /** Icon overrides for navigation items, keyed by nav id (`home`, `library`, ...). */
  navIcons?: Partial<Record<string, Component<any>>>
  /**
   * Global CSS for this skin. Every rule must start with `{skin}`, replaced with `:root[data-skin="<id>"]`,
   * so it only applies while the skin is active (and beats scoped component styles). Keep it in a
   * sibling file: `import css from './skins/deck/deck.css?raw'`.
   */
  css?: string
}

export function defineAppearance(a: Appearance): Appearance {
  return a
}
