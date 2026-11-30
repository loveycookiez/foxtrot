import { Lightbulb } from '@lucide/svelte'
import { definePlugin } from '../types'
import { rx } from './shared/rx.svelte'
import { buildFacts, type Fact, type FirstPlay } from './song-trivia/facts'
import TriviaCard from './song-trivia/TriviaCard.svelte'

export interface TriviaView {
  trackId: number | null
  facts: Fact[]
  /** Increments to (re)show the card. */
  show: number
}

export default definePlugin({
  id: 'song-trivia',
  name: 'Song trivia',
  description: 'A small card with fun facts about what is playing: year, album, play count, when you first played it and its rank in your library.',
  category: 'stats',
  icon: Lightbulb,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'where', label: 'Show the card', type: 'select', default: 'fullscreen', options: [{ value: 'fullscreen', label: 'In fullscreen only' }, { value: 'always', label: 'Everywhere' }] },
    { key: 'auto', label: 'Pop up on every new song', description: 'Off: only when you ask for it with the shortcut or command.', type: 'boolean', default: true },
    { key: 'delay', label: 'Wait after a song starts', type: 'number', min: 0, max: 30, step: 1, unit: 's', default: 6 },
    { key: 'hold', label: 'Time per fact', type: 'number', min: 3, max: 20, step: 1, unit: 's', default: 7 },
    { key: 'count', label: 'Facts per song', type: 'number', min: 1, max: 6, step: 1, default: 3 },
    { key: 'hotkey', label: 'Show trivia now', type: 'hotkey', default: 'Alt+T' },
  ],
  setup(api, settings) {
    const view = rx<TriviaView>({ trackId: null, facts: [], show: 0 })
    // trackId -> first play + play count, filled lazily from the listening history.
    let firsts: Map<number, FirstPlay> | null = null
    let loading: Promise<void> | null = null

    const loadHistory = (): Promise<void> => {
      if (loading) return loading
      loading = (async () => {
        const map = new Map<number, FirstPlay>()
        try {
          const PAGE = 1000
          for (let off = 0; off < 6000; off += PAGE) {
            if (api.signal.aborted) return
            const rows = await api.invoke.stats.history(PAGE, off)
            for (const r of rows) {
              const id = r.track.id
              const cur = map.get(id)
              if (!cur) map.set(id, { first: r.playedAt, count: 1 })
              else { cur.count++; if (r.playedAt < cur.first) cur.first = r.playedAt }
            }
            if (rows.length < PAGE) break
          }
        } catch { /* no history: facts fall back to "added on" */ }
        firsts = map
      })()
      return loading
    }

    const compute = async (show: boolean): Promise<Fact[]> => {
      const t = api.player.current
      if (!t) return []
      const id = t.id
      await loadHistory()
      if (api.signal.aborted || api.player.current?.id !== id) return []
      const all = api.library.tracks
      const facts = buildFacts(api.player.current ?? t, all.length ? all : [t], firsts?.get(id))
      // Always lead with something about this song, then a shuffled-but-stable selection.
      const rot = id % Math.max(1, facts.length)
      const picked = facts.slice(rot).concat(facts.slice(0, rot)).slice(0, settings.count)
      view.value = { trackId: id, facts: picked, show: show ? view.value.show + 1 : view.value.show }
      return picked
    }

    api.watch(() => api.player.current?.id ?? null, (id) => {
      if (id === null) { view.value = { trackId: null, facts: [], show: view.value.show }; return }
      void compute(false).then(() => {
        if (!settings.auto || api.signal.aborted || api.player.current?.id !== id) return
        api.after(settings.delay * 1000, () => {
          if (api.player.current?.id === id && api.player.playing) void compute(true)
        })
      })
    })

    const now = () => { if (!api.player.current) { api.toast.info('Nothing is playing'); return } void compute(true).then((f) => {
      // The card only lives in fullscreen by default; elsewhere answer with a toast.
      if (f.length && settings.where === "fullscreen" && !api.app.fullscreen) api.toast.show(`${f[0].kicker}: ${f[0].text}`, { kind: "info", ms: 6000 })
    }) }
    api.registerCommand({ id: 'show', label: 'Song trivia: show facts about this song', icon: Lightbulb, keywords: 'trivia facts info rank first played', run: now })
    if (settings.hotkey) api.registerShortcut({ keys: settings.hotkey, label: 'Show song trivia', run: (e) => { e.preventDefault(); now() } })
    api.registerOverlay(TriviaCard, { view, hold: settings.hold, where: settings.where })
  },
})
