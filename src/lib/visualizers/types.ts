/**
 * Visualizer presets. One file per preset in `src/lib/visualizers/presets/<id>.ts`, default-
 * exporting `defineVisualizer({...})`. The host (components/Visualizer.svelte) owns the canvas,
 * DPR, the requestAnimationFrame loop, pausing when hidden, the backend spectrum subscription,
 * smoothing and adaptive gain. A preset only draws. See docs/EXTENDING.md > Visualizers.
 */

export type RGB = readonly [number, number, number]

export interface VizColors {
  /** Current accent as a CSS colour string, e.g. "rgb(242 106 40)". */
  accent: string
  /** A companion colour (hue-shifted accent, or the 2nd cover colour). */
  accent2: string
  /** Theme background (`--bg`) and text (`--text`) as CSS colour strings. */
  bg: string
  text: string
  /** 3-6 colours from the cover art (falls back to accent variations). CSS colour strings. */
  palette: readonly string[]
  /** Numeric accent / accent2, handy for building rgba() or for WebGL uniforms. 0..255. */
  accentRgb: RGB
  accent2Rgb: RGB
  /** Numeric palette (same order as `palette`). */
  paletteRgb: readonly RGB[]
  /** Increments whenever any colour changes: rebuild cached gradients when it differs. */
  version: number
}

/** Everything a preset needs to draw one frame. Reused every frame: never keep references to arrays across frames unless you copy. */
export interface VizFrame {
  /** 64 log-spaced bands (bass first), smoothed and auto-gained, 0..1. */
  bands: Float32Array
  /** Falling peak per band, 0..1 (>= bands[i]). */
  peaks: Float32Array
  /** Averages over the low (bands 0-5), mid (6-29) and high (30-63) ranges, 0..1. */
  bass: number
  mid: number
  treble: number
  /** Mean of all bands, 0..1. */
  energy: number
  /** True on the single frame where a bass onset (kick) was detected. */
  beat: boolean
  /** 1 right after a beat, decaying to 0 over ~300 ms. Great for pulses. */
  beatPulse: number
  /** Seconds since the visualizer was created (monotonic). Check `reducedMotion` before animating with it. */
  time: number
  /** Milliseconds since the previous frame (clamped to 64). */
  dt: number
  colors: VizColors
  /** Audio is playing and spectrum frames are arriving. */
  playing: boolean
  /** Rendering in a tiny slot (player bar). */
  mini: boolean
  /** User prefers reduced motion: avoid spinning/flashing, keep it calm. */
  reducedMotion: boolean
  /** Device pixel ratio of the backing store (the 2D context is already scaled by it). */
  dpr: number
}

export interface VizContext {
  /** The host's 2D canvas (already in the DOM). */
  canvas: HTMLCanvasElement
  /** The element wrapping the canvas (append your own canvas here only via `VizInstance.canvas`). */
  container: HTMLElement
  mini: boolean
  reducedMotion: boolean
}

export interface VizInstance {
  /**
   * Draw one frame. `g` is the host canvas' 2D context with the DPR transform already set
   * (draw in CSS pixels, 0..w x 0..h). Unless the preset sets `autoClear: false`, the canvas is
   * cleared before each call.
   */
  render(frame: VizFrame, g: CanvasRenderingContext2D, w: number, h: number): void
  /** Called after creation and whenever the size changes (CSS pixels + DPR). */
  resize?(w: number, h: number, dpr: number): void
  /** Release anything you allocated (WebGL programs, offscreen canvases, listeners). */
  destroy?(): void
  /**
   * Optional own canvas (e.g. for WebGL: `const c = document.createElement('canvas');
   * const gl = c.getContext('webgl2')`). When given, the host puts it in place of its 2D canvas,
   * sizes it (style 100% x 100%, backing store w*dpr x h*dpr before `resize`), and still calls
   * `render` with the (hidden) 2D context, which you can ignore.
   */
  canvas?: HTMLCanvasElement
}

export interface VisualizerPreset {
  /** Unique, kebab-case. Used in `?viz=<id>`, settings and the V-key cycle. */
  id: string
  name: string
  description: string
  /**
   * Where views should place it: 'strip' = a wide band along the bottom (default),
   * 'ring' = drawn around the cover art (the view puts the cover in the middle),
   * 'backdrop' = fills the whole background behind the content.
   */
  placement?: 'strip' | 'ring' | 'backdrop'
  /** Hide from pickers and the V cycle (e.g. the player-bar "mini" preset). */
  hidden?: boolean
  /** Set false to keep the previous frame (for trails / feedback effects). Default true. */
  autoClear?: boolean
  order?: number
  create(ctx: VizContext): VizInstance
}

export function defineVisualizer(p: VisualizerPreset): VisualizerPreset {
  return p
}
