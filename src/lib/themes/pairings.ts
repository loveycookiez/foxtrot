/**
 * Suggested visualizer + fullscreen style per theme ("pairs well with"). Purely a hint shown in
 * the Appearance popover and the What's new dialog; nothing is changed unless the user clicks
 * Apply. Ids that no longer exist are ignored by the callers, so this list can lag behind.
 */
import { layout } from '../stores/layout.svelte'
import { getVisualizer } from '../visualizers/registry'
import { getFsStyle } from '../fullscreen/registry'

export interface Pairing { viz?: string; fs?: string }

const PAIRINGS: Record<string, Pairing> = {
  foxfire: { viz: 'bars', fs: 'immersive' },
  daylight: { viz: 'wave', fs: 'split' },
  amoled: { viz: 'particles', fs: 'cinema' },
  arcade: { viz: 'led-matrix', fs: 'crt' },
  brutalist: { viz: 'oscilloscope', fs: 'poster' },
  'ember-forest': { viz: 'blob', fs: 'vinyl' },
  'glassmorphism-aurora': { viz: 'aurora', fs: 'liquid' },
  'high-contrast': { viz: 'bars', fs: 'simple' },
  'lofi-night': { viz: 'waterfall', fs: 'vinyl' },
  'midnight-glass': { viz: 'mirror-spectrum', fs: 'immersive' },
  monochrome: { viz: 'oscilloscope', fs: 'poster' },
  'nordic-frost': { viz: 'wave', fs: 'clock' },
  'ocean-deep': { viz: 'waterfall', fs: 'galaxy' },
  paper: { viz: 'wave', fs: 'poster' },
  sakura: { viz: 'particles', fs: 'karaoke' },
  synthwave: { viz: 'radial', fs: 'galaxy' },
  terminal: { viz: 'led-matrix', fs: 'crt' },
  'tokyo-neon': { viz: 'pulse-rings', fs: 'mosaic' },
  'vinyl-retro': { viz: 'vu-meters', fs: 'vinyl' },
}

/** The valid suggestion for a theme (only ids that exist), or null. */
export function pairingFor(themeId: string): { viz?: string; vizName?: string; fs?: string; fsName?: string } | null {
  const p = PAIRINGS[themeId]
  if (!p) return null
  const v = getVisualizer(p.viz)
  const f = getFsStyle(p.fs)
  if (!v && !f) return null
  return { viz: v?.id, vizName: v?.name, fs: f?.id, fsName: f?.name }
}

/** True when the user already uses the suggestion. */
export function pairingApplied(themeId: string): boolean {
  const p = pairingFor(themeId)
  if (!p) return true
  return (!p.viz || layout.d.vizStyle === p.viz) && (!p.fs || layout.d.fsStyle === p.fs)
}

export function applyPairing(themeId: string): boolean {
  const p = pairingFor(themeId)
  if (!p) return false
  layout.set({
    ...(p.viz ? { vizStyle: p.viz, vizEnabled: true } : {}),
    ...(p.fs ? { fsStyle: p.fs } : {}),
  })
  return true
}
