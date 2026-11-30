<script lang="ts">
  import { Moon, Plus, X } from '@lucide/svelte'
  import type { Rx } from '../shared/rx.svelte'
  import type { SleepView } from '../sleep-sounds'

  let { view, presets, defaultMinutes, start, cancel, extend }: {
    view: Rx<SleepView>
    presets: number[]
    defaultMinutes: number
    start: (m: number) => void
    cancel: () => void
    extend: (m: number) => void
  } = $props()

  let open = $state(false)
  let custom = $state('')
  let now = $state(Date.now())
  let root = $state<HTMLElement>()

  const on = $derived(view.value.endAt !== null)
  const left = $derived(on ? Math.max(0, (view.value.endAt ?? 0) - now) : 0)
  const fading = $derived(on && view.value.factor < 1)

  $effect(() => {
    if (!on && !open) return
    now = Date.now()
    const id = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(id)
  })

  $effect(() => {
    if (!open) return
    const down = (e: PointerEvent) => { if (root && !root.contains(e.target as Node)) open = false }
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') open = false }
    window.addEventListener('pointerdown', down, true)
    window.addEventListener('keydown', key)
    return () => { window.removeEventListener('pointerdown', down, true); window.removeEventListener('keydown', key) }
  })

  function label(ms: number): string {
    const s = Math.ceil(ms / 1000)
    const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60
    return h ? `${h}:${String(m).padStart(2, '0')}h` : m >= 10 ? `${m}m` : `${m}:${String(sec).padStart(2, '0')}`
  }
  function pick(m: number) { start(m); open = false }
  function submitCustom(e: Event) {
    e.preventDefault()
    const n = Math.round(Number(custom))
    if (n > 0 && n <= 600) { pick(n); custom = '' }
  }
</script>

<div class="wrap" bind:this={root}>
  <button class="icon-btn moon" class:on class:fading title={on ? `Sleep timer: ${label(left)} left` : 'Sleep timer'} aria-label="Sleep timer" aria-expanded={open} onclick={() => (open = !open)}>
    <Moon size={16} fill={on ? 'currentColor' : 'none'} />
    {#if on}<span class="left">{label(left)}</span>{/if}
  </button>
  {#if open}
    <div class="pop" role="dialog" aria-label="Sleep timer">
      <div class="head">
        <Moon size={14} />
        <span>{on ? `Pausing in ${label(left)}` : 'Fall asleep to music'}</span>
      </div>
      {#if on}
        <div class="bar"><i style:width="{Math.min(100, Math.max(0, 100 - (left / Math.max(1, view.value.totalMs)) * 100))}%"></i></div>
        <p class="hint">{fading ? `Volume at ${Math.round(view.value.factor * 100)}% of where you left it.` : 'The volume starts easing down near the end.'}</p>
        <div class="row">
          <button class="chip" onclick={() => extend(15)}><Plus size={12} /> 15 min</button>
          <button class="chip danger" onclick={() => { cancel(); open = false }}><X size={12} /> Cancel</button>
        </div>
      {:else}
        <div class="chips">
          {#each presets as m (m)}
            <button class="chip" class:def={m === defaultMinutes} onclick={() => pick(m)}>{m} min</button>
          {/each}
        </div>
        <form class="row" onsubmit={submitCustom}>
          <input type="number" min="1" max="600" placeholder="Custom minutes" bind:value={custom} aria-label="Custom minutes" />
          <button class="chip" type="submit" disabled={!custom}>Start</button>
        </form>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap { position: relative; display: inline-flex; }
  .moon { gap: 5px; width: auto; min-width: 32px; padding: 0 8px; }
  .moon.on { color: var(--accent); }
  .left { font-size: 11.5px; font-weight: 650; font-variant-numeric: tabular-nums; }
  .moon.fading :global(svg) { animation: breathe 4s ease-in-out infinite; }
  .pop { position: absolute; right: 0; bottom: calc(100% + 10px); z-index: 60; width: 232px; padding: 12px; border-radius: var(--radius-lg); background: var(--menu-bg, var(--bg-2)); border: var(--border-w, 1px) solid var(--border-strong); box-shadow: var(--shadow-lg); display: flex; flex-direction: column; gap: 10px; animation: pop 160ms var(--ease, ease) both; }
  .head { display: flex; align-items: center; gap: 7px; font-weight: 650; font-size: 13px; color: var(--text); }
  .head :global(svg) { color: var(--accent); }
  .hint { margin: 0; font-size: 12px; color: var(--text-3); }
  .bar { height: 4px; border-radius: 4px; background: var(--surface-2); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--accent); border-radius: 4px; transition: width 1s linear; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .row { display: flex; gap: 6px; align-items: center; }
  .chip { display: inline-flex; align-items: center; gap: 4px; height: 28px; padding: 0 11px; border-radius: var(--radius-pill); background: var(--surface-2); color: var(--text); font-size: 12.5px; font-weight: 600; border: 0; cursor: pointer; transition: background var(--t, 180ms); }
  .chip:hover:not(:disabled) { background: var(--hover); }
  .chip.def { background: var(--accent-soft); color: var(--accent); }
  .chip.danger { color: var(--danger); }
  .chip:disabled { opacity: 0.45; cursor: default; }
  input { flex: 1; min-width: 0; height: 28px; padding: 0 10px; border-radius: var(--radius-pill); background: var(--input-bg, var(--surface)); border: 1px solid var(--border); color: var(--text); font-size: 12.5px; }
  @keyframes breathe { 50% { opacity: 0.55; } }
  @keyframes pop { from { opacity: 0; transform: translateY(6px) scale(0.98); } }
  @media (prefers-reduced-motion: reduce) { .moon.fading :global(svg), .pop { animation: none; } .bar i { transition: none; } }
</style>
