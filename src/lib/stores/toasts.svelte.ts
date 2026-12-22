import { errMsg } from '../api'

export interface Toast { id: number; kind: 'info' | 'success' | 'error'; msg: string; action?: { label: string; run: () => void } }

class Toasts {
  items = $state<Toast[]>([])
  private n = 0
  push(kind: Toast['kind'], msg: string, ms = 4200, action?: Toast['action']) {
    const id = ++this.n
    // a repeated message replaces the one already shown instead of stacking
    const rest = this.items.filter((t) => t.kind !== kind || t.msg !== msg)
    this.items = [...rest.slice(-4), { id, kind, msg, action }]
    if (ms > 0) setTimeout(() => this.dismiss(id), ms)
  }
  info(m: string) { this.push('info', m) }
  success(m: string) { this.push('success', m) }
  error(m: string) { this.push('error', m, 6000) }
  dismiss(id: number) { this.items = this.items.filter((t) => t.id !== id) }
}
export const toasts = new Toasts()

/** Await a promise; surface rejection as an error toast and resolve undefined, never throw. */
export async function guard<T>(p: Promise<T>, prefix = ''): Promise<T | undefined> {
  try {
    return await p
  } catch (e) {
    const m = errMsg(e)
    toasts.error(prefix ? `${prefix}: ${m}` : m)
    return undefined
  }
}
