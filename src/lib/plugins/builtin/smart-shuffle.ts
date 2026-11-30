import { Shuffle } from '@lucide/svelte'
import { definePlugin } from '../types'
import type { Track } from '../../api'

const norm = (a: string | null | undefined) => (a ?? '').trim().toLowerCase()

/**
 * Shuffle that feels shuffled: after each song change (with shuffle on) the next songs of the
 * queue are rearranged so the same artist never plays back-to-back and songs you just heard
 * are pushed later. Only the upcoming songs move, never the current one.
 */
export default definePlugin({
  id: 'smart-shuffle',
  name: 'Smart shuffle',
  description: 'With shuffle on, avoids the same artist twice in a row and songs you just played.',
  category: 'qol',
  icon: Shuffle,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'window', label: 'Songs ahead to arrange', type: 'number', min: 4, max: 40, step: 1, default: 15 },
    { key: 'remember', label: 'Recently played to avoid', type: 'number', min: 0, max: 100, step: 5, default: 30 },
    { key: 'maxMoves', label: 'Max reorder steps per song', type: 'number', min: 1, max: 30, step: 1, default: 10 },
  ],
  setup(api, settings) {
    const recent: number[] = [] // ids, oldest first
    let lastId: number | null = null
    let running = false
    let pending = false
    let wasShuffle = false

    /** Greedy stable arrangement of `items`: first the ones that fit, keeping the shuffle order. */
    const arrange = (items: Track[], prevArtist: string, recentSet: Set<number>): Track[] => {
      const rest = items.slice()
      const out: Track[] = []
      let prev = prevArtist
      while (rest.length) {
        let i = rest.findIndex((t) => norm(t.artist) !== prev && !recentSet.has(t.id))
        if (i < 0) i = rest.findIndex((t) => norm(t.artist) !== prev)
        if (i < 0) i = 0
        const [t] = rest.splice(i, 1)
        out.push(t)
        prev = norm(t.artist)
      }
      return out
    }

    const run = async () => {
      if (running) { pending = true; return }
      running = true
      try {
        const s = api.player.state
        const idx = s.queueIndex
        const cur = s.current
        if (!s.shuffle || idx === null || !cur || s.status === 'stopped') return
        const base = idx + 1
        const end = Math.min(s.queue.length, base + Math.max(2, Math.round(settings.window)))
        if (end - base < 2) return
        const upcoming = s.queue.slice(base, end)
        const recentSet = new Set(recent.slice(-Math.max(0, Math.round(settings.remember))))
        recentSet.add(cur.id)
        const target = arrange(upcoming, norm(cur.artist), recentSet)

        // Turn the target into queueMove steps on a local copy, bounded so we never hammer the backend.
        const local = upcoming.slice()
        const moves: [number, number][] = []
        for (let i = 0; i < target.length && moves.length < settings.maxMoves; i++) {
          if (local[i] === target[i]) continue
          const j = local.indexOf(target[i], i)
          if (j < 0) break
          moves.push([base + j, base + i])
          local.splice(i, 0, local.splice(j, 1)[0])
        }
        const startId = cur.id
        for (const [from, to] of moves) {
          // abort if the user changed song / turned shuffle off meanwhile
          if (api.signal.aborted || api.player.current?.id !== startId || !api.player.state.shuffle) return
          await api.invoke.player.queueMove(from, to)
        }
      } catch (e) {
        api.log('reorder failed', e)
      } finally {
        running = false
        if (pending) { pending = false; schedule() }
      }
    }

    let timer: (() => void) | null = null
    const schedule = () => {
      timer?.()
      timer = api.after(700, () => void run())
    }

    api.watch(
      () => ({ id: api.player.current?.id ?? null, shuffle: api.player.state.shuffle }),
      ({ id, shuffle }) => {
        if (id !== null && id !== lastId) {
          lastId = id
          recent.push(id)
          if (recent.length > 300) recent.shift()
          if (shuffle) schedule()
        } else if (shuffle && !wasShuffle) schedule()
        wasShuffle = shuffle
      },
    )

    api.registerCommand({
      id: 'now',
      label: 'Smart shuffle: rearrange the upcoming songs now',
      icon: Shuffle,
      run: async () => {
        if (!api.player.state.shuffle) return api.toast.info('Turn shuffle on first')
        await run()
        api.toast.info('Upcoming songs rearranged')
      },
    })
  },
})
