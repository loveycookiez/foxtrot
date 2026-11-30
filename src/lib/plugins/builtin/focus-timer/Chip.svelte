<script lang="ts">
  import { Play, Pause, SkipForward, RotateCcw, Coffee, Brain } from '@lucide/svelte'
  import type { createTimer } from './timer.svelte'

  let { timer }: { timer: ReturnType<typeof createTimer> } = $props()

  const label = $derived.by(() => {
    const t = Math.ceil(timer.remaining / 1000)
    return `${String(Math.floor(t / 60)).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`
  })
  const R = 9
  const C = 2 * Math.PI * R
  const brk = $derived(timer.phase !== 'focus')
  const name = $derived(timer.phase === 'focus' ? `Focus ${timer.round}/${timer.rounds}` : timer.phase === 'short' ? 'Short break' : 'Long break')
</script>

<div class="ft" class:brk class:on={timer.running} role="group" aria-label="Focus timer">
  <button class="main" onclick={() => timer.toggle()} title="{name}. {timer.running ? 'Click to pause' : 'Click to start'}. {timer.doneToday} rounds done today." aria-label={timer.running ? 'Pause focus timer' : 'Start focus timer'}>
    <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
      <circle cx="12" cy="12" r={R} class="track" />
      <circle cx="12" cy="12" r={R} class="arc" stroke-dasharray={C} stroke-dashoffset={C * (1 - timer.progress)} />
    </svg>
    <span class="ico">
      {#if timer.running}<Pause size={9} fill="currentColor" />{:else if brk}<Coffee size={10} />{:else if timer.started}<Play size={9} fill="currentColor" />{:else}<Brain size={10} />{/if}
    </span>
    <span class="time">{label}</span>
  </button>
  {#if timer.started}
    <button class="icon-btn sm" onclick={() => timer.skip()} aria-label="Skip to the next phase" title="Skip"><SkipForward size={13} /></button>
    <button class="icon-btn sm" onclick={() => timer.reset()} aria-label="Reset focus timer" title="Reset"><RotateCcw size={13} /></button>
  {/if}
</div>

<style>
  .ft { display: inline-flex; align-items: center; gap: 2px; height: 30px; padding: 0 4px 0 2px; border-radius: var(--radius-pill); color: var(--text-2); transition: background var(--t) var(--ease), color var(--t) var(--ease); }
  .ft.on { background: var(--accent-soft); color: var(--accent); }
  .ft.brk.on { background: color-mix(in srgb, var(--success) 16%, transparent); color: var(--success); }
  .main { position: relative; display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 8px 0 4px; border-radius: var(--radius-pill); color: inherit; }
  .main:hover { background: var(--hover); }
  svg { flex: none; transform: rotate(-90deg); }
  .track { fill: none; stroke: currentColor; stroke-width: 2; opacity: 0.2; }
  .arc { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; transition: stroke-dashoffset 300ms linear; }
  .ico { position: absolute; left: 4px; width: 22px; height: 22px; display: grid; place-items: center; }
  .time { font-variant-numeric: tabular-nums; font-size: 12.5px; font-weight: 600; letter-spacing: 0.01em; min-width: 38px; }
  @media (prefers-reduced-motion: reduce) { .arc, .ft { transition: none; } }
</style>
