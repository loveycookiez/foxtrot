<script lang="ts">
  /** Visualizer preset cards with live previews (they animate while music plays). */
  import Visualizer from '../Visualizer.svelte'
  import { layout } from '../../stores/layout.svelte'
  import { pickableVisualizers } from '../../visualizers/registry'
  import { Check } from '@lucide/svelte'
</script>

<div class="vg">
  {#each pickableVisualizers as v (v.id)}
    {@const on = layout.d.vizStyle === v.id}
    <button class="vc" class:on onclick={() => layout.set({ vizStyle: v.id, vizEnabled: true })} aria-pressed={on} title={v.description}>
      <div class="pv" class:ring={v.placement === 'ring'}><Visualizer style={v.id} fps={30} label="{v.name} preview" /></div>
      <div class="nm"><span class="ellip">{v.name}</span>{#if on}<span class="ok"><Check size={11} /></span>{/if}</div>
      <div class="ds dim">{v.description}</div>
    </button>
  {/each}
</div>

<style>
  .vg { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 10px; padding: 12px 0 16px; }
  .vc { display: flex; flex-direction: column; gap: 4px; padding: 8px; text-align: left; border-radius: var(--radius-lg); border: var(--border-w) solid var(--border); background: var(--card-bg); transition: border-color var(--t), box-shadow var(--t); min-width: 0; }
  .vc.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .pv { height: 64px; border-radius: var(--radius); background: var(--bg-2); overflow: hidden; }
  .nm { display: flex; align-items: center; gap: 6px; font-weight: 650; font-size: 13px; padding: 2px 2px 0; min-width: 0; }
  .ok { margin-left: auto; width: 16px; height: 16px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; }
  .ds { font-size: 11.5px; line-height: 1.35; padding: 0 2px 2px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
</style>
