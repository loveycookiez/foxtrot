<script lang="ts">
  import { X, ChevronLeft, ChevronRight, ChevronDown, Flame, Play } from '@lucide/svelte'
  import type { MonthStat, PeriodCompare, StatsOverview } from '../../../api'
  import type { PluginApi } from '../../types'
  import Cover from '../../../components/Cover.svelte'
  import { fmtLong, plural } from '../../../util/format'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'
  import { recapUi, WEEKDAYS, argMax, hourLabel, persona } from './state.svelte'
  import { MONTH_NAMES, allTimePeriod, busiestMonth, choices, monthPeriod, oneSentence, pctChange, rollingPeriod, type Period } from './periods'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ autoAdvance: boolean; slideSeconds: number }> } = $props()

  const reduced = prefersReducedMotion()

  type Kind = 'intro' | 'minutes' | 'artist' | 'track' | 'genres' | 'months' | 'rhythm' | 'compare' | 'sentence' | 'outro' | 'empty'
  /** Every slide is a different mix of the theme's own accent colours, so the story follows the theme. */
  const g = (a: string, pa: number, b: string, pb: number, base = '#06070b', ang = 160) =>
    `linear-gradient(${ang}deg, color-mix(in oklab, ${a} ${pa}%, ${base}), color-mix(in oklab, ${b} ${pb}%, ${base}))`
  const BG: Record<Kind, string> = {
    intro: g('var(--accent)', 78, 'var(--accent-2)', 52),
    minutes: g('var(--accent)', 34, 'var(--accent)', 62, '#05080f', 170),
    artist: g('var(--accent-2)', 66, 'var(--accent)', 44, '#0a0508'),
    track: g('var(--accent)', 22, 'var(--accent-2)', 40, '#05090a', 150),
    genres: g('var(--accent-2)', 30, 'var(--accent)', 58, '#07050b', 175),
    months: g('var(--accent)', 50, 'var(--accent)', 28, '#05070b', 165),
    rhythm: g('var(--accent)', 70, 'var(--accent-2)', 30, '#0b0605'),
    compare: g('var(--accent-2)', 44, 'var(--accent)', 66, '#06070b', 155),
    sentence: g('var(--accent)', 60, 'var(--accent-2)', 60, '#08060a', 145),
    outro: g('var(--accent)', 30, 'var(--accent-2)', 55, '#05060a', 170),
    empty: g('var(--text-3)', 30, 'var(--text-3)', 14, '#07070b'),
  }

  let o = $state.raw<StatsOverview | null>(null)
  let cmp = $state.raw<PeriodCompare | null>(null)
  let monthStats = $state.raw<MonthStat[]>([])
  let failed = $state(false)
  let idx = $state(0)
  let elapsed = $state(0)
  let held = $state(false)
  let picking = $state(false)

  const period = $derived(recapUi.period)
  const isYear = $derived(period.kind === 'year')
  const slideMs = $derived(Math.max(3, Number(settings.slideSeconds) || 6) * 1000)
  const auto = $derived(settings.autoAdvance && !reduced && !picking)

  // ---- loading
  // Months (for the picker and the "busiest month" bars) load once per opening.
  $effect(() => {
    if (!recapUi.open) return
    let stale = false
    api.invoke.stats.months().then(
      (m) => { if (!stale) monthStats = m },
      (e) => api.log('months failed', e),
    )
    return () => { stale = true }
  })

  // Overview + comparison reload whenever the story opens or the period changes.
  $effect(() => {
    if (!recapUi.open) return
    const p = period
    let stale = false
    o = null
    cmp = null
    failed = false
    idx = 0
    elapsed = 0
    api.invoke.stats.overview(p.range, p.from, p.to).then(
      (v) => { if (!stale) o = v },
      (e) => { api.log('overview failed', e); if (!stale) failed = true },
    )
    const w = p.from ? { from: p.from, to: p.to ?? p.from } : p.window
    if (w) {
      api.invoke.stats.compare(w.from, w.to, p.prev?.from, p.prev?.to).then(
        (c) => { if (!stale) cmp = c },
        (e) => api.log('compare failed', e),
      )
    }
    return () => { stale = true }
  })

  const minutes = $derived(o ? Math.round(o.totalListenedMs / 60000) : 0)
  const prevMinutes = $derived(cmp ? Math.round(cmp.prevListenedMs / 60000) : 0)
  const change = $derived(cmp && o ? pctChange(o.totalListenedMs, cmp.prevListenedMs) : null)
  const topArtist = $derived(o?.topArtists[0] ?? null)
  const topTrack = $derived(o?.topTracks[0] ?? null)
  const genres = $derived((o?.topGenres ?? []).slice(0, 5))
  const genreMax = $derived(Math.max(1, ...genres.map((x) => x[1])))
  const hour = $derived(o ? argMax(o.byHour) : 0)
  const wday = $derived(o ? argMax(o.byWeekday) : 0)
  const hourMax = $derived(Math.max(1, ...(o?.byHour ?? [1])))
  const who = $derived(persona(hour))
  const hoursStr = $derived(o ? fmtLong(o.totalListenedMs) : '')
  const skipRate = $derived(o && o.totalPlays + o.totalSkips > 0 ? Math.round((o.totalSkips / (o.totalPlays + o.totalSkips)) * 100) : 0)
  const activeDays = $derived(o ? o.byDay.filter((d) => d.listenedMs > 0).length : 0)
  const showCurrentStreak = $derived(period.kind === 'rolling' || period.kind === 'all')

  /** Per-month bars for a calendar year, when at least two months have listening. */
  const monthBars = $derived.by(() => {
    if (!isYear || !period.year) return []
    const y = period.year
    const bars = Array.from({ length: 12 }, (_, m) => ({ m, ms: monthStats.find((x) => x.month === `${y}-${String(m + 1).padStart(2, '0')}`)?.listenedMs ?? 0 }))
    return bars.filter((b) => b.ms > 0).length >= 2 ? bars : []
  })
  const monthMax = $derived(Math.max(1, ...monthBars.map((b) => b.ms)))
  const busiest = $derived(busiestMonth(monthStats, period))

  const compareUseful = $derived(
    !!cmp && !!period.prev && (cmp.prevPlays > 0 || (cmp.hasEarlierHistory && cmp.discovered > 0)),
  )
  const topArtistChanged = $derived(!!cmp?.prevTopArtist && !!topArtist && cmp.prevTopArtist !== topArtist.artist)

  const sentence = $derived(
    o && o.totalPlays
      ? oneSentence({
          noun: period.noun,
          minutes,
          topArtist: topArtist?.artist ?? null,
          topGenre: genres[0]?.[0] ?? null,
          topTrack: topTrack?.track.title ?? null,
          personaName: who.name,
          busiest: monthBars.length ? (busiest?.name ?? null) : null,
          change,
          discovered: cmp?.discovered ?? 0,
          hasEarlierHistory: cmp?.hasEarlierHistory ?? false,
          isYear,
        })
      : '',
  )

  const kinds = $derived.by<Kind[]>(() => {
    if (!o) return []
    if (o.totalPlays === 0) return ['empty']
    const k: Kind[] = ['intro', 'minutes']
    if (o.topArtists.length) k.push('artist')
    if (o.topTracks.length) k.push('track')
    if (o.topGenres.length) k.push('genres')
    if (monthBars.length) k.push('months')
    k.push('rhythm')
    if (compareUseful) k.push('compare')
    k.push('sentence', 'outro')
    return k
  })
  const kind = $derived(kinds[idx] ?? 'intro')

  // The comparison and month data may arrive after the overview: keep the viewer on the same slide.
  let lastKind: Kind | null = null
  $effect(() => {
    const ks = kinds
    if (lastKind && ks[idx] !== lastKind) {
      const at = ks.indexOf(lastKind)
      if (at >= 0) idx = at
    }
  })
  $effect(() => { lastKind = kinds[idx] ?? null })

  // ---- timer
  $effect(() => {
    if (!recapUi.open || !o || !auto) return
    let raf = 0
    let last = performance.now()
    const loop = (t: number) => {
      const dt = Math.min(100, t - last)
      last = t
      if (!held && !document.hidden) {
        elapsed += dt
        if (elapsed >= slideMs) {
          if (idx < kinds.length - 1) { idx += 1; elapsed = 0 } else elapsed = slideMs
        }
      }
      raf = requestAnimationFrame(loop)
    }
    raf = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(raf)
  })

  function go(d: number) {
    const n = idx + d
    if (n < 0 || n >= kinds.length) { if (n >= kinds.length) elapsed = slideMs; return }
    idx = n
    elapsed = 0
  }
  const close = () => { picking = false; recapUi.open = false }
  function choose(p: Period) { picking = false; recapUi.period = p }

  $effect(() => {
    if (!recapUi.open) return
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return
      let hit = true
      if (e.key === 'Escape') { if (picking) picking = false; else close() }
      else if (picking) hit = false
      else if (e.key === 'ArrowRight' || e.key === 'PageDown') go(1)
      else if (e.key === 'ArrowLeft' || e.key === 'PageUp') go(-1)
      else hit = false
      if (hit) { e.preventDefault(); e.stopImmediatePropagation() }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  })

  // ---- period picker
  const today = new Date()
  const picks = $derived(choices(monthStats, today))
  const rolling: Period[] = [rollingPeriod('week'), rollingPeriod('month'), rollingPeriod('year'), allTimePeriod()]
  const thisMonth = monthPeriod(today.getFullYear(), today.getMonth(), today)
  const pastMonths = $derived(picks.months.filter((m) => m.id !== thisMonth.id).slice(0, 24))

  /** Animates a number up from zero. Respects reduced motion (sets the final value at once). */
  function countUp(node: HTMLElement, v: number) {
    let raf = 0
    const fmt = (n: number) => Math.round(n).toLocaleString()
    const run = (to: number) => {
      cancelAnimationFrame(raf)
      if (reduced) { node.textContent = fmt(to); return }
      const t0 = performance.now()
      const step = (t: number) => {
        const p = Math.min(1, (t - t0) / 1400)
        node.textContent = fmt(to * (1 - Math.pow(1 - p, 3)))
        if (p < 1) raf = requestAnimationFrame(step)
      }
      raf = requestAnimationFrame(step)
    }
    run(v)
    return { update: run, destroy: () => cancelAnimationFrame(raf) }
  }
</script>

{#if recapUi.open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={(e) => { if (e.target === e.currentTarget) close() }}>
    <div class="phone" role="dialog" tabindex="-1" aria-modal="true" aria-label="Listening recap" style:background={BG[kind]} onpointerdown={() => (held = true)} onpointerup={() => (held = false)} onpointercancel={() => (held = false)} onpointerleave={() => (held = false)}>
      <div class="bars" aria-hidden="true">
        {#each kinds as _, i}
          <span class="seg"><i style:width="{i < idx ? 100 : i === idx ? (auto ? (elapsed / slideMs) * 100 : 100) : 0}%"></i></span>
        {/each}
      </div>
      <button class="x" onclick={close} aria-label="Close recap"><X size={18} /></button>
      <button class="period" onclick={() => (picking = !picking)} aria-haspopup="listbox" aria-expanded={picking} aria-label="Change period, now {period.label}">
        {period.label} <ChevronDown size={14} />
      </button>

      {#if failed}
        <div class="slide"><p class="big">Could not load your stats.</p><p class="sub">Try again in a moment.</p></div>
      {:else if !o}
        <div class="slide"><p class="sub">Tallying {period.noun}…</p></div>
      {:else}
        {#key `${period.id}:${kind}`}
          <div class="slide" class:still={reduced}>
            {#if kind === 'intro'}
              <span class="rings" aria-hidden="true"></span>
              <p class="eyebrow" style="--d:0ms">Foxtrot recap</p>
              {#if isYear}
                <h2 class="huge year" style="--d:120ms">{period.year}</h2>
                <p class="big" style="--d:320ms">Your year in music</p>
              {:else}
                <h2 class="huge" style="--d:120ms">{period.title}</h2>
              {/if}
              <p class="sub" style="--d:480ms">{plural(o.totalPlays, 'play')} across {period.noun}. Let us see what you were into.</p>
              <p class="hint" style="--d:760ms"><Play size={12} fill="currentColor" /> Tap or press the right arrow</p>
            {:else if kind === 'minutes'}
              <p class="eyebrow" style="--d:0ms">You listened for</p>
              <p class="huge num" style="--d:120ms"><span use:countUp={minutes}>0</span></p>
              <p class="big" style="--d:300ms">{minutes === 1 ? 'minute' : 'minutes'}</p>
              <p class="sub" style="--d:520ms">That is {hoursStr} of music: {plural(o.uniqueTracks, 'different song')} from {plural(o.uniqueArtists, 'artist')}.</p>
              {#if change !== null && Math.abs(change) >= 3}
                <p class="chip" style="--d:700ms">{change > 0 ? 'Up' : 'Down'} {Math.abs(change)}% on {period.prevNoun}</p>
              {:else if skipRate > 0}
                <p class="chip" style="--d:700ms">You skipped {skipRate}% of what came up</p>
              {/if}
            {:else if kind === 'artist' && topArtist}
              <p class="eyebrow" style="--d:0ms">Your top artist</p>
              <div class="art round" style="--d:120ms"><Cover path={topArtist.coverPath} title={topArtist.artist} fill round /></div>
              <h2 class="huge name" style="--d:300ms">{topArtist.artist}</h2>
              <p class="sub" style="--d:480ms">{plural(topArtist.plays, 'play')} · {fmtLong(topArtist.listenedMs)}</p>
              {#if o.topArtists.length > 1}
                <ol class="list" style="--d:620ms">
                  {#each o.topArtists.slice(1, 5) as a, i (a.artist)}<li><b>{i + 2}</b><span>{a.artist}</span></li>{/each}
                </ol>
              {/if}
            {:else if kind === 'track' && topTrack}
              <p class="eyebrow" style="--d:0ms">Your most played song</p>
              <div class="art" style="--d:120ms"><Cover path={topTrack.track.coverPath} title={topTrack.track.title} fill radius={18} /></div>
              <h2 class="big title" style="--d:300ms">{topTrack.track.title}</h2>
              <p class="sub" style="--d:420ms">{topTrack.track.artist}</p>
              <p class="chip" style="--d:560ms">{plural(topTrack.plays, 'play')}</p>
              {#if o.topTracks.length > 1}
                <ol class="list" style="--d:700ms">
                  {#each o.topTracks.slice(1, 5) as t, i (t.track.id)}<li><b>{i + 2}</b><span>{t.track.title}<em>{' · ' + t.track.artist}</em></span></li>{/each}
                </ol>
              {/if}
            {:else if kind === 'genres'}
              <p class="eyebrow" style="--d:0ms">Your sound</p>
              <h2 class="big" style="--d:120ms">{genres[0]?.[0]} ruled.</h2>
              <ul class="genres">
                {#each genres as gn, i (gn[0])}
                  <li style="--d:{260 + i * 110}ms">
                    <span class="gname">{gn[0]}</span>
                    <span class="gbar"><i style:width="{Math.max(6, (gn[1] / genreMax) * 100)}%"></i></span>
                  </li>
                {/each}
              </ul>
            {:else if kind === 'months'}
              <p class="eyebrow" style="--d:0ms">Your busiest month</p>
              <h2 class="huge" style="--d:120ms">{busiest?.name ?? ''}</h2>
              <p class="sub" style="--d:300ms">{busiest ? fmtLong(busiest.listenedMs) : ''} of music, more than any other month of {period.year}.</p>
              <div class="mbars" style="--d:460ms" aria-hidden="true">
                {#each monthBars as b (b.m)}
                  <span class="mcol" class:top={b.m === busiest?.month}>
                    <i style:height="{Math.max(4, (b.ms / monthMax) * 100)}%"></i>
                    <em>{MONTH_NAMES[b.m][0]}</em>
                  </span>
                {/each}
              </div>
            {:else if kind === 'rhythm'}
              <p class="eyebrow" style="--d:0ms">Your rhythm</p>
              <h2 class="huge" style="--d:120ms">{who.name}</h2>
              <p class="sub" style="--d:300ms">{who.blurb}</p>
              <div class="hours" style="--d:440ms" aria-hidden="true">
                {#each o.byHour as h, i (i)}<i class:top={i === hour} style:height="{Math.max(5, (h / hourMax) * 100)}%"></i>{/each}
              </div>
              <div class="stats" style="--d:560ms">
                <div><b>{hourLabel(hour)}</b><span>busiest hour</span></div>
                <div><b>{WEEKDAYS[wday]}</b><span>favourite day</span></div>
              </div>
              <div class="stats" style="--d:680ms">
                {#if showCurrentStreak}
                  <div class="fire"><b><Flame size={22} fill="currentColor" /> {o.currentStreakDays}</b><span>day streak</span></div>
                {:else}
                  <div><b>{activeDays}</b><span>{activeDays === 1 ? 'day' : 'days'} with music</span></div>
                {/if}
                <div><b>{o.longestStreakDays}</b><span>longest streak</span></div>
              </div>
            {:else if kind === 'compare' && cmp}
              <p class="eyebrow" style="--d:0ms">Compared with {period.prevNoun}</p>
              {#if change !== null}
                <h2 class="huge num2" style="--d:120ms">{change > 0 ? '+' : change < 0 ? '−' : ''}{Math.abs(change)}%</h2>
                <p class="sub" style="--d:300ms">{minutes.toLocaleString()} minutes now, {prevMinutes.toLocaleString()} then{change === 0 ? '. Steady as ever.' : '.'}</p>
              {:else}
                <h2 class="big" style="--d:120ms">{plural(cmp.discovered, 'new song')} found their way in.</h2>
              {/if}
              <ul class="facts" style="--d:480ms">
                {#if topArtistChanged && topArtist && cmp.prevTopArtist}
                  <li><span>New number one</span><b>{topArtist.artist}</b><em>was {cmp.prevTopArtist}</em></li>
                {:else if topArtist && cmp.prevTopArtist}
                  <li><span>Still number one</span><b>{topArtist.artist}</b><em>again</em></li>
                {/if}
                {#if cmp.hasEarlierHistory && cmp.discovered > 0}
                  <li><span>Songs discovered</span><b>{cmp.discovered.toLocaleString()}</b><em>first played in {period.noun}</em></li>
                {/if}
                {#if cmp.hasEarlierHistory && cmp.newArtists > 0}
                  <li><span>New artists</span><b>{cmp.newArtists.toLocaleString()}</b><em>never played before</em></li>
                {/if}
              </ul>
              {#if cmp.hasEarlierHistory && cmp.discoveredTop.length}
                <ol class="list" style="--d:660ms">
                  {#each cmp.discoveredTop as t, i (t.track.id)}<li><b>{i + 1}</b><span>{t.track.title}<em>{' · ' + t.track.artist}</em></span></li>{/each}
                </ol>
              {/if}
            {:else if kind === 'sentence'}
              <p class="eyebrow" style="--d:0ms">{isYear ? `Your ${period.year}` : 'Your recap'} in one sentence</p>
              <p class="quote" style="--d:200ms">{sentence}</p>
            {:else if kind === 'outro'}
              <p class="eyebrow" style="--d:0ms">That is a wrap</p>
              <h2 class="big" style="--d:120ms">{hoursStr} of good taste.</h2>
              <ul class="recap" style="--d:300ms">
                <li><span>Top artist</span><b>{topArtist?.artist ?? 'n/a'}</b></li>
                <li><span>Top track</span><b>{topTrack?.track.title ?? 'n/a'}</b></li>
                <li><span>Top genre</span><b>{genres[0]?.[0] ?? 'n/a'}</b></li>
                <li><span>Songs</span><b>{o.uniqueTracks.toLocaleString()}</b></li>
              </ul>
              <p class="sub" style="--d:460ms">Thanks for listening with Foxtrot.</p>
              <div class="acts" style="--d:560ms">
                <button class="pill" onclick={() => { idx = 0; elapsed = 0 }}>Replay</button>
                <button class="pill ghost" onclick={close}>Close</button>
              </div>
            {:else}
              <p class="big">Nothing to recap yet</p>
              <p class="sub">Nothing was played in {period.noun}. Pick another period, or play some music and come back.</p>
              <div class="acts"><button class="pill" onclick={() => (picking = true)}>Pick a period</button></div>
            {/if}
          </div>
        {/key}
      {/if}

      {#if o && kinds.length > 1}
        <button class="tap l" onclick={() => go(-1)} aria-label="Previous slide" disabled={idx === 0}><ChevronLeft size={22} /></button>
        <button class="tap r" onclick={() => go(1)} aria-label="Next slide" disabled={idx >= kinds.length - 1}><ChevronRight size={22} /></button>
      {/if}

      {#if picking}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="sheet" role="presentation" onpointerdown={(e) => e.stopPropagation()} onclick={(e) => { if (e.target === e.currentTarget) picking = false }}>
          <div class="panel" role="listbox" aria-label="Recap period">
            <p class="phd">Rolling</p>
            <div class="chips">
              {#each rolling as r (r.id)}
                <button class="opt" class:on={period.id === r.id} role="option" aria-selected={period.id === r.id} onclick={() => choose(r)}>{r.label}</button>
              {/each}
            </div>
            <p class="phd">Calendar</p>
            <div class="chips">
              <button class="opt" class:on={period.id === thisMonth.id} role="option" aria-selected={period.id === thisMonth.id} onclick={() => choose(thisMonth)}>This month</button>
              {#each picks.years as y (y.id)}
                <button class="opt" class:on={period.id === y.id} role="option" aria-selected={period.id === y.id} onclick={() => choose(y)}>{y.label}</button>
              {/each}
            </div>
            {#if pastMonths.length}
              <p class="phd">Past months</p>
              <div class="chips">
                {#each pastMonths as m (m.id)}
                  <button class="opt" class:on={period.id === m.id} role="option" aria-selected={period.id === m.id} onclick={() => choose(m)}>{m.label}</button>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: var(--titlebar-h, 0px) 0 0 0; z-index: 880; display: grid; place-items: center; padding: 16px; background: rgb(6 6 12 / 0.72); backdrop-filter: blur(14px); animation: fade 200ms both; }
  .phone { position: relative; width: min(420px, 100%); height: min(760px, 100%); border-radius: 26px; overflow: hidden; color: #fff; box-shadow: 0 30px 90px rgb(0 0 0 / 0.55); transition: background 500ms; display: flex; flex-direction: column; font-family: var(--font-ui); }
  .phone::before { content: ''; position: absolute; inset: 0; background: radial-gradient(90% 55% at 80% 0%, rgb(255 255 255 / 0.16), transparent 60%); pointer-events: none; }
  .bars { position: relative; z-index: 3; display: flex; gap: 4px; padding: 14px 16px 0; }
  .seg { flex: 1; height: 3px; border-radius: 2px; background: rgb(255 255 255 / 0.28); overflow: hidden; }
  .seg i { display: block; height: 100%; background: #fff; }
  .x { position: absolute; z-index: 5; top: 26px; right: 14px; width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; color: #fff; background: rgb(0 0 0 / 0.25); }
  .x:hover { background: rgb(0 0 0 / 0.45); }
  .period { position: absolute; z-index: 5; top: 26px; left: 14px; display: inline-flex; align-items: center; gap: 4px; height: 30px; padding: 0 10px 0 12px; border-radius: 999px; font-size: 12px; font-weight: 650; color: #fff; background: rgb(0 0 0 / 0.25); }
  .period:hover { background: rgb(0 0 0 / 0.45); }
  .slide { position: relative; z-index: 2; pointer-events: none; flex: 1; display: flex; flex-direction: column; justify-content: center; align-items: flex-start; gap: 12px; padding: 64px 34px 48px; min-height: 0; overflow: hidden; }
  .slide :global(button) { pointer-events: auto; }
  .slide > :global(*) { animation: rise 600ms var(--ease) both; animation-delay: var(--d, 0ms); }
  .slide.still > :global(*) { animation: none; }
  p, h2, ol, ul { margin: 0; }
  .eyebrow { font-size: 12px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.14em; opacity: 0.75; }
  .huge { font-family: var(--font-display); font-size: clamp(38px, 11vw, 56px); line-height: 1.02; font-weight: 800; letter-spacing: -0.03em; text-wrap: balance; }
  .huge.num { font-size: clamp(72px, 22vw, 108px); font-variant-numeric: tabular-nums; }
  .huge.num2 { font-size: clamp(64px, 19vw, 92px); font-variant-numeric: tabular-nums; }
  .huge.name { font-size: clamp(30px, 9vw, 44px); overflow-wrap: anywhere; }
  .huge.year { font-size: clamp(92px, 30vw, 140px); line-height: 0.86; letter-spacing: -0.05em; font-variant-numeric: tabular-nums; margin-left: -4px; }
  .rings { position: absolute; z-index: -1; right: -150px; bottom: -150px; width: 440px; height: 440px; border-radius: 50%; background: repeating-radial-gradient(circle, transparent 0 22px, rgb(255 255 255 / 0.09) 22px 24px); animation: none !important; pointer-events: none; }
  .big { font-family: var(--font-display); font-size: clamp(26px, 7.5vw, 34px); line-height: 1.1; font-weight: 700; letter-spacing: -0.02em; text-wrap: balance; }
  .big.title { font-size: clamp(22px, 6.5vw, 30px); }
  .sub { font-size: 15px; line-height: 1.45; opacity: 0.85; max-width: 32ch; }
  .quote { font-family: var(--font-display); font-size: clamp(24px, 7vw, 31px); line-height: 1.22; font-weight: 650; letter-spacing: -0.015em; text-wrap: pretty; }
  .hint { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; opacity: 0.75; margin-top: 18px; }
  .chip { display: inline-block; padding: 6px 12px; border-radius: 999px; background: rgb(255 255 255 / 0.18); font-size: 13px; font-weight: 600; }
  .art { width: min(190px, 46vw); aspect-ratio: 1; border-radius: 20px; box-shadow: 0 18px 44px rgb(0 0 0 / 0.4); }
  .art.round { border-radius: 50%; }
  .list { list-style: none; padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: 14px; opacity: 0.9; width: 100%; }
  .list li { display: flex; gap: 10px; align-items: baseline; min-width: 0; }
  .list li span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .list li em { font-style: normal; opacity: 0.6; }
  .list b { width: 16px; flex: none; opacity: 0.6; font-variant-numeric: tabular-nums; }
  .genres { list-style: none; padding: 0; width: 100%; display: flex; flex-direction: column; gap: 14px; margin-top: 10px; }
  .genres li { display: flex; flex-direction: column; gap: 5px; }
  .gname { font-size: 14px; font-weight: 600; }
  .gbar { height: 10px; border-radius: 6px; background: rgb(255 255 255 / 0.16); overflow: hidden; }
  .gbar i { display: block; height: 100%; border-radius: 6px; background: #fff; transform-origin: left; animation: grow 900ms var(--ease) both; animation-delay: calc(var(--d, 0ms) + 150ms); }
  .slide.still .gbar i { animation: none; }
  .mbars { display: flex; align-items: flex-end; gap: 6px; width: 100%; height: 150px; margin-top: 10px; }
  .mcol { flex: 1; height: 100%; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 6px; }
  .mcol i { display: block; width: 100%; border-radius: 4px 4px 2px 2px; background: rgb(255 255 255 / 0.32); transform-origin: bottom; animation: growy 800ms var(--ease) both; animation-delay: calc(var(--d, 0ms) + 120ms); }
  .mcol.top i { background: #fff; }
  .mcol em { font-style: normal; font-size: 10.5px; font-weight: 700; opacity: 0.7; line-height: 1; }
  .slide.still .mcol i { animation: none; }
  .hours { display: flex; align-items: flex-end; gap: 2px; width: 100%; height: 46px; }
  .hours i { flex: 1; border-radius: 2px; background: rgb(255 255 255 / 0.3); }
  .hours i.top { background: #fff; }
  .stats { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; width: 100%; }
  .stats div { display: flex; flex-direction: column; gap: 2px; padding: 12px 14px; border-radius: 16px; background: rgb(255 255 255 / 0.14); }
  .stats b { display: inline-flex; align-items: center; gap: 6px; font-family: var(--font-display); font-size: 22px; font-weight: 700; }
  .stats span { font-size: 12px; opacity: 0.75; }
  .stats .fire b { color: #ffd166; }
  .facts { list-style: none; padding: 0; width: 100%; display: flex; flex-direction: column; gap: 8px; }
  .facts li { display: grid; grid-template-columns: 1fr auto; column-gap: 12px; padding: 10px 14px; border-radius: 16px; background: rgb(255 255 255 / 0.14); }
  .facts span { grid-column: 1 / -1; font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; opacity: 0.7; }
  .facts b { font-family: var(--font-display); font-size: 18px; font-weight: 700; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .facts em { font-style: normal; font-size: 12px; opacity: 0.7; align-self: end; text-align: right; }
  .recap { list-style: none; padding: 0; width: 100%; display: flex; flex-direction: column; gap: 2px; }
  .recap li { display: flex; justify-content: space-between; gap: 14px; padding: 10px 0; border-bottom: 1px solid rgb(255 255 255 / 0.16); font-size: 14px; }
  .recap li span { opacity: 0.7; flex: none; }
  .recap li b { font-weight: 600; text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .acts { position: relative; z-index: 4; display: flex; gap: 10px; margin-top: 8px; }
  .pill { display: inline-flex; align-items: center; gap: 7px; height: 38px; padding: 0 18px; border-radius: 999px; background: #fff; color: #1a1030; font-weight: 700; font-size: 13px; }
  .pill.ghost { background: rgb(255 255 255 / 0.18); color: #fff; }
  .tap { position: absolute; z-index: 1; top: 60px; bottom: 0; width: 28%; display: flex; align-items: center; color: #fff; opacity: 0; transition: opacity 160ms; }
  .tap.l { left: 0; padding-left: 8px; justify-content: flex-start; }
  .tap.r { right: 0; padding-right: 8px; justify-content: flex-end; }
  .tap:hover:not(:disabled) { opacity: 0.8; }
  .tap:disabled { cursor: default; }
  .sheet { position: absolute; inset: 0; z-index: 6; display: flex; align-items: flex-start; padding: 64px 14px 14px; background: rgb(0 0 0 / 0.35); animation: fade 140ms both; }
  .panel { width: 100%; max-height: 100%; overflow-y: auto; padding: 14px 14px 16px; border-radius: 18px; background: var(--menu-bg, rgb(28 28 38 / 0.96)); color: var(--text, #fff); border: 1px solid var(--border-strong, rgb(255 255 255 / 0.16)); box-shadow: var(--shadow-lg); }
  .phd { margin: 10px 2px 7px; font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; color: var(--text-3, #999); }
  .phd:first-child { margin-top: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .opt { height: 30px; padding: 0 12px; border-radius: 999px; font-size: 12.5px; font-weight: 600; color: var(--text); background: var(--surface-2, rgb(255 255 255 / 0.08)); }
  .opt:hover { background: var(--surface-3, rgb(255 255 255 / 0.13)); }
  .opt.on { background: var(--accent); color: var(--on-accent, #fff); }
  @keyframes rise { from { opacity: 0; transform: translateY(22px); } to { opacity: 1; transform: none; } }
  @keyframes grow { from { transform: scaleX(0); } to { transform: scaleX(1); } }
  @keyframes growy { from { transform: scaleY(0); } to { transform: scaleY(1); } }
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .scrim, .sheet { animation: none; } .phone { transition: none; } .slide > :global(*), .gbar i, .mcol i { animation: none; } }
</style>
