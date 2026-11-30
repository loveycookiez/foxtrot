import { Radio } from '@lucide/svelte'
import { definePlugin } from '../types'
import type { Track } from '../../api'

/**
 * When the last song of the queue starts (repeat off), quietly append a radio built from it,
 * so the music never stops. If playback still ends up stopped near the end of the queue, it
 * starts the radio right away as a fallback.
 */
export default definePlugin({
  id: 'endless-radio',
  name: 'Endless radio',
  description: 'When the queue runs out, keeps going with songs similar to the last one.',
  category: 'qol',
  icon: Radio,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'count', label: 'Songs to add each time', type: 'number', min: 5, max: 100, step: 5, default: 25 },
    { key: 'announce', label: 'Show a toast when songs are added', type: 'boolean', default: true },
  ],
  setup(api, settings) {
    let busy = false
    let filledFor: number | null = null
    let lastId: number | null = null
    let lastPos = 0
    let lastDur = 0
    const recent: number[] = [] // ids played this session, so a radio does not replay them at once

    const extend = async (seed: Track, playNow: boolean) => {
      if (busy) return
      busy = true
      try {
        const inQueue = new Set(api.player.queue.map((t) => t.id))
        const skip = new Set([...inQueue, ...recent])
        const want = Math.max(1, Math.round(settings.count))
        const pool = await api.invoke.radio.fromTrack(seed.id, want + skip.size + 10)
        if (api.signal.aborted) return
        let picked = pool.filter((t) => !skip.has(t.id)).slice(0, want)
        if (picked.length === 0) picked = pool.filter((t) => !inQueue.has(t.id)).slice(0, want)
        if (picked.length === 0) { api.log('radio returned nothing for', seed.title); return }
        if (playNow) await api.player.playTracks(picked, 0, 'radio')
        else await api.player.queueAdd(picked)
        if (settings.announce) api.toast.info(`Endless radio: ${picked.length} similar songs queued`)
      } catch (e) {
        api.log('radio failed', e)
      } finally {
        busy = false
      }
    }

    // Proactive: as soon as the last song of the queue starts, append more.
    api.watch(
      () => {
        const s = api.player.state
        return { id: s.current?.id ?? null, idx: s.queueIndex, len: s.queue.length, repeat: s.repeat }
      },
      ({ id, idx, len, repeat }) => {
        if (id === null) return
        if (id !== lastId) {
          lastId = id
          recent.push(id)
          if (recent.length > 200) recent.shift()
        }
        const isLast = idx !== null && idx >= len - 1
        if (!isLast) { filledFor = null; return }
        if (repeat !== 'off' || filledFor === id) return
        filledFor = id
        const cur = api.player.current
        if (cur) void extend(cur, false)
      },
    )

    // Fallback: playback stopped by itself right at the end of the last song.
    api.every(500, () => {
      const s = api.player.state
      if (s.status === 'playing') { lastPos = api.player.position; lastDur = api.player.duration; return }
      if (s.status !== 'stopped' || busy || lastId === null) return
      const nearEnd = lastDur > 0 && lastPos >= lastDur - 4000
      if (!nearEnd || s.repeat !== 'off') return
      const seed = s.current ?? s.queue[s.queue.length - 1]
      lastPos = 0
      if (seed) void extend(seed, true)
    })

    api.registerCommand({
      id: 'start',
      label: 'Start radio from the current song',
      icon: Radio,
      keywords: 'similar endless',
      run: async () => {
        const cur = api.player.current
        if (!cur) return api.toast.info('Nothing is playing')
        await extend(cur, false)
      },
    })
  },
})
