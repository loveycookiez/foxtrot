import { PartyPopper } from '@lucide/svelte'
import { definePlugin } from '../types'
import { rx } from './shared/rx.svelte'
import PartyBar from './party-mode/PartyBar.svelte'
import PartyOverlay from './party-mode/PartyOverlay.svelte'

export interface PartyView {
  on: boolean
  /** The big-screen view is open. */
  big: boolean
  /** Increments on every track change while the party runs (drives the confetti). */
  burst: number
}

export default definePlugin({
  id: 'party-mode',
  name: 'Party mode',
  description: 'A big-screen view that shows what is playing and what is up next, confetti on every new song, and no skipping back.',
  category: 'fun',
  icon: PartyPopper,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'hotkey', label: 'Toggle party mode', type: 'hotkey', default: 'Ctrl+Shift+P' },
    { key: 'bigScreen', label: 'Open the big-screen view when the party starts', type: 'boolean', default: true },
    { key: 'confetti', label: 'Confetti on every new song', type: 'boolean', default: true },
    { key: 'upNext', label: 'Songs shown in "Up next"', type: 'number', min: 2, max: 8, step: 1, default: 5 },
    { key: 'lockBack', label: 'Disable skipping back', description: 'Guests cannot go back to the previous song. Restarting the current song still works.', type: 'boolean', default: true },
    { key: 'suggestFade', label: 'Suggest a crossfade', description: 'Offers to turn on a 4 second crossfade when the party starts, so songs blend.', type: 'boolean', default: true },
    { key: 'fullscreen', label: 'Go fullscreen with the big-screen view', type: 'boolean', default: false },
  ],
  setup(api, settings) {
    const view = rx<PartyView>({ on: false, big: false, burst: 0 })
    let lastIdx: number | null = null
    let lastId: number | null = null
    let reverting = false
    let wentFs = false

    const set = (p: Partial<PartyView>) => { view.value = { ...view.value, ...p } }

    const suggestFade = async () => {
      if (!settings.suggestFade) return
      try {
        const s = await api.invoke.settings.get()
        if (api.signal.aborted || s.crossfadeMs > 0) return
        api.toast.show('Parties sound better with a crossfade.', {
          kind: 'info',
          ms: 9000,
          action: {
            label: 'Set 4 s',
            run: () => {
              void api.invoke.settings.get()
                .then((cur) => api.invoke.settings.update({ ...cur, crossfadeMs: 4000 }))
                .then(() => api.toast.success('Crossfade set to 4 seconds'))
                .catch(() => api.toast.error('Could not change the crossfade'))
            },
          },
        })
      } catch { /* settings unavailable */ }
    }

    const start = () => {
      if (view.value.on) return
      lastIdx = api.player.state.queueIndex
      lastId = api.player.current?.id ?? null
      set({ on: true, big: settings.bigScreen })
      if (settings.bigScreen && settings.fullscreen) { wentFs = true; void api.app.setFullscreen(true).catch(() => {}) }
      api.toast.show('Party mode on', { kind: 'success', ms: 2200 })
      void suggestFade()
    }
    const stop = () => {
      if (!view.value.on) return
      set({ on: false, big: false })
      if (wentFs) { wentFs = false; void api.app.setFullscreen(false).catch(() => {}) }
      api.toast.info('Party mode off')
    }
    const toggle = () => (view.value.on ? stop() : start())
    const showBig = () => { if (view.value.on) set({ big: true }) }

    // Confetti on each new song; also block a step backwards in the queue.
    api.watch(() => [api.player.current?.id ?? null, api.player.state.queueIndex] as const, ([id, idx]) => {
      if (!view.value.on) return
      const prevIdx = lastIdx
      const prevId = lastId
      lastIdx = idx
      lastId = id
      if (id === null || id === prevId) return
      if (reverting) { reverting = false; return }
      if (settings.lockBack && prevIdx !== null && idx !== null && (idx === prevIdx - 1 || (idx === prevIdx && api.player.state.queue[idx + 1]?.id === prevId)) && api.player.state.repeat !== 'one') {
        reverting = true
        api.after(3000, () => { reverting = false }) // never leave the flag stuck if next() fails
        api.toast.show('Skipping back is locked in party mode', { kind: 'info', ms: 2000 })
        void api.player.next()
        return
      }
      if (settings.confetti) set({ burst: view.value.burst + 1 })
    })

    api.registerOverlay(PartyOverlay, { view, upNext: settings.upNext, stop, hide: () => set({ big: false }) })
    api.registerPlayerBarItem(PartyBar, { view, toggle, showBig }, { side: 'right', order: 10 })
    api.registerCommand({ id: 'toggle', label: 'Party mode: toggle', icon: PartyPopper, keywords: 'party confetti guests big screen', run: toggle })
    api.registerCommand({ id: 'big', label: 'Party mode: open big-screen view', keywords: 'party up next guests tv', run: () => { if (!view.value.on) start(); else showBig() } })
    if (settings.hotkey) api.registerShortcut({ keys: settings.hotkey, label: 'Toggle party mode', run: (e) => { e.preventDefault(); toggle() } })
    // While the lock is on, swallow the common "previous track" keys too, so nothing flickers.
    if (settings.lockBack) {
      api.registerShortcut({
        keys: 'Ctrl+ArrowLeft', label: 'Previous track (locked in party mode)',
        run: (e) => { if (view.value.on) { e.preventDefault(); e.stopPropagation(); api.toast.show('Skipping back is locked in party mode', { kind: 'info', ms: 1600 }) } },
      })
    }

    return () => { if (view.value.on) view.value = { on: false, big: false, burst: 0 } }
  },
})
