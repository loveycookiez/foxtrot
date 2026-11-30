<script lang="ts">
  import { Flame, Check, Award, Lock } from '@lucide/svelte'
  import { BADGES, type createGoals } from './state.svelte'

  let { goals }: { goals: ReturnType<typeof createGoals> } = $props()

  const R = 52
  const C = 2 * Math.PI * R
  const mins = $derived(Math.floor(goals.todayMs / 60000))
  const goalMin = $derived(Math.round(goals.goalMs / 60000))
  const left = $derived(Math.max(0, goalMin - mins))
  const nextBadge = $derived(BADGES.find((b) => !goals.earned[b.days]))
</script>

<div class="w" class:met={goals.met}>
  <div class="ring">
    <svg viewBox="0 0 120 120" aria-hidden="true">
      <circle cx="60" cy="60" r={R} class="track" />
      <circle cx="60" cy="60" r={R} class="arc" stroke-dasharray={C} stroke-dashoffset={C * (1 - goals.progress)} />
    </svg>
    <div class="mid">
      {#if goals.met}<Check size={26} strokeWidth={3} />{:else}<b>{Math.round(goals.progress * 100)}<small>%</small></b>{/if}
    </div>
  </div>

  <div class="info">
    <p class="big">{mins} <span>of {goalMin} min today</span></p>
    <p class="sub">{#if goals.met}Goal complete. Anything more is a bonus.{:else if !goals.loaded}Counting…{:else}{left} min to go. Press play.{/if}</p>

    <div class="streak">
      <span class="flame" class:on={goals.streak > 0}><Flame size={16} fill="currentColor" /> {goals.streak}-day streak</span>
      {#if nextBadge}<span class="next">Next badge at {nextBadge.days} {nextBadge.days === 1 ? 'day' : 'days'}</span>{/if}
    </div>

    <ul class="badges">
      {#each BADGES as b (b.days)}
        {@const got = !!goals.earned[b.days]}
        <li class:got title={got ? `${b.label}, earned ${goals.earned[b.days]}` : `${b.label}: reach your goal ${b.days} ${b.days === 1 ? 'day' : 'days in a row'}`}>
          {#if got}<Award size={15} />{:else}<Lock size={13} />{/if}
          <span>{b.days}</span>
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .w { display: flex; align-items: center; gap: 22px; padding: 18px 22px; border-radius: var(--radius-lg); background: var(--card-bg); border: var(--border-w) solid var(--card-border); max-width: 520px; }
  .ring { position: relative; flex: none; width: 112px; height: 112px; }
  svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  .track { fill: none; stroke: var(--surface-3); stroke-width: 9; }
  .arc { fill: none; stroke: var(--accent); stroke-width: 9; stroke-linecap: round; transition: stroke-dashoffset 900ms var(--ease); filter: drop-shadow(0 0 6px var(--accent-glow)); }
  .mid { position: absolute; inset: 0; display: grid; place-items: center; color: var(--text); }
  .met .mid { color: var(--accent); }
  .mid b { font-size: 26px; font-family: var(--font-display); font-weight: 700; font-variant-numeric: tabular-nums; }
  .mid small { font-size: 13px; opacity: 0.6; margin-left: 1px; }
  .info { min-width: 0; display: flex; flex-direction: column; gap: 6px; }
  p { margin: 0; }
  .big { font-size: 22px; font-weight: 700; font-family: var(--font-display); font-variant-numeric: tabular-nums; }
  .big span { font-size: 13px; font-weight: 500; color: var(--text-2); font-family: var(--font-ui); }
  .sub { font-size: 12.5px; color: var(--text-3); }
  .streak { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin-top: 4px; }
  .flame { display: inline-flex; align-items: center; gap: 5px; font-size: 13px; font-weight: 700; color: var(--text-3); }
  .flame.on { color: var(--warn); }
  .next { font-size: 11.5px; color: var(--text-3); }
  .badges { display: flex; gap: 6px; list-style: none; margin: 4px 0 0; padding: 0; }
  .badges li { display: inline-flex; align-items: center; gap: 4px; height: 24px; padding: 0 9px; border-radius: var(--radius-pill); background: var(--surface); color: var(--text-3); font-size: 11.5px; font-weight: 700; }
  .badges li.got { background: var(--accent-soft); color: var(--accent); }
  @media (max-width: 480px) { .w { flex-direction: column; align-items: flex-start; } }
  @media (prefers-reduced-motion: reduce) { .arc { transition: none; } }
</style>
