<script lang="ts">
  import { Play, Shuffle, Heart, RefreshCw } from '@lucide/svelte'
  import type { Track } from '../../../api'
  import type { PluginApi } from '../../types'
  import Cover from '../../../components/Cover.svelte'
  import { fmtAgo } from '../../../util/format'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ days: number; minPlays: number; count: number }> } = $props()

  let all = $state.raw<Track[]>([])
  let loaded = $state(false)
  let seed = $state(0)
  let stale = false

  async function load() {
    try {
      const list = await api.library.list({ favoritesOnly: false, sort: 'playCount', limit: 600 })
      if (stale || api.signal.aborted) return
      all = list
    } catch (e) {
      api.log('load failed', e)
      all = []
    }
    loaded = true
  }

  $effect(() => {
    stale = false
    void load()
    const off = api.on('library:changed', () => { void load() })
    return () => { stale = true; off() }
  })

  /** Forgotten loved songs, most-loved first, with a stable shuffle among near-equals so "refresh" shows new ones. */
  const picks = $derived.by(() => {
    seed
    const cutoff = Date.now() - settings.days * 86400000
    const pool = all.filter((t) => t.lastPlayed !== null && t.lastPlayed < cutoff && (t.favorite || t.playCount >= settings.minPlays))
    const scored = pool.map((t) => ({ t, s: Math.log2(2 + t.playCount) + (t.favorite ? 2 : 0) + Math.random() * 2.5 }))
    scored.sort((a, b) => b.s - a.s)
    return scored.slice(0, settings.count).map((x) => x.t)
  })

  const play = (i: number) => void api.player.playTracks(picks, i, 'Rediscover')
  const shuffle = () => {
    const a = [...picks]
    for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [a[i], a[j]] = [a[j], a[i]] }
    void api.player.playTracks(a, 0, 'Rediscover')
  }
</script>

{#if !loaded}
  <p class="note">Digging through your library…</p>
{:else if !picks.length}
  <p class="note">Nothing has gone quiet for {settings.days}+ days. Your favourites are all in rotation.</p>
{:else}
  <div class="bar">
    <span class="hint">Loved once, quiet for {settings.days}+ days</span>
    <div class="acts">
      <button class="icon-btn sm" onclick={() => (seed += 1)} aria-label="Show different songs" title="Show different songs"><RefreshCw size={14} /></button>
      <button class="pill" onclick={shuffle}><Shuffle size={13} /> Shuffle all</button>
    </div>
  </div>
  <div class="row">
    {#each picks as t, i (t.id)}
      <button class="card" style:--i={i} onclick={() => play(i)} title="Play {t.title}">
        <div class="art">
          <Cover path={t.coverPath} title={t.title} fill radius={12} />
          <span class="play"><Play size={18} fill="currentColor" /></span>
          {#if t.favorite}<span class="fav"><Heart size={11} fill="currentColor" /></span>{/if}
        </div>
        <span class="t">{t.title}</span>
        <span class="a">{t.artist}</span>
        <span class="ago">{fmtAgo(t.lastPlayed)}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .note { margin: 0; color: var(--text-3); font-size: 13px; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin: -4px 0 10px; }
  .hint { color: var(--text-3); font-size: 12.5px; }
  .acts { display: flex; align-items: center; gap: 6px; }
  .pill { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 12px; border-radius: var(--radius-pill); background: var(--accent-soft); color: var(--accent); font-size: 12.5px; font-weight: 600; }
  .pill:hover { background: var(--accent-glow); }
  .row { display: flex; gap: 14px; overflow-x: auto; padding: 4px 2px 12px; scroll-snap-type: x proximity; }
  .card { flex: none; width: 132px; display: flex; flex-direction: column; gap: 2px; text-align: left; scroll-snap-align: start; animation: pop 320ms var(--ease) both; animation-delay: calc(var(--i) * 35ms); }
  .art { position: relative; margin-bottom: 6px; transition: transform var(--t) var(--ease); }
  .card:hover .art { transform: translateY(-3px); }
  .play { position: absolute; right: 8px; bottom: 8px; width: 34px; height: 34px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent, #fff); opacity: 0; transform: translateY(6px) scale(0.9); transition: opacity var(--t), transform var(--t) var(--ease); box-shadow: var(--shadow-sm); }
  .card:hover .play, .card:focus-visible .play { opacity: 1; transform: none; }
  .fav { position: absolute; left: 8px; top: 8px; width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; background: rgb(0 0 0 / 0.5); color: var(--accent); backdrop-filter: blur(6px); }
  .t { font-size: 13px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .a { font-size: 12px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ago { font-size: 11px; color: var(--text-3); }
  @keyframes pop { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .card { animation: none; } .art, .play { transition: none; } .card:hover .art { transform: none; } }
</style>
