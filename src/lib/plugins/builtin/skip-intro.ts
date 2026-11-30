import { FastForward } from '@lucide/svelte'
import { definePlugin } from '../types'
import { fmtTime } from '../../util/format'
import { rx } from './shared/rx.svelte'
import SkipButton from './skip-intro/SkipButton.svelte'

/**
 * Remembers, per track, the moment where the intro ends. Mark it once (hotkey, button or command);
 * the next time that track starts it jumps straight there.
 */
export default definePlugin({
  id: 'skip-intro',
  name: 'Skip intro',
  description: 'Mark where a song really starts. Next time it plays, Foxtrot jumps straight to that point.',
  category: 'qol',
  icon: FastForward,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'markKey', label: 'Mark "skip intro here"', type: 'hotkey', default: 'Alt+I' },
    { key: 'leadIn', label: 'Land slightly before the mark', description: 'Gives the music a moment to breathe.', type: 'number', min: 0, max: 3, step: 0.25, unit: 's', default: 0.5 },
    { key: 'announce', label: 'Show a toast when skipping', type: 'boolean', default: false },
    { key: 'button', label: 'Show the player bar button', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    const KEY = 'points'
    const points: Record<string, number> = { ...api.storage.get<Record<string, number>>(KEY, {}) }
    const view = rx<{ id: number | null; point: number | null }>({ id: null, point: null })

    const save = () => {
      const keys = Object.keys(points)
      if (keys.length > 800) for (const k of keys.slice(0, keys.length - 800)) delete points[k]
      api.storage.set(KEY, { ...points })
    }
    const refresh = () => {
      const id = api.player.current?.id ?? null
      view.value = { id, point: id !== null && points[id] !== undefined ? points[id] : null }
    }

    let handled: number | null = null
    let changedAt = Date.now()

    const tryApply = () => {
      const t = api.player.current
      if (!t || handled === t.id) return
      const p = points[t.id]
      if (p === undefined) { handled = t.id; return }
      const pos = api.player.position
      const dur = api.player.duration || t.durationMs
      if (api.player.state.status === 'loading') return
      if (pos < 5000) {
        handled = t.id
        if (p > pos + 800 && p < dur - 4000) {
          const target = Math.max(0, p - Math.round(settings.leadIn * 1000))
          void api.player.seek(target)
          if (settings.announce) api.toast.show(`Skipped intro to ${fmtTime(target)}`, { kind: 'info', ms: 1800 })
        }
      } else if (Date.now() - changedAt > 2500) {
        handled = t.id // the user resumed mid-song; leave it alone
      }
    }

    const mark = () => {
      const t = api.player.current
      if (!t) { api.toast.info('Nothing is playing'); return }
      const pos = Math.round(api.player.position)
      if (pos < 1000) { api.toast.info('Play a few seconds first, then mark where the intro ends'); return }
      points[t.id] = pos
      handled = t.id
      save(); refresh()
      api.toast.show(`Intro skip set at ${fmtTime(pos)} for "${t.title}"`, { kind: 'success', ms: 2800 })
    }
    const clear = (id?: number) => {
      const tid = id ?? api.player.current?.id
      if (tid === undefined || points[tid] === undefined) { api.toast.info('No skip point on this track'); return }
      delete points[tid]
      save(); refresh()
      api.toast.info('Skip point removed')
    }
    const skipNow = () => {
      const p = view.value.point
      if (p !== null && api.player.position < p) void api.player.seek(p)
    }

    api.watch(() => api.player.current?.id ?? null, () => { handled = null; changedAt = Date.now(); refresh(); tryApply() })
    api.watch(() => Math.floor(api.player.position / 250), tryApply)

    api.registerCommand({ id: 'mark', label: 'Skip intro: mark the intro end here', icon: FastForward, keywords: 'intro skip mark', run: mark })
    api.registerCommand({ id: 'clear', label: 'Skip intro: forget this track\'s skip point', keywords: 'intro skip remove clear', run: () => clear() })
    api.registerCommand({ id: 'now', label: 'Skip intro: jump to the skip point now', keywords: 'intro skip', run: skipNow })
    if (settings.markKey) api.registerShortcut({ keys: settings.markKey, label: 'Mark "skip intro here"', run: (e) => { e.preventDefault(); mark() } })
    api.registerTrackMenuItem({
      label: 'Forget intro skip point',
      icon: FastForward,
      when: (ts) => ts.length === 1 && points[ts[0].id] !== undefined,
      action: (ts) => clear(ts[0].id),
    })
    if (settings.button) api.registerPlayerBarItem(SkipButton, { view, mark, clear, skipNow }, { side: 'right', order: 30 })
    refresh()
  },
})
