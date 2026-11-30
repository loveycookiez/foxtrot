<script lang="ts">
  /** First launch after an update (and onboarding for new installs): a tour of what can be customised. */
  import Modal from './Modal.svelte'
  import { ui } from '../stores/ui.svelte'
  import { nav } from '../stores/router.svelte'
  import { themeManager } from '../themes/manager.svelte'
  import { layouts } from '../layouts/registry'
  import { pickableVisualizers } from '../visualizers/registry'
  import { fsStyles } from '../fullscreen/registry'
  import { pluginDefs } from '../plugins/registry'
  import { MOD } from '../util/platform'
  import { Palette, LayoutTemplate, AudioLines, Maximize2, Puzzle, Command, Search } from '@lucide/svelte'

  const close = () => (ui.whatsNew = false)
  function go(fn: () => void) { close(); fn() }
  const swatches = $derived(themeManager.all.slice(0, 10))
</script>

<Modal title="What's new in Foxtrot" width={640} onclose={close}>
  <p class="lead">Make the player yours. Everything below can be changed any time, and nothing is switched on without you.</p>

  <div class="sw" aria-hidden="true">
    {#each swatches as t}<i style:background="linear-gradient(135deg, {t.preview.bg} 50%, {t.preview.accent} 50%)" style:border-color={t.preview.surface} title={t.name}></i>{/each}
  </div>

  <div class="grid">
    <button class="card-b" onclick={() => go(() => (ui.appearance = true))}>
      <span class="ic"><Palette size={18} /></span>
      <b>{themeManager.all.length} themes</b>
      <small>Dark, light, retro and more. Hover a theme in the Appearance menu to preview it live.</small>
    </button>
    <button class="card-b" onclick={() => go(() => nav.settings('layout'))}>
      <span class="ic"><LayoutTemplate size={18} /></span>
      <b>{layouts.length} layouts</b>
      <small>Compact, focus, studio, gallery and more. Every change has an Undo.</small>
    </button>
    <button class="card-b" onclick={() => go(() => nav.settings('appearance'))}>
      <span class="ic"><AudioLines size={18} /></span>
      <b>{pickableVisualizers.length} visualizers</b>
      <small>Bars, waves, aurora, starfield and VU meters, in the player and fullscreen.</small>
    </button>
    <button class="card-b" onclick={() => go(() => nav.settings('appearance'))}>
      <span class="ic"><Maximize2 size={18} /></span>
      <b>{fsStyles.length} fullscreen styles</b>
      <small>Poster, vinyl, karaoke, cinema and more. Press F to enter, T to switch.</small>
    </button>
    <button class="card-b wide" onclick={() => go(() => nav.settings('plugins'))}>
      <span class="ic"><Puzzle size={18} /></span>
      <b>{pluginDefs.length} plugins</b>
      <small>Listening goals, party mode, sleep sounds, achievements and more. All are off until you switch them on.</small>
    </button>
  </div>

  <ul class="tips">
    <li><kbd>{MOD} K</kbd> opens the command palette. It can switch any theme, layout, visualizer or plugin.</li>
    <li><kbd>{MOD} Shift A</kbd> opens the Appearance menu from anywhere.</li>
    <li><kbd>?</kbd> shows every keyboard shortcut. Settings has a <Search size={12} /> search box too.</li>
  </ul>

  {#snippet footer()}
    <button class="btn" onclick={() => go(() => (ui.palette = true))}><Command size={14} /> Open palette</button>
    <button class="btn primary" onclick={close}>Got it</button>
  {/snippet}
</Modal>

<style>
  .lead { color: var(--text-2); margin: 0 0 12px; }
  .sw { display: flex; margin-bottom: 14px; }
  .sw i { width: 28px; height: 28px; border-radius: 50%; border: 2px solid; margin-right: -6px; box-shadow: 0 0 0 2px var(--bg-2); }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .card-b { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; padding: 12px; border-radius: var(--radius-lg); background: var(--card-bg); border: var(--border-w) solid var(--card-border); transition: transform var(--t), border-color var(--t); }
  .card-b:hover { transform: translateY(-2px); border-color: var(--accent); }
  .card-b.wide { grid-column: 1 / -1; }
  .ic { width: 32px; height: 32px; border-radius: var(--radius-md); display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); margin-bottom: 4px; }
  small { color: var(--text-2); font-size: 12.5px; }
  .tips { list-style: none; padding: 0; margin: 16px 0 0; display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--text-2); }
  kbd { font: inherit; font-size: 11.5px; padding: 1px 7px; border-radius: var(--radius-xs); background: var(--surface-2); border: var(--border-w) solid var(--border); margin-right: 4px; white-space: nowrap; }
  @media (max-width: 560px) { .grid { grid-template-columns: 1fr; } }
</style>
