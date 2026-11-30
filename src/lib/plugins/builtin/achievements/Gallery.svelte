<script lang="ts">
  import { Lock } from '@lucide/svelte'
  import type { Rx } from '../shared/rx.svelte'
  import { BADGES, type AchView } from './defs'
  import { fmtDate } from '../../../util/format'

  let { view, compact = false }: { view: Rx<AchView>; compact?: boolean } = $props()

  const count = $derived(Object.keys(view.value.unlocked).length)
  const list = $derived(
    BADGES.map((b) => {
      const at = view.value.unlocked[b.id]
      const val = Math.min(b.goal, view.value.progress[b.id] ?? 0)
      return { b, at, val, pct: Math.round((val / b.goal) * 100) }
    }),
  )
</script>

<section class="ach" class:compact>
  <p class="sum"><b>{count}</b> of {BADGES.length} unlocked</p>
  <div class="grid">
    {#each list as { b, at, val, pct } (b.id)}
      {@const Icon = b.icon}
      <article class="badge" class:got={!!at} style:--h={b.hue} title={at ? `${b.blurb}. Unlocked ${fmtDate(at)}` : `${b.blurb}. ${val} / ${b.goal} ${b.unit}`}>
        <div class="medal">
          {#if at}<Icon size={compact ? 20 : 24} />{:else}<Lock size={compact ? 16 : 18} />{/if}
        </div>
        <div class="tx">
          <b>{b.name}</b>
          {#if !compact}<span class="bl">{b.blurb}</span>{/if}
          {#if at}
            <span class="when">Unlocked {fmtDate(at)}</span>
          {:else}
            <div class="bar"><i style:width="{pct}%"></i></div>
            <span class="when">{val.toLocaleString()} / {b.goal.toLocaleString()} {b.unit}</span>
          {/if}
        </div>
      </article>
    {/each}
  </div>
</section>

<style>
  .ach { display: flex; flex-direction: column; gap: 10px; margin-top: 4px; }
  .sum { margin: 0; font-size: 12.5px; color: var(--text-2); }
  .sum b { color: var(--accent); font-size: 15px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 10px; }
  .compact .grid { grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); }
  .badge { display: flex; gap: 12px; align-items: center; padding: 12px; border-radius: var(--radius-lg); border: var(--border-w, 1px) solid var(--card-border, var(--border)); background: var(--card-bg, var(--surface)); transition: border-color var(--t, 180ms), transform var(--t, 180ms) var(--ease, ease); }
  .badge.got { border-color: hsl(var(--h) 70% 58% / 0.55); background: linear-gradient(135deg, hsl(var(--h) 70% 55% / 0.16), transparent 75%), var(--card-bg, var(--surface)); }
  .badge.got:hover { transform: translateY(-2px); }
  .medal { flex: none; width: 46px; height: 46px; border-radius: 50%; display: grid; place-items: center; background: var(--surface-2); color: var(--text-3); }
  .compact .medal { width: 38px; height: 38px; }
  .got .medal { color: #fff; background: radial-gradient(circle at 30% 25%, hsl(var(--h) 80% 60%), hsl(var(--h) 75% 40%)); box-shadow: 0 4px 16px hsl(var(--h) 80% 50% / 0.4), inset 0 1px 0 rgb(255 255 255 / 0.35); }
  .tx { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1; }
  .tx b { font-size: 14px; font-weight: 700; color: var(--text); }
  .badge:not(.got) .tx b { color: var(--text-2); }
  .bl { font-size: 12px; color: var(--text-2); line-height: 1.3; }
  .when { font-size: 11.5px; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .got .when { color: color-mix(in srgb, hsl(var(--h) 75% 42%) 65%, var(--text)); }
  .bar { height: 4px; border-radius: 4px; background: var(--surface-2); overflow: hidden; margin-top: 4px; }
  .bar i { display: block; height: 100%; border-radius: 4px; background: var(--accent); transition: width 600ms var(--ease, ease); }
  @media (prefers-reduced-motion: reduce) { .badge, .bar i { transition: none; } .badge.got:hover { transform: none; } }
</style>
