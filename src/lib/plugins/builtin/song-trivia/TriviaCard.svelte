<script lang="ts">
  import { Lightbulb, X } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import type { Rx } from '../shared/rx.svelte'
  import type { TriviaView } from '../song-trivia'
  import { prefersReducedMotion } from '../shared/lyrics.svelte'

  let { api, view, hold, where }: { api: PluginApi; view: Rx<TriviaView>; hold: number; where: string } = $props()

  const reduced = prefersReducedMotion()
  let open = $state(false)
  let i = $state(0)
  let seen = -1

  const allowed = $derived(where === 'always' || api.app.fullscreen)
  const facts = $derived(view.value.facts)
  const fact = $derived(facts[Math.min(i, Math.max(0, facts.length - 1))])

  // Leaving the song or the fullscreen view closes it.
  const tid = $derived(view.value.trackId)
  $effect(() => { tid; open = false })
  $effect(() => { if (!allowed) open = false })

  // A bump of `show` starts a run through the facts; the card closes itself at the end.
  $effect(() => {
    const s = view.value.show
    if (seen < 0) { seen = s; return }
    if (s === seen) return
    seen = s
    i = 0
    open = true
  })

  $effect(() => {
    if (!open) return
    const n = facts.length
    const cur = i // tracked, so each new fact restarts the timer
    const id = setTimeout(() => {
      if (cur + 1 < n) i = cur + 1
      else open = false
    }, Math.max(2, hold) * 1000)
    return () => clearTimeout(id)
  })

  const show = $derived(open && allowed && !!fact && !!api.player.current)
</script>

{#if show && fact}
  <aside class="trivia" class:still={reduced} aria-live="polite">
    <button class="close" onclick={() => (open = false)} aria-label="Close trivia"><X size={14} /></button>
    <div class="ic"><Lightbulb size={18} /></div>
    {#key fact.id}
      <div class="body" class:still={reduced}>
        <div class="kicker">{fact.kicker}</div>
        <p>{fact.text}</p>
      </div>
    {/key}
    {#if facts.length > 1}
      <div class="dots" aria-hidden="true">
        {#each facts as f, k (f.id)}<i class:on={k === i} class:done={k < i}></i>{/each}
      </div>
    {/if}
  </aside>
{/if}

<style>
  .trivia { position: fixed; left: clamp(16px, 3vw, 44px); bottom: calc(var(--player-h, 0px) + 28px); z-index: 850; width: min(340px, calc(100vw - 32px)); padding: 14px 16px 14px 14px; display: grid; grid-template-columns: auto 1fr; gap: 12px; border-radius: var(--radius-lg); background: rgb(12 12 16 / 0.62); color: #fff; border: 1px solid rgb(255 255 255 / 0.14); backdrop-filter: blur(22px) saturate(1.3); -webkit-backdrop-filter: blur(22px) saturate(1.3); box-shadow: 0 18px 50px rgb(0 0 0 / 0.4); animation: in 420ms var(--ease, ease) both; }
  .trivia.still { animation: none; }
  .ic { width: 34px; height: 34px; display: grid; place-items: center; border-radius: 50%; background: rgb(var(--accent-rgb) / 0.28); color: var(--accent); }
  .kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; color: var(--accent); }
  p { margin: 3px 0 0; font-size: 14px; line-height: 1.42; color: rgb(255 255 255 / 0.92); }
  .body { animation: swap 360ms var(--ease, ease) both; min-height: 52px; }
  .body.still { animation: none; }
  .close { position: absolute; top: 6px; right: 6px; width: 22px; height: 22px; display: grid; place-items: center; border: 0; border-radius: 50%; background: transparent; color: rgb(255 255 255 / 0.55); cursor: pointer; }
  .close:hover { background: rgb(255 255 255 / 0.12); color: #fff; }
  .dots { grid-column: 2; display: flex; gap: 5px; }
  .dots i { width: 16px; height: 3px; border-radius: 3px; background: rgb(255 255 255 / 0.2); transition: background 300ms; }
  .dots i.on { background: var(--accent); }
  .dots i.done { background: rgb(255 255 255 / 0.55); }
  @keyframes in { from { opacity: 0; transform: translateY(14px) scale(0.98); } }
  @keyframes swap { from { opacity: 0; transform: translateY(6px); } }
  @media (prefers-reduced-motion: reduce) { .trivia, .body { animation: none; } .dots i { transition: none; } }
</style>
