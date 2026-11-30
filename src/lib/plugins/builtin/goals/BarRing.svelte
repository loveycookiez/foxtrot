<script lang="ts">
  import { Check, Flame } from '@lucide/svelte'
  import type { createGoals } from './state.svelte'

  let { goals }: { goals: ReturnType<typeof createGoals> } = $props()

  const R = 9
  const C = 2 * Math.PI * R
  const mins = $derived(Math.floor(goals.todayMs / 60000))
  const goalMin = $derived(Math.round(goals.goalMs / 60000))
</script>

<div class="g" class:met={goals.met} title="{mins} of {goalMin} min today{goals.streak ? ` · ${goals.streak}-day streak` : ''}" role="img" aria-label="Daily listening goal: {mins} of {goalMin} minutes">
  <span class="ring">
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
      <circle cx="12" cy="12" r={R} class="track" />
      <circle cx="12" cy="12" r={R} class="arc" stroke-dasharray={C} stroke-dashoffset={C * (1 - goals.progress)} />
    </svg>
    {#if goals.met}<Check size={11} strokeWidth={3} class="ck" />{/if}
  </span>
  <span class="txt">{mins}<small>/{goalMin}m</small></span>
  {#if goals.streak > 0}<span class="st"><Flame size={12} fill="currentColor" />{goals.streak}</span>{/if}
</div>

<style>
  .g { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 8px 0 4px; border-radius: var(--radius-pill); color: var(--text-2); cursor: default; }
  .g.met { color: var(--accent); background: var(--accent-soft); }
  .ring { position: relative; display: grid; place-items: center; width: 24px; height: 24px; }
  svg { transform: rotate(-90deg); }
  .track { fill: none; stroke: currentColor; stroke-width: 2.4; opacity: 0.18; }
  .arc { fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linecap: round; transition: stroke-dashoffset 600ms var(--ease); }
  .ring :global(.ck) { position: absolute; }
  .txt { font-size: 12.5px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .txt small { font-size: 10.5px; font-weight: 500; opacity: 0.65; margin-left: 1px; }
  .st { display: inline-flex; align-items: center; gap: 2px; font-size: 12px; font-weight: 700; color: var(--warn); }
  @media (prefers-reduced-motion: reduce) { .arc { transition: none; } }
</style>
