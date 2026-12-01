import { updatesApi, on, type UpdateStatus } from '../api'
import { guard } from './toasts.svelte'
import { settings } from './settings.svelte'

const IDLE: UpdateStatus = { phase: 'idle', available: null, skippedVersion: null, lastCheckAt: null, lastError: null, progress: 0 }

/** Quiet update state (backend event `updates:status`). Never installs by itself. */
class UpdatesStore {
  status = $state<UpdateStatus>({ ...IDLE })
  /** Versions the user hid with "Later" this session. */
  private dismissedVersions = $state<string[]>([])
  private started = false

  get available() { return this.status.available }
  get busy() { return this.status.phase === 'downloading' || this.status.phase === 'installing' }
  get showNotice(): boolean {
    const a = this.status.available
    return !!a && settings.value.checkUpdates && a.version !== this.status.skippedVersion && !this.dismissedVersions.includes(a.version)
  }

  async init() {
    if (this.started) return
    this.started = true
    const first = await updatesApi.status().catch(() => null)
    if (first) this.status = first
    await on('updates:status', (s) => { this.status = s })
  }

  later() { const a = this.status.available; if (a) this.dismissedVersions = [...this.dismissedVersions, a.version] }
  async check() { const s = await guard(updatesApi.check(), 'Update check'); if (s) this.status = s }
  async install() { await guard(updatesApi.install(), 'Update') }
  async skip(version: string | null) { const s = await guard(updatesApi.skip(version), 'Update'); if (s) this.status = s }
}
export const updates = new UpdatesStore()
