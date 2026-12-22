<script lang="ts">
  import { Clapperboard, Play, Clock, Mic2 } from '@lucide/svelte'
  import type { StatsOverview } from '../../../api'
  import type { PluginApi } from '../../types'
  import { fmtLong } from '../../../util/format'
  import { openRecap, RANGE_LABEL } from './state.svelte'
  import { rollingPeriod } from './periods'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ range: string }> } = $props()

  let o = $state.raw<StatsOverview | null>(null)
  const range = $derived(settings.range as keyof typeof RANGE_LABEL)

  $effect(() => {
    const r = range
    let stale = false
    o = null
    api.invoke.stats.overview(r).then(
      (v) => { if (!stale) o = v },
      (e) => api.log('overview failed', e),
    )
    return () => { stale = true }
  })

  const open = () => openRecap(rollingPeriod(range))
</script>

<button class="card" onclick={open} aria-label="Open your listening recap">
  <span class="glow" aria-hidden="true"></span>
  <span class="l">
    <span class="eyebrow"><Clapperboard size={13} /> Recap</span>
    <span class="title">{RANGE_LABEL[range]} in music</span>
    {#if o && o.totalPlays > 0}
      <span class="facts">
        <span><Clock size={13} /> {fmtLong(o.totalListenedMs)}</span>
        {#if o.topArtists[0]}<span><Mic2 size={13} /> {o.topArtists[0].artist}</span>{/if}
      </span>
    {:else if o}
      <span class="facts dim">Nothing played in {rollingPeriod(range).noun} yet.</span>
    {:else}
      <span class="facts dim">Tallying…</span>
    {/if}
  </span>
  <span class="go"><Play size={16} fill="currentColor" /> Watch</span>
</button>

<style>
  .card { position: relative; overflow: hidden; display: flex; align-items: center; justify-content: space-between; gap: 18px; width: 100%; max-width: 560px; padding: 20px 22px; text-align: left; border-radius: var(--radius-lg); color: #fff; background: linear-gradient(120deg, hsl(268 70% 38%), hsl(330 75% 46%) 55%, hsl(24 90% 52%)); box-shadow: var(--shadow); transition: transform var(--t) var(--ease), box-shadow var(--t) var(--ease); }
  .card:hover { transform: translateY(-2px); box-shadow: var(--shadow-lg); }
  .glow { position: absolute; width: 220px; height: 220px; right: -60px; top: -90px; border-radius: 50%; background: radial-gradient(circle, rgb(255 255 255 / 0.35), transparent 65%); will-change: transform; contain: paint; pointer-events: none; animation: float 7s ease-in-out infinite alternate; }
  .l { position: relative; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .eyebrow { display: inline-flex; align-items: center; gap: 6px; font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; opacity: 0.8; }
  .title { font-family: var(--font-display); font-size: 22px; font-weight: 700; letter-spacing: -0.01em; }
  .facts { display: flex; gap: 14px; flex-wrap: wrap; font-size: 12.5px; opacity: 0.9; margin-top: 2px; }
  .facts span { display: inline-flex; align-items: center; gap: 5px; }
  .facts.dim { opacity: 0.7; }
  .go { position: relative; flex: none; display: inline-flex; align-items: center; gap: 6px; height: 36px; padding: 0 16px; border-radius: var(--radius-pill); background: rgb(255 255 255 / 0.95); color: #1a1030; font-weight: 700; font-size: 13px; }
  @keyframes float { to { transform: translate(-30px, 24px) scale(1.15); } }
  @media (prefers-reduced-motion: reduce) { .glow { animation: none; } .card { transition: none; } .card:hover { transform: none; } }
</style>
