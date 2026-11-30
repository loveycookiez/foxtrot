/**
 * Fullscreen player styles. One Svelte file per style in `src/lib/fullscreen/styles/<id>.svelte`:
 *
 *   <script module lang="ts">
 *     import type { FsStyleMeta } from '../types'
 *     export const meta: FsStyleMeta = { id: 'my-style', name: 'My style', description: '…',
 *       supportsLyrics: true, supportsVisualizer: true, order: 50 }
 *   </script>
 *   <script lang="ts">
 *     import type { FsProps } from '../types'
 *     let { fs }: { fs: FsProps } = $props()
 *   </script>
 *
 * The host (components/Fullscreen.svelte) provides the top bar (style switcher, visualizer and
 * lyrics toggles, exit), idle auto-hide of anything with class `fs-ctl`, the cursor hiding, the
 * thin progress line, keyboard (F/F11/Esc/L/V/T) and enter/exit. A style draws the backdrop and
 * the stage, using the building blocks in `src/lib/fullscreen/kit`. See docs/EXTENDING.md.
 */
import type { Track } from '../api'

export interface FsStyleMeta {
  /** Unique, kebab-case. Used in `?fs=<id>` and persisted as layout.fsStyle. */
  id: string
  name: string
  description: string
  /** Shows the lyrics toggle (L) for this style. */
  supportsLyrics: boolean
  /** Shows the visualizer toggle (V) for this style. */
  supportsVisualizer: boolean
  /** Visualizer on by default the first time this style is used. Default false. */
  defaultVisualizer?: boolean
  order?: number
}

/** Reactive, read-only view of everything a style needs. Read fields in markup or $derived. */
export interface FsProps {
  readonly track: Track | null
  /** The next track in the queue, if any. */
  readonly next: Track | null
  /** Displayable cover URL for the current track (null without art: use gradientFor(title)). */
  readonly coverUrl: string | null
  readonly colors: {
    /** CSS colour of the current accent, e.g. "rgb(242 106 40)". */
    readonly accent: string
    /** Accent as an "r g b" triplet for rgb(var(...) / a)-style use (same as --accent-rgb). */
    readonly accentRgb: string
    /** Colours from the cover art (may be empty). */
    readonly palette: readonly string[]
  }
  /** Interpolated playback position and duration (ms), and progress 0..1. */
  readonly position: number
  readonly duration: number
  readonly progress: number
  readonly playing: boolean
  /** Lyrics column toggled on (L) and supported by this style. */
  readonly lyricsOn: boolean
  /** Visualizer toggled on (V) for this style and enabled globally. */
  readonly vizOn: boolean
  /** Selected visualizer preset id and where it wants to sit ('strip' | 'ring' | 'backdrop'). */
  readonly vizStyle: string
  readonly vizPlacement: 'strip' | 'ring' | 'backdrop'
  /** False while the controls are auto-hidden (mouse idle). */
  readonly controlsVisible: boolean
  readonly reducedMotion: boolean
  /** This style's id. */
  readonly styleId: string
}

export interface FsStyleModule {
  default: import('svelte').Component<{ fs: FsProps }>
  meta: FsStyleMeta
}
