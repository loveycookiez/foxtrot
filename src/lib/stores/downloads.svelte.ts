import { downloads as api, on, type DownloadJob, type ToolsProgress, type ToolsStatus } from '../api'
import { guard, toasts } from './toasts.svelte'

const ACTIVE = ['queued', 'matching', 'downloading', 'processing']

class DownloadsStore {
  jobs = $state.raw<DownloadJob[]>([])
  tools = $state<ToolsStatus | null>(null)
  toolsProgress = $state<ToolsProgress | null>(null)
  toolsError = $state(false)

  get active() { return this.jobs.filter((j) => ACTIVE.includes(j.status)).length }
  get review() { return this.jobs.filter((j) => j.status === 'needsReview') }
  get badge() { return this.active + this.review.length }
  get toolsMissing() { return this.tools ? !this.tools.ytDlpVersion || !this.tools.ffmpegVersion : false }

  async init() {
    const l = await guard(api.listJobs())
    if (l) this.jobs = this.sort(l)
    await this.refreshTools()
    await on('download:job', (j) => {
      const prev = this.jobs.find((x) => x.id === j.id)
      this.jobs = this.sort(prev ? this.jobs.map((x) => (x.id === j.id ? j : x)) : [j, ...this.jobs])
      if (prev && prev.status !== j.status) {
        if (j.status === 'done') toasts.success(`Downloaded: ${j.request.track.title}`)
        else if (j.status === 'failed') toasts.error(`Download failed: ${j.request.track.title}${j.error ? ' (' + j.error + ')' : ''}`)
        else if (j.status === 'needsReview') toasts.push('info', `Needs review: ${j.request.track.title}`, 5000)
      }
    })
    await on('bridge:added', (r) => toasts.success(`Added from browser: ${r.title} (${r.count} track${r.count === 1 ? '' : 's'})`))
    await on('tools:progress', (p) => {
      this.toolsProgress = p
      if (p.progress >= 1 && p.tool === 'all') void this.refreshTools()
    })
  }

  private sort(l: DownloadJob[]) { return [...l].sort((a, b) => b.createdAt - a.createdAt) }

  async refreshTools() {
    try { this.tools = await api.toolsStatus(); this.toolsError = false } catch { this.toolsError = true }
  }

  async installTools() {
    this.tools = { ytDlpVersion: this.tools?.ytDlpVersion ?? null, ffmpegVersion: this.tools?.ffmpegVersion ?? null, installing: true }
    const r = await guard(api.toolsInstall(), 'Tools')
    if (r) { this.tools = r; this.toolsProgress = null; toasts.success('Tools are up to date') } else await this.refreshTools()
  }

  clearFinished() {
    this.jobs = this.jobs.filter((j) => ACTIVE.includes(j.status) || j.status === 'needsReview')
    return guard(api.clearFinished())
  }
}
export const dl = new DownloadsStore()
