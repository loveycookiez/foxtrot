<script lang="ts">
  import Cover from './Cover.svelte'
  import Empty from './Empty.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { player } from '../api'
  import { guard } from '../stores/toasts.svelte'
  import { fmtTime } from '../util/format'
  import { X, ListMusic, Trash2 } from '@lucide/svelte'

  let drag = $state<number | null>(null)
  let over = $state<number | null>(null)
  let limit = $state(150)
  const idx = $derived(p.s.queueIndex ?? -1)
  const upNext = $derived(p.s.queue.slice(idx + 1, idx + 1 + limit))
  const ctx = $derived(describe(p.s.context))

  function describe(c: string | null) {
    if (!c) return ''
    const [k, v] = c.split(':')
    return k === 'playlist' ? 'Playing from playlist' : k === 'radio' ? 'Radio' : k === 'album' ? `Album: ${v}` : k === 'artist' ? `Artist: ${v}` : 'Playing from library'
  }
  function drop(to: number) {
    if (drag === null || drag === to) { drag = over = null; return }
    void guard(player.queueMove(drag, to))
    drag = over = null
  }
</script>

<div class="q">
  {#if !p.current}
    <Empty icon={ListMusic} title="Queue is empty" text="Play something or add songs with “Add to queue”." compact />
  {:else}
    <div class="scroll">
      <div class="lab">Now playing</div>
      <div class="it cur">
        <Cover path={p.current.coverPath} title={p.current.title} size={40} radius={8} />
        <div class="m"><div class="ellip t acc">{p.current.title}</div><div class="ellip a dim">{p.current.artist}</div></div>
        <span class="dim d">{fmtTime(p.current.durationMs)}</span>
      </div>
      <div class="lab row">
        <span>Next up {#if ctx}<span class="dim">· {ctx}</span>{/if}</span>
        {#if upNext.length}<button class="btn sm ghost" onclick={() => void guard(player.queueClear())}><Trash2 size={13} /> Clear</button>{/if}
      </div>
      {#each upNext as t, k (idx + 1 + k)}
        {@const qi = idx + 1 + k}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="it" class:over={over === qi && drag !== qi}
          draggable="true"
          ondragstart={(e) => { drag = qi; e.dataTransfer!.effectAllowed = 'move'; e.dataTransfer!.setData('text/plain', String(qi)) }}
          ondragover={(e) => { if (drag !== null) { e.preventDefault(); over = qi } }}
          ondrop={() => drop(qi)}
          ondragend={() => (drag = over = null)}
          ondblclick={() => void guard(player.queueJump(qi))}
        >
          <Cover path={t.coverPath} title={t.title} size={40} radius={8} />
          <button class="m" onclick={() => void guard(player.queueJump(qi))}>
            <div class="ellip t">{t.title}</div><div class="ellip a dim">{t.artist}</div>
          </button>
          <span class="dim d">{fmtTime(t.durationMs)}</span>
          <button class="icon-btn sm rm" aria-label="Remove from queue" onclick={() => void guard(player.queueRemove(qi))}><X size={14} /></button>
        </div>
      {:else}
        <div class="dim none">Nothing up next</div>
      {/each}
      {#if p.s.queue.length - idx - 1 > limit}
        <button class="btn sm" style="margin:10px auto;display:flex" onclick={() => (limit += 200)}>Show more</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .q { height: 100%; min-height: 0; }
  .scroll { height: 100%; overflow-y: auto; padding: 4px 8px 16px; }
  .lab { font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: var(--text-3); padding: 12px 8px 6px; }
  .lab.row { display: flex; justify-content: space-between; align-items: center; padding-right: 0; }
  .it { display: flex; align-items: center; gap: 10px; padding: 5px 8px; border-radius: var(--radius-md); position: relative; }
  .it:hover { background: var(--surface); }
  .it.cur { background: var(--accent-soft); }
  .it.over { box-shadow: 0 -2px 0 var(--accent); }
  .m { flex: 1; min-width: 0; text-align: left; }
  .t { font-size: 13px; font-weight: 550; }
  .a { font-size: 12px; }
  .d { font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .rm { opacity: 0; }
  .it:hover .rm { opacity: 1; }
  .none { padding: 16px 8px; font-size: 13px; }
</style>
