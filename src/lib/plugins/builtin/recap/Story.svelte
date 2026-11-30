<script lang="ts">
  import { X, ChevronLeft, ChevronRight, Copy, Flame, Play } from '@lucide/svelte'
  import type { StatsOverview } from '../../../api'
  import type { PluginApi } from '../../types'
  import Cover from '../../../components/Cover.svelte'
  import { fmtLong, plural } from '../../../util/format'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'
  import { recapUi, RANGE_LABEL, RANGE_NOUN, WEEKDAYS, argMax, hourLabel, persona } from './state.svelte'

  let { api, settings }: { api: PluginApi; settings: Readonly<{ autoAdvance: boolean; slideSeconds: number }> } = $props()

  const reduced = prefersReducedMotion()

  type Kind = 'intro' | 'minutes' | 'artist' | 'track' | 'genres' | 'rhythm' | 'outro' | 'empty'
  const BG: Record<Kind, string> = {
    intro: 'linear-gradient(160deg, hsl(262 72% 30%), hsl(318 70% 38%))',
    minutes: 'linear-gradient(160deg, hsl(222 78% 28%), hsl(188 78% 34%))',
    artist: 'linear-gradient(160deg, hsl(336 78% 34%), hsl(14 88% 46%))',
    track: 'linear-gradient(160deg, hsl(152 62% 24%), hsl(88 60% 36%))',
    genres: 'linear-gradient(160deg, hsl(282 66% 30%), hsl(236 72% 42%))',
    rhythm: 'linear-gradient(160deg, hsl(26 88% 36%), hsl(350 76% 40%))',
    outro: 'linear-gradient(160deg, hsl(250 70% 26%), hsl(200 76% 36%) 60%, hsl(160 64% 38%))',
    empty: 'linear-gradient(160deg, hsl(240 20% 18%), hsl(240 24% 28%))',
  }

  let o = $state.raw<StatsOverview | null>(null)
  let failed = $state(false)
  let idx = $state(0)
  let elapsed = $state(0)
  let held = $state(false)
  let copied = $state(false)

  const range = $derived(recapUi.range)
  const slideMs = $derived(Math.max(3, Number(settings.slideSeconds) || 6) * 1000)
  const auto = $derived(settings.autoAdvance && !reduced)

  const kinds = $derived.by<Kind[]>(() => {
    if (!o) return []
    if (o.totalPlays === 0) return ['empty']
    const k: Kind[] = ['intro', 'minutes']
    if (o.topArtists.length) k.push('artist')
    if (o.topTracks.length) k.push('track')
    if (o.topGenres.length) k.push('genres')
    k.push('rhythm', 'outro')
    return k
  })
  const kind = $derived(kinds[idx] ?? 'intro')

  // Load (or reload) whenever the story opens or the period changes.
  $effect(() => {
    if (!recapUi.open) return
    const r = range
    let stale = false
    o = null
    failed = false
    idx = 0
    elapsed = 0
    api.invoke.stats.overview(r).then(
      (v) => { if (!stale) o = v },
      (e) => { api.log('overview failed', e); if (!stale) failed = true },
    )
    return () => { stale = true }
  })

  // Slide timer.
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
  const close = () => { recapUi.open = false }

  $effect(() => {
    if (!recapUi.open) return
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return
      let hit = true
      if (e.key === 'Escape') close()
      else if (e.key === 'ArrowRight' || e.key === 'PageDown') go(1)
      else if (e.key === 'ArrowLeft' || e.key === 'PageUp') go(-1)
      else hit = false
      if (hit) { e.preventDefault(); e.stopImmediatePropagation() }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  })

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

  const minutes = $derived(o ? Math.round(o.totalListenedMs / 60000) : 0)
  const topArtist = $derived(o?.topArtists[0] ?? null)
  const topTrack = $derived(o?.topTracks[0] ?? null)
  const genres = $derived((o?.topGenres ?? []).slice(0, 5))
  const genreMax = $derived(Math.max(1, ...genres.map((g) => g[1])))
  const hour = $derived(o ? argMax(o.byHour) : 0)
  const wday = $derived(o ? argMax(o.byWeekday) : 0)
  const who = $derived(persona(hour))
  const hoursStr = $derived(o ? fmtLong(o.totalListenedMs) : '')
  const skipRate = $derived(o && o.totalPlays + o.totalSkips > 0 ? Math.round((o.totalSkips / (o.totalPlays + o.totalSkips)) * 100) : 0)

  const summary = $derived(
    o && o.totalPlays
      ? `${RANGE_LABEL[range]} in music (${RANGE_NOUN[range]}): ${hoursStr} listened, ${plural(o.uniqueTracks, 'song')} by ${plural(o.uniqueArtists, 'artist')}. Top artist: ${topArtist?.artist ?? 'n/a'}. Top track: ${topTrack ? `${topTrack.track.title} by ${topTrack.track.artist}` : 'n/a'}. Current streak: ${plural(o.currentStreakDays, 'day')}.`
      : '',
  )

  async function copy() {
    try {
      await api.clipboard.writeText(summary)
      copied = true
      api.after(1800, () => { copied = false })
    } catch {
      api.toast.error('Could not copy to the clipboard')
    }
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

      {#if failed}
        <div class="slide"><p class="big">Could not load your stats.</p><p class="sub">Try again in a moment.</p></div>
      {:else if !o}
        <div class="slide"><p class="sub">Tallying your {RANGE_NOUN[range]}…</p></div>
      {:else}
        {#key idx}
          <div class="slide" class:still={reduced}>
            {#if kind === 'intro'}
              <p class="eyebrow" style="--d:0ms">Foxtrot recap</p>
              <h2 class="huge" style="--d:120ms">{RANGE_LABEL[range]}<br />in music</h2>
              <p class="sub" style="--d:380ms">{plural(o.totalPlays, 'play')} across {RANGE_NOUN[range]}. Let us see what you were into.</p>
              <p class="hint" style="--d:700ms"><Play size={12} fill="currentColor" /> Tap or press the right arrow</p>
            {:else if kind === 'minutes'}
              <p class="eyebrow" style="--d:0ms">You listened for</p>
              <p class="huge num" style="--d:120ms"><span use:countUp={minutes}>0</span></p>
              <p class="big" style="--d:300ms">minutes</p>
              <p class="sub" style="--d:520ms">That is {hoursStr} of music, {plural(o.uniqueTracks, 'different song')} from {plural(o.uniqueArtists, 'artist')}.</p>
              {#if skipRate > 0}<p class="chip" style="--d:700ms">You skipped {skipRate}% of what came up</p>{/if}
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
              <p class="eyebrow" style="--d:0ms">Song of {RANGE_NOUN[range]}</p>
              <div class="art" style="--d:120ms"><Cover path={topTrack.track.coverPath} title={topTrack.track.title} fill radius={18} /></div>
              <h2 class="big title" style="--d:300ms">{topTrack.track.title}</h2>
              <p class="sub" style="--d:420ms">{topTrack.track.artist}</p>
              <p class="chip" style="--d:560ms">{plural(topTrack.plays, 'play')}</p>
              {#if o.topTracks.length > 1}
                <ol class="list" style="--d:700ms">
                  {#each o.topTracks.slice(1, 4) as t, i (t.track.id)}<li><b>{i + 2}</b><span>{t.track.title}</span></li>{/each}
                </ol>
              {/if}
            {:else if kind === 'genres'}
              <p class="eyebrow" style="--d:0ms">Your sound</p>
              <h2 class="big" style="--d:120ms">{genres[0]?.[0]} ruled.</h2>
              <ul class="genres">
                {#each genres as g, i (g[0])}
                  <li style="--d:{260 + i * 110}ms">
                    <span class="gname">{g[0]}</span>
                    <span class="gbar"><i style:width="{Math.max(6, (g[1] / genreMax) * 100)}%"></i></span>
                  </li>
                {/each}
              </ul>
            {:else if kind === 'rhythm'}
              <p class="eyebrow" style="--d:0ms">Your rhythm</p>
              <h2 class="huge" style="--d:120ms">{who.name}</h2>
              <p class="sub" style="--d:300ms">{who.blurb}</p>
              <div class="stats" style="--d:480ms">
                <div><b>{hourLabel(hour)}</b><span>busiest hour</span></div>
                <div><b>{WEEKDAYS[wday]}</b><span>favourite day</span></div>
              </div>
              <div class="stats" style="--d:620ms">
                <div class="fire"><b><Flame size={22} fill="currentColor" /> {o.currentStreakDays}</b><span>day streak</span></div>
                <div><b>{o.longestStreakDays}</b><span>longest streak</span></div>
              </div>
            {:else if kind === 'outro'}
              <p class="eyebrow" style="--d:0ms">That is a wrap</p>
              <h2 class="big" style="--d:120ms">{hoursStr} of good taste.</h2>
              <ul class="recap" style="--d:300ms">
                <li><span>Top artist</span><b>{topArtist?.artist ?? 'n/a'}</b></li>
                <li><span>Top track</span><b>{topTrack?.track.title ?? 'n/a'}</b></li>
                <li><span>Top genre</span><b>{genres[0]?.[0] ?? 'n/a'}</b></li>
                <li><span>Songs</span><b>{o.uniqueTracks.toLocaleString()}</b></li>
              </ul>
              <div class="acts" style="--d:520ms">
                <button class="pill" onclick={copy}><Copy size={14} /> {copied ? 'Copied' : 'Copy summary'}</button>
                <button class="pill ghost" onclick={() => { idx = 0; elapsed = 0 }}>Replay</button>
              </div>
            {:else}
              <p class="big">Nothing to recap yet</p>
              <p class="sub">Play some music during {RANGE_NOUN[range]} and come back.</p>
            {/if}
          </div>
        {/key}
      {/if}

      {#if o && kinds.length > 1}
        <button class="tap l" onclick={() => go(-1)} aria-label="Previous slide" disabled={idx === 0}><ChevronLeft size={22} /></button>
        <button class="tap r" onclick={() => go(1)} aria-label="Next slide" disabled={idx >= kinds.length - 1}><ChevronRight size={22} /></button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: var(--titlebar-h, 0px) 0 0 0; z-index: 880; display: grid; place-items: center; padding: 16px; background: rgb(6 6 12 / 0.72); backdrop-filter: blur(14px); animation: fade 200ms both; }
  .phone { position: relative; width: min(420px, 100%); height: min(760px, 100%); border-radius: 26px; overflow: hidden; color: #fff; box-shadow: 0 30px 90px rgb(0 0 0 / 0.55); transition: background 500ms; display: flex; flex-direction: column; font-family: var(--font-ui); }
  .phone::before { content: ''; position: absolute; inset: 0; background: radial-gradient(90% 55% at 80% 0%, rgb(255 255 255 / 0.18), transparent 60%); pointer-events: none; }
  .bars { position: relative; z-index: 3; display: flex; gap: 4px; padding: 14px 16px 0; }
  .seg { flex: 1; height: 3px; border-radius: 2px; background: rgb(255 255 255 / 0.28); overflow: hidden; }
  .seg i { display: block; height: 100%; background: #fff; }
  .x { position: absolute; z-index: 4; top: 26px; right: 14px; width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; color: #fff; background: rgb(0 0 0 / 0.25); }
  .x:hover { background: rgb(0 0 0 / 0.45); }
  .slide { position: relative; z-index: 2; pointer-events: none; flex: 1; display: flex; flex-direction: column; justify-content: center; align-items: flex-start; gap: 12px; padding: 36px 34px 48px; min-height: 0; overflow: hidden; }
  .slide :global(button) { pointer-events: auto; }
  .slide > :global(*) { animation: rise 600ms var(--ease) both; animation-delay: var(--d, 0ms); }
  .slide.still > :global(*) { animation: none; }
  p, h2, ol, ul { margin: 0; }
  .eyebrow { font-size: 12px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.14em; opacity: 0.75; }
  .huge { font-family: var(--font-display); font-size: clamp(38px, 11vw, 56px); line-height: 1.02; font-weight: 800; letter-spacing: -0.03em; text-wrap: balance; }
  .huge.num { font-size: clamp(72px, 22vw, 108px); font-variant-numeric: tabular-nums; }
  .huge.name { font-size: clamp(30px, 9vw, 44px); overflow-wrap: anywhere; }
  .big { font-family: var(--font-display); font-size: clamp(26px, 7.5vw, 34px); line-height: 1.1; font-weight: 700; letter-spacing: -0.02em; text-wrap: balance; }
  .big.title { font-size: clamp(22px, 6.5vw, 30px); }
  .sub { font-size: 15px; line-height: 1.45; opacity: 0.85; max-width: 32ch; }
  .hint { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; opacity: 0.75; margin-top: 18px; }
  .chip { display: inline-block; padding: 6px 12px; border-radius: 999px; background: rgb(255 255 255 / 0.18); font-size: 13px; font-weight: 600; }
  .art { width: min(190px, 46vw); aspect-ratio: 1; border-radius: 20px; box-shadow: 0 18px 44px rgb(0 0 0 / 0.4); }
  .art.round { border-radius: 50%; }
  .list { list-style: none; padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: 14px; opacity: 0.9; width: 100%; }
  .list li { display: flex; gap: 10px; align-items: baseline; }
  .list li span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .list b { width: 16px; opacity: 0.6; font-variant-numeric: tabular-nums; }
  .genres { list-style: none; padding: 0; width: 100%; display: flex; flex-direction: column; gap: 14px; margin-top: 10px; }
  .genres li { display: flex; flex-direction: column; gap: 5px; }
  .gname { font-size: 14px; font-weight: 600; }
  .gbar { height: 10px; border-radius: 6px; background: rgb(255 255 255 / 0.16); overflow: hidden; }
  .gbar i { display: block; height: 100%; border-radius: 6px; background: #fff; transform-origin: left; animation: grow 900ms var(--ease) both; animation-delay: calc(var(--d, 0ms) + 150ms); }
  .slide.still .gbar i { animation: none; }
  .stats { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; width: 100%; }
  .stats div { display: flex; flex-direction: column; gap: 2px; padding: 12px 14px; border-radius: 16px; background: rgb(255 255 255 / 0.14); }
  .stats b { display: inline-flex; align-items: center; gap: 6px; font-family: var(--font-display); font-size: 22px; font-weight: 700; }
  .stats span { font-size: 12px; opacity: 0.75; }
  .stats .fire b { color: #ffd166; }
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
  @keyframes rise { from { opacity: 0; transform: translateY(22px); } to { opacity: 1; transform: none; } }
  @keyframes grow { from { transform: scaleX(0); } to { transform: scaleX(1); } }
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .scrim { animation: none; } .phone { transition: none; } .slide > :global(*), .gbar i { animation: none; } }
</style>
