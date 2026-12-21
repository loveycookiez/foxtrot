<script lang="ts">
  import { Play, X, Clock, Mic2 } from '@lucide/svelte'
  import { stats, type StatsOverview } from '../api'
  import { pluginHost } from '../plugins/host.svelte'
  import { openRecap } from '../plugins/builtin/recap/state.svelte'
  import { yearEndYear, yearPeriod } from '../plugins/builtin/recap/periods'
  import { fmtLong } from '../util/format'

  const KEY = 'foxtrot.yearrecap.dismissed'
  /** QA: `?recapDate=2026-12-21` pretends it is that day (browser mock only). */
  const today = (() => {
    const q = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('recapDate') : null
    const m = q?.match(/^(\d{4})-(\d{2})-(\d{2})$/)
    return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : new Date()
  })()
  const year = yearEndYear(today)

  const readDismissed = (): number[] => {
    try { const v = JSON.parse(localStorage.getItem(KEY) ?? '[]'); return Array.isArray(v) ? v.filter((x) => typeof x === 'number') : [] } catch { return [] }
  }
  let dismissed = $state(readDismissed())
  let o = $state.raw<StatsOverview | null>(null)
  let pending = $state(false)

  const period = $derived(year ? yearPeriod(year, today) : null)
  const enabled = $derived(pluginHost.isEnabled('recap'))
  const running = $derived(pluginHost.statusOf('recap').running)
  const visible = $derived(!!period && !dismissed.includes(year!) && !!o && o.totalPlays > 0)

  $effect(() => {
    if (!period || dismissed.includes(year!)) return
    let stale = false
    stats.overview(period.range, period.from, period.to).then(
      (v) => { if (!stale) o = v },
      () => {},
    )
    return () => { stale = true }
  })

  function dismiss() {
    dismissed = [...dismissed, year!]
    try { localStorage.setItem(KEY, JSON.stringify(dismissed)) } catch { /* private mode */ }
  }

  function watch() {
    if (!period) return
    if (enabled && running) { openRecap(period); return }
    // The story is part of the Recap plugin: turn it on, and open it once it is running.
    pending = true
    if (!enabled) pluginHost.setEnabled('recap', true)
  }
  $effect(() => {
    if (pending && enabled && running && period) { pending = false; openRecap(period) }
  })
</script>

{#if visible && period && o}
  <section class="year" aria-label="Your {year} in music">
    <span class="rings" aria-hidden="true"></span>
    <button class="x" onclick={dismiss} aria-label="Dismiss for {year}" title="Dismiss for {year}"><X size={15} /></button>
    <div class="txt">
      <span class="eyebrow">Year in review</span>
      <h2 class="title">Your <b>{year}</b> in music</h2>
      <p class="facts">
        <span><Clock size={13} /> {fmtLong(o.totalListenedMs)}</span>
        {#if o.topArtists[0]}<span><Mic2 size={13} /> {o.topArtists[0].artist}</span>{/if}
      </p>
      {#if !enabled}<p class="note">Opening it turns on the Recap plugin.</p>{/if}
    </div>
    <button class="go" onclick={watch} disabled={pending}><Play size={15} fill="currentColor" /> {pending ? 'Opening' : 'Watch'}</button>
  </section>
{/if}

<style>
  .year { position: relative; overflow: hidden; display: flex; align-items: center; justify-content: space-between; gap: 18px; margin: 0 0 22px; padding: 22px 26px; border-radius: var(--radius-lg); color: #fff; border: var(--border-w) solid var(--border); background: linear-gradient(125deg, color-mix(in oklab, var(--accent) 70%, #06070b), color-mix(in oklab, var(--accent-2) 48%, #06070b)); box-shadow: var(--shadow); }
  .rings { position: absolute; right: -90px; top: -120px; width: 340px; height: 340px; border-radius: 50%; background: repeating-radial-gradient(circle, transparent 0 18px, rgb(255 255 255 / 0.1) 18px 20px); pointer-events: none; }
  .txt { position: relative; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .eyebrow { font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.14em; opacity: 0.78; }
  .title { margin: 0; font-family: var(--font-display); font-size: 26px; line-height: 1.1; font-weight: 700; letter-spacing: -0.02em; }
  .title b { font-weight: 800; font-variant-numeric: tabular-nums; }
  .facts { display: flex; flex-wrap: wrap; gap: 14px; margin: 4px 0 0; font-size: 12.5px; opacity: 0.92; }
  .facts span { display: inline-flex; align-items: center; gap: 5px; }
  .note { margin: 2px 0 0; font-size: 11.5px; opacity: 0.72; }
  .go { position: relative; flex: none; display: inline-flex; align-items: center; gap: 6px; height: 38px; padding: 0 18px; border-radius: var(--radius-pill); background: #fff; color: #14101c; font-weight: 700; font-size: 13px; transition: transform var(--t) var(--ease); }
  .go:hover:not(:disabled) { transform: translateY(-1px); }
  .go:disabled { opacity: 0.7; }
  .x { position: absolute; z-index: 1; top: 8px; right: 8px; width: 26px; height: 26px; display: grid; place-items: center; border-radius: 50%; color: #fff; opacity: 0.7; }
  .x:hover { opacity: 1; background: rgb(0 0 0 / 0.25); }
  @media (max-width: 560px) { .year { flex-direction: column; align-items: flex-start; } }
  @media (prefers-reduced-motion: reduce) { .go { transition: none; } .go:hover { transform: none; } }
</style>
