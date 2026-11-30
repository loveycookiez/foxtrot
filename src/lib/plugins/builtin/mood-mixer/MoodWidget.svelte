<script lang="ts">
  import { Waves, Zap, CloudRain, Brain, Clock, LoaderCircle } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import { MOODS, suggestMood, type MoodId } from './engine'

  let { api, make, useTime }: { api: PluginApi; make: (id: MoodId) => Promise<void>; useTime: boolean } = $props()

  const ICONS = { chill: Waves, energetic: Zap, sad: CloudRain, focus: Brain } as const
  let busy = $state<MoodId | null>(null)
  let hour = $state(new Date().getHours())
  const suggested = $derived(useTime ? suggestMood(new Date(new Date().setHours(hour))) : null)
  const active = $derived((api.player.state.context ?? '').startsWith('mood:') ? (api.player.state.context ?? '').slice(5) : null)
  const empty = $derived(api.library.tracks.length < 5)

  $effect(() => {
    const id = setInterval(() => (hour = new Date().getHours()), 5 * 60000)
    return () => clearInterval(id)
  })

  async function go(id: MoodId) {
    if (busy) return
    busy = id
    try { await make(id) } catch (e) { api.log('mix failed', e) } finally { busy = null }
  }
</script>

<div class="mm">
  {#if suggested}
    <p class="hint"><Clock size={13} /> {hour >= 22 || hour < 6 ? 'Late one' : hour < 12 ? 'Morning' : hour < 18 ? 'Afternoon' : 'Evening'}: <b>{MOODS.find((m) => m.id === suggested)?.label}</b> suits the hour.</p>
  {/if}
  <div class="grid">
    {#each MOODS as m (m.id)}
      {@const Icon = ICONS[m.id]}
      <button class="mood" class:sug={suggested === m.id} class:on={active === m.id} style:--h={m.hue} disabled={empty || !!busy} onclick={() => go(m.id)}>
        <span class="ic">{#if busy === m.id}<span class="spin"><LoaderCircle size={20} /></span>{:else}<Icon size={20} />{/if}</span>
        <span class="tx"><b>{m.label}</b><small>{m.blurb}</small></span>
      </button>
    {/each}
  </div>
  {#if empty}<p class="hint">Your library needs a few songs first.</p>{/if}
</div>

<style>
  .mm { display: flex; flex-direction: column; gap: 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 10px; }
  .mood { --c: hsl(var(--h) 75% 62%); position: relative; display: flex; align-items: center; gap: 12px; padding: 14px; text-align: left; border-radius: var(--radius-lg); border: var(--border-w, 1px) solid var(--card-border, var(--border)); background: linear-gradient(135deg, hsl(var(--h) 70% 55% / 0.16), transparent 70%), var(--card-bg, var(--surface)); color: var(--text); cursor: pointer; overflow: hidden; transition: transform var(--t, 180ms) var(--ease, ease), border-color var(--t, 180ms), background var(--t, 180ms); }
  .mood:hover:not(:disabled) { transform: translateY(-2px); border-color: var(--c); }
  .mood:disabled { opacity: 0.55; cursor: default; }
  .mood.sug { border-color: hsl(var(--h) 70% 60% / 0.6); }
  .mood.on { border-color: var(--c); box-shadow: 0 0 0 1px var(--c) inset; }
  .ic { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border-radius: 50%; background: hsl(var(--h) 75% 60% / 0.2); color: var(--c); }
  .tx { display: flex; flex-direction: column; min-width: 0; }
  .tx b { font-size: 14.5px; font-weight: 700; }
  .tx small { color: var(--text-2); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hint { margin: 0; display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--text-2); }
  .hint :global(svg) { color: var(--accent); }
  .spin { display: inline-flex; animation: spin 900ms linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } .mood { transition: none; } .mood:hover:not(:disabled) { transform: none; } }
</style>
