import { library, on, type ScanStatus } from '../api'
import { guard } from './toasts.svelte'
import { lib } from './library.svelte'

const IDLE: ScanStatus = {
  phase: 'idle', filesSeen: 0, filesProcessed: 0, added: 0, updated: 0, grouped: 0, removed: 0, failed: 0,
  matchDone: 0, matchTotal: 0, matched: 0, current: null, unavailableFolders: [], needsFfmpeg: 0, skippedCloud: 0, lastScanAt: null,
}

/** Live state of the library scan / online matching (backend event `library:scan`). */
class ScanStore {
  status = $state<ScanStatus>({ ...IDLE })
  private started = false

  get running() { return this.status.phase !== 'idle' }
  get label(): string {
    const s = this.status
    if (s.phase === 'scanning') return `Scanning… ${s.filesSeen.toLocaleString()} files`
    if (s.phase === 'matching') return `Matching ${s.matchDone.toLocaleString()} / ${s.matchTotal.toLocaleString()}`
    return ''
  }
  /** 0..1 for the current phase, or null when unknown. */
  get progress(): number | null {
    const s = this.status
    if (s.phase === 'matching') return s.matchTotal ? Math.min(1, s.matchDone / s.matchTotal) : null
    if (s.phase === 'scanning') return s.filesSeen ? Math.min(1, s.filesProcessed / s.filesSeen) : null
    return null
  }

  async init() {
    if (this.started) return
    this.started = true
    const first = await library.scanStatus().catch(() => null)
    if (first) this.status = first
    await on('library:scan', (s) => {
      const was = this.status.phase
      this.status = s
      if (was !== 'idle' && s.phase === 'idle') void lib.load()
    })
  }

  async start(full = false) {
    const s = await guard(library.scan(full), 'Scan')
    if (s) this.status = s
  }
}
export const scan = new ScanStore()
