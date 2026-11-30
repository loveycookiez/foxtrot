import { player, on } from '../api'

export const BANDS = 64

/**
 * Shared spectrum feed. Visualizers call `acquire()` on mount and `release()` on unmount;
 * the backend analysis is switched on for the first one and off after the last one.
 * `target` is the most recent frame (not reactive, read from requestAnimationFrame loops).
 */
class SpectrumFeed {
  target = new Float32Array(BANDS)
  /** Timestamp (performance.now) of the last frame received. */
  lastAt = 0
  private refs = 0
  private unlisten: (() => void) | null = null
  private gen = 0

  acquire() {
    this.refs++
    if (this.refs !== 1) return
    const gen = ++this.gen
    void on('player:spectrum', (f) => {
      const n = Math.min(BANDS, f.length)
      for (let i = 0; i < n; i++) this.target[i] = f[i]
      this.lastAt = performance.now()
    }).then((un) => {
      if (gen === this.gen && this.refs > 0) this.unlisten = un
      else un()
    }).catch(() => { /* no backend */ })
    void player.setVisualizer(true).catch(() => { /* not implemented yet: stay silent */ })
  }

  release() {
    if (this.refs === 0) return
    this.refs--
    if (this.refs !== 0) return
    this.gen++
    this.unlisten?.()
    this.unlisten = null
    this.target.fill(0)
    void player.setVisualizer(false).catch(() => { /* ignore */ })
  }
}
export const spectrum = new SpectrumFeed()
