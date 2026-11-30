<script lang="ts">
  import Cover from '../components/Cover.svelte'
  import Empty from '../components/Empty.svelte'
  import AreaChart from '../components/AreaChart.svelte'
  import BarChart from '../components/BarChart.svelte'
  import { stats, type StatsOverview, type StatsRange, type HistoryItem } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { nav } from '../stores/router.svelte'
  import { fmtLong, fmtAgo, fmtTime } from '../util/format'
  import { BarChart3, Flame, Clock, Play, Users, Music, SkipForward, Trophy } from '@lucide/svelte'

  const RANGES: [StatsRange, string][] = [['week', 'Week'], ['month', 'Month'], ['year', 'Year'], ['allTime', 'All time']]
  let range = $state<StatsRange>('week')
  let data = $state<StatsOverview | null>(null)
  let history = $state<HistoryItem[]>([])
  let loading = $state(true)
  let error = $state(false)

  $effect(() => {
    const r = range
    loading = true
    void guard(stats.overview(r), 'Stats').then((d) => {
      if (r !== range) return
      data = d ?? data
      error = !d
      loading = false
    })
  })
  $effect(() => { void guard(stats.history(30)).then((h) => (history = h ?? [])) })

  // bucket long ranges so the chart stays readable
  const daily = $derived.by(() => {
    const days = data?.byDay ?? []
    const size = days.length > 200 ? 7 : days.length > 60 ? 3 : 1
    const vals: number[] = []; const labs: string[] = []
    for (let i = 0; i < days.length; i += size) {
      const chunk = days.slice(i, i + size)
      vals.push(chunk.reduce((a, d) => a + d.listenedMs, 0))
      labs.push(chunk[0].date.slice(5) + (size > 1 ? ' +' + size + 'd' : ''))
    }
    return { vals, labs, bar: vals.length <= 31 }
  })
  const hours = $derived((data?.byHour ?? []).map((v) => v))
  const WD = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
  const maxGenre = $derived(Math.max(1, ...(data?.topGenres ?? []).map((g) => g[1])))
  const maxArtist = $derived(Math.max(1, ...(data?.topArtists ?? []).map((a) => a.plays)))
</script>

<div class="page">
  <div class="hd">
    <h1 class="page-title" style="margin:0">Stats</h1>
    <div class="seg" role="tablist">
      {#each RANGES as [v, l]}<button role="tab" aria-selected={range === v} class:on={range === v} onclick={() => (range = v)}>{l}</button>{/each}
    </div>
  </div>

  {#if loading && !data}
    <div class="kpis">{#each Array(7) as _}<div class="skel" style="height:84px"></div>{/each}</div>
    <div class="skel" style="height:240px;margin-top:16px"></div>
  {:else if !data}
    <Empty icon={BarChart3} title="Stats are not available yet" text={error ? 'The statistics backend did not respond.' : ''} />
  {:else if data.totalPlays === 0 && data.totalListenedMs === 0}
    <Empty icon={BarChart3} title="No listening data for this period" text="Play some music and your habits will show up here.">
      <button class="btn primary" onclick={() => nav.library()}>Open library</button>
    </Empty>
  {:else}
    <div class="kpis fade-in" class:dim={loading}>
      <div class="kpi card"><Clock size={16} /><b>{fmtLong(data.totalListenedMs)}</b><span>Listening time</span></div>
      <div class="kpi card"><Play size={16} /><b>{data.totalPlays.toLocaleString()}</b><span>Plays</span></div>
      <div class="kpi card"><Music size={16} /><b>{data.uniqueTracks.toLocaleString()}</b><span>Unique tracks</span></div>
      <div class="kpi card"><Users size={16} /><b>{data.uniqueArtists.toLocaleString()}</b><span>Unique artists</span></div>
      <div class="kpi card"><Flame size={16} /><b>{data.currentStreakDays}<small> d</small></b><span>Current streak</span></div>
      <div class="kpi card"><Trophy size={16} /><b>{data.longestStreakDays}<small> d</small></b><span>Longest streak</span></div>
      <div class="kpi card"><SkipForward size={16} /><b>{data.totalSkips}</b><span>Skips</span></div>
    </div>

    <div class="card chart fade-in">
      <h3>Daily listening</h3>
      {#if daily.bar}
        <BarChart values={daily.vals} labels={daily.labs} fmt={fmtLong} height={190} labelEvery={Math.ceil(daily.vals.length / 8)} />
      {:else}
        <AreaChart values={daily.vals} labels={daily.labs} fmt={fmtLong} height={190} />
      {/if}
    </div>

    <div class="two">
      <div class="card chart fade-in"><h3>By hour of day</h3><BarChart values={hours} labels={hours.map((_, i) => String(i).padStart(2, '0'))} fmt={fmtLong} height={140} labelEvery={3} /></div>
      <div class="card chart fade-in"><h3>By weekday</h3><BarChart values={data.byWeekday} labels={WD} fmt={fmtLong} height={140} /></div>
    </div>

    <div class="three">
      <div class="card list fade-in">
        <h3>Top tracks</h3>
        {#each data.topTracks.slice(0, 10) as s, i}
          <button class="li" onclick={() => void p.playTracks(data!.topTracks.map((x) => x.track), i, 'stats')}>
            <span class="rk">{i + 1}</span><Cover path={s.track.coverPath} title={s.track.title} size={36} radius={6} />
            <span class="m"><span class="ellip t">{s.track.title}</span><span class="ellip dim a">{s.track.artist}</span></span>
            <span class="dim n">{s.plays}</span>
          </button>
        {:else}<p class="dim">No data</p>{/each}
      </div>
      <div class="card list fade-in">
        <h3>Top artists</h3>
        {#each data.topArtists.slice(0, 10) as a, i}
          <button class="li" onclick={() => nav.artist(a.artist)}>
            <span class="rk">{i + 1}</span><Cover path={a.coverPath} title={a.artist} size={36} round />
            <span class="m"><span class="ellip t">{a.artist}</span><span class="meter"><span style:width={(a.plays / maxArtist) * 100 + '%'}></span></span></span>
            <span class="dim n">{a.plays}</span>
          </button>
        {:else}<p class="dim">No data</p>{/each}
      </div>
      <div class="card list fade-in">
        <h3>Top genres</h3>
        {#each data.topGenres.slice(0, 10) as [g, n], i}
          <div class="li static">
            <span class="rk">{i + 1}</span>
            <span class="m"><span class="ellip t">{g}</span><span class="meter"><span style:width={(n / maxGenre) * 100 + '%'}></span></span></span>
            <span class="dim n">{n}</span>
          </div>
        {:else}<p class="dim">No data</p>{/each}
      </div>
    </div>
  {/if}

  {#if history.length}
    <div class="card list hist fade-in">
      <h3>Recent history</h3>
      {#each history as h}
        <button class="li" onclick={() => void p.playTracks([h.track], 0, 'history')}>
          <Cover path={h.track.coverPath} title={h.track.title} size={34} radius={6} />
          <span class="m"><span class="ellip t">{h.track.title}</span><span class="ellip dim a">{h.track.artist}</span></span>
          {#if h.skipped}<span class="chip warn">skipped</span>{/if}
          <span class="dim n">{fmtTime(h.listenedMs)}</span>
          <span class="dim ago">{fmtAgo(h.playedAt)}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .hd { display: flex; justify-content: space-between; align-items: center; margin-bottom: 20px; }
  .seg { display: flex; gap: 2px; background: var(--surface); padding: 3px; border-radius: var(--radius-pill); }
  .seg button { padding: 5px 16px; border-radius: var(--radius-pill); font-size: 13px; font-weight: 600; color: var(--text-2); transition: background var(--t), color var(--t); }
  .seg button.on { background: var(--accent); color: var(--on-accent); }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 12px; margin-bottom: 16px; transition: opacity var(--t); }
  .kpis.dim { opacity: 0.6; }
  .kpi { padding: 14px 16px; display: flex; flex-direction: column; gap: 2px; color: var(--accent); }
  .kpi b { font-size: 26px; letter-spacing: -0.02em; color: var(--text); margin-top: 4px; }
  .kpi b small { font-size: 14px; color: var(--text-2); font-weight: 600; }
  .kpi span { font-size: 12px; color: var(--text-2); }
  .chart { padding: 16px 20px 12px; margin-bottom: 16px; }
  h3 { font-size: 14px; margin-bottom: 14px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .three { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .list { padding: 16px 12px 10px; margin-bottom: 16px; }
  .list h3 { padding: 0 8px; }
  .li { display: flex; align-items: center; gap: 10px; width: 100%; padding: 5px 8px; border-radius: var(--radius-md); text-align: left; }
  button.li:hover { background: var(--surface-2); }
  .rk { width: 16px; text-align: center; font-size: 12px; color: var(--text-3); font-weight: 700; }
  .m { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .t { font-size: 13px; font-weight: 550; }
  .a { font-size: 11.5px; }
  .n { font-size: 12px; font-variant-numeric: tabular-nums; }
  .ago { font-size: 11.5px; width: 70px; text-align: right; }
  .meter { height: 4px; border-radius: calc(4px * var(--radius-scale)); background: var(--surface-3); overflow: hidden; display: block; }
  .meter span { display: block; height: 100%; background: var(--accent); border-radius: calc(4px * var(--radius-scale)); }
  @media (max-width: 1100px) { .three { grid-template-columns: 1fr; } .two { grid-template-columns: 1fr; } }
</style>
