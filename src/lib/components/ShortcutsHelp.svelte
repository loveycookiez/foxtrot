<script lang="ts">
  import Modal from './Modal.svelte'
  import { ui } from '../stores/ui.svelte'
  import { MOD } from '../util/platform'
  import { slots } from '../plugins/slots.svelte'
  import { formatHotkey } from '../util/hotkey'

  type Group = [string, [string, string][]]
  const base: Group[] = [
    ['Playback', [['Space', 'Play / pause (works everywhere except while typing)'], ['Ctrl + →', 'Next track'], ['Ctrl + ←', 'Previous track'], ['Shift + →', 'Seek +10 s'], ['Shift + ←', 'Seek −10 s'], ['Ctrl + ↑ / ↓', 'Volume up / down'], ['M', 'Mute'], ['S', 'Shuffle'], ['R', 'Cycle repeat'], ['Shift + F', 'Favorite current track']]],
    ['Fullscreen player', [['F / F11', 'Enter / leave fullscreen'], ['Esc', 'Leave fullscreen'], ['L', 'Toggle lyrics'], ['V', 'Cycle visualizer styles (then off)'], ['T', 'Next fullscreen style']]],
    ['Navigation', [['Ctrl + K', 'Command palette (themes, layouts, plugins, settings)'], ['Ctrl + Shift + A', 'Appearance menu (theme, layout, visualizer)'], ['Ctrl + F', 'Search'], ['Ctrl + L', 'Lyrics panel'], ['Ctrl + Q', 'Queue panel'], ['?', 'This help'], ['Esc', 'Close a dialog or menu']]],
    ['Lists', [['Click · Ctrl · Shift', 'Select tracks'], ['Double-click / Enter', 'Play'], ['Right-click', 'Context menu'], ['Ctrl + A', 'Select all'], ['Delete', 'Remove / delete']]],
  ]
  /** Plugins that declare a labelled shortcut get their own group. */
  const groups = $derived.by<Group[]>(() => {
    const extra = slots.shortcuts.filter((x) => x.label).map((x): [string, string] => [formatHotkey(x.hk ?? x.keys), `${x.label} (${x.pluginName})`])
    return extra.length ? [...base, ['Plugins', extra]] : base
  })
</script>

<Modal title="Keyboard shortcuts" width={680} onclose={() => (ui.shortcuts = false)}>
  <div class="g">
    {#each groups as [name, rows] (name)}
      <div>
        <h4>{name}</h4>
        {#each rows as [k, d]}<div class="r"><kbd>{k.replaceAll('Ctrl', MOD)}</kbd><span>{d}</span></div>{/each}
      </div>
    {/each}
  </div>
</Modal>

<style>
  .g { max-height: 70vh; overflow-y: auto; display: grid; grid-template-columns: 1fr 1fr; gap: 20px 32px; }
  h4 { font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; color: var(--text-3); margin: 6px 0; }
  .r { display: flex; justify-content: space-between; gap: 12px; padding: 5px 0; font-size: 13px; }
  kbd { font: inherit; font-size: 11.5px; padding: 1px 8px; border-radius: var(--radius-xs); background: var(--surface-2); border: var(--border-w) solid var(--border); white-space: nowrap; }
  span { color: var(--text-2); text-align: right; }
</style>
