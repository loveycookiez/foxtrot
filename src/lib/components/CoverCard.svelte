<script lang="ts">
  import Cover from './Cover.svelte'
  import PlaylistArt from './art/PlaylistArt.svelte'
  import type { Playlist } from '../api'
  import { Play } from '@lucide/svelte'

  let { path = null, title, subtitle = '', round = false, playlist, onclick, onplay, oncontext }:
    { path?: string | null; playlist?: Playlist; title: string; subtitle?: string; round?: boolean; onclick?: () => void; onplay?: () => void; oncontext?: (e: MouseEvent) => void } = $props()
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="card" oncontextmenu={oncontext}>
  <div class="art">
    <button class="hit" onclick={onclick} aria-label={title}>{#if playlist}<PlaylistArt {playlist} fill radius={14} />{:else}<Cover {path} {title} fill radius={round ? 999 : 14} round={round} />{/if}</button>
    {#if onplay}
      <button class="pl" onclick={(e) => { e.stopPropagation(); onplay() }} aria-label="Play {title}"><Play size={18} fill="currentColor" style="margin-left:2px" /></button>
    {/if}
  </div>
  <button class="tt ellip" onclick={onclick} class:ctr={round}>{title}</button>
  {#if subtitle}<div class="st ellip dim" class:ctr={round}>{subtitle}</div>{/if}
</div>

<style>
  .card { min-width: 0; padding: 10px; border-radius: calc(16px * var(--radius-scale)); transition: background var(--t); }
  .card:hover { background: var(--surface); }
  .art { position: relative; margin-bottom: 10px; }
  .hit { display: block; width: 100%; border-radius: calc(14px * var(--radius-scale)); transition: transform var(--t) var(--ease); }
  .card:hover .hit { transform: translateY(-2px); }
  .pl { position: absolute; right: 8px; bottom: 8px; width: 40px; height: 40px; border-radius: 50%; background: var(--accent); color: var(--on-accent); display: grid; place-items: center; opacity: 0; transform: translateY(8px); transition: opacity var(--t), transform var(--t) var(--ease); box-shadow: 0 6px 18px rgb(0 0 0 / 0.45); }
  .card:hover .pl, .pl:focus-visible { opacity: 1; transform: none; }
  .pl:hover { filter: brightness(1.12); transform: scale(1.06); }
  .tt { display: block; width: 100%; text-align: left; font-weight: 600; font-size: 13.5px; }
  .tt:hover { text-decoration: underline; }
  .st { font-size: 12px; }
  .ctr { text-align: center; }
</style>
