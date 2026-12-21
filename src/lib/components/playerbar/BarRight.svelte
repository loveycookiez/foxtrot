<script lang="ts">
  /** The right-hand button group shared by every player bar: plugin chips, sleep, lyrics, queue, mini, fullscreen, volume, in the user's order. */
  import PluginOutlet from '../plugins/PluginOutlet.svelte'
  import Slider from '../Slider.svelte'
  import { MOD } from '../../util/platform'
  import { toggleFullscreen } from '../../fullscreen'
  import { playerStore as p } from '../../stores/player.svelte'
  import { layout } from '../../stores/layout.svelte'
  import { isPluginBarId, pluginBarId } from '../../layouts/playerBar'
  import { windowApi } from '../../api'
  import { guard } from '../../stores/toasts.svelte'
  import { word } from '../../appearances/registry'
  import { wheel, sleepMenu, fitSlot, type BarModel } from './model.svelte'
  import { Volume2, Volume1, VolumeX, ListMusic, Mic2, Timer, PictureInPicture2, Maximize } from '@lucide/svelte'

  let { model, labels = false }: {
    model: BarModel
    /** Show a small caption under each button (hi-fi deck look). */
    labels?: boolean
  } = $props()

  const vol = $derived(p.s.muted ? 0 : p.s.volume)
</script>

<div class="right" class:labels use:fitSlot={'right'}>
  {#each model.bar as b (b.id)}
    {#if !b.visible}
      <!-- hidden in Settings > Layout -->
    {:else if isPluginBarId(b.id)}
      <div class="slot"><PluginOutlet entries={model.rightItems.filter((x) => pluginBarId(x.pluginId) === b.id)} compact /></div>
    {:else if b.id === 'sleep'}
      <button class="icon-btn" class:on={model.sleepActive} onclick={sleepMenu} aria-label="Sleep timer" title={model.sleepActive ? 'Sleep timer active' : 'Sleep timer'}><Timer size={17} />{#if labels}<small>SLEEP</small>{/if}</button>
    {:else if b.id === 'lyrics'}
      <button class="icon-btn" class:on={layout.d.rightOpen && layout.d.rightTab === 'lyrics'} onclick={() => layout.openRight('lyrics')} aria-label="Lyrics" title="Lyrics ({MOD}+L)"><Mic2 size={17} />{#if labels}<small>{word('bar.lyrics', 'Lyrics')}</small>{/if}</button>
    {:else if b.id === 'queue'}
      <button class="icon-btn" class:on={layout.d.rightOpen && layout.d.rightTab === 'queue'} onclick={() => layout.openRight('queue')} aria-label="Queue" title="Queue ({MOD}+Q)"><ListMusic size={17} />{#if labels}<small>{word('bar.queue', 'Queue')}</small>{/if}</button>
    {:else if b.id === 'mini'}
      <button class="icon-btn" onclick={() => void guard(windowApi.toggleMini())} aria-label="Mini player" title="Mini player"><PictureInPicture2 size={16} />{#if labels}<small>MINI</small>{/if}</button>
    {:else if b.id === 'fullscreen'}
      <button class="icon-btn" onclick={() => void toggleFullscreen()} aria-label="Fullscreen player" title="Fullscreen (F)"><Maximize size={16} />{#if labels}<small>FULL</small>{/if}</button>
    {:else if b.id === 'volume'}
      <div class="vol" onwheel={wheel} role="group" aria-label="Volume">
        <button class="icon-btn" onclick={() => void p.toggleMute()} aria-label={p.s.muted ? 'Unmute' : 'Mute'} title="Mute (M)">
          {#if vol === 0}<VolumeX size={17} />{:else if vol < 0.5}<Volume1 size={17} />{:else}<Volume2 size={17} />{/if}
        </button>
        <Slider value={vol} min={0} max={1} step={0.01} label="Volume" oninput={(v) => void p.setVolume(v)} />
      </div>
    {/if}
  {/each}
</div>

<style>
  .right { display: flex; align-items: center; justify-content: flex-end; gap: 2px; min-width: 0; }
  .slot { display: flex; align-items: center; gap: 2px; flex: none; min-width: 0; }
  .vol { display: flex; align-items: center; width: 110px; gap: 2px; margin-left: 4px; flex: none; }
  .labels .icon-btn { display: inline-flex; flex-direction: column; gap: 1px; width: auto; min-width: 38px; height: 40px; padding: 0 4px; }
  .labels small { font-size: 8.5px; letter-spacing: 0.08em; text-transform: uppercase; line-height: 1; color: var(--text-3); font-weight: 700; }
  .labels .icon-btn.on small { color: inherit; }
  /* narrow-window tiers: the bar element carries the nwN classes (see BarModel.tier) */
  :global(.nw1) .vol :global(input) { display: none; }
  :global(.nw1) .vol { width: auto; }
  :global(.nw2) .right :global([aria-label="Mini player"]), :global(.nw2) .right :global([aria-label="Sleep timer"]) { display: none; }
  :global(.nw3) .right :global([aria-label="Fullscreen player"]) { display: none; }
  :global(.nw4) .vol, :global(.nw4) .right :global([aria-label="Lyrics"]), :global(.nw4) .slot { display: none; }
  @media (max-width: 1180px) { .vol { width: 76px; } }
  @media (max-width: 1040px) { .vol :global(input) { display: none; } .vol { width: auto; } }
</style>
