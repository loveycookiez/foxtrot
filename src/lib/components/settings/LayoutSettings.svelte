<script lang="ts">
  /** Settings > Layout: preset cards (with schematic previews) and the full "Customize" controls. */
  import SettingRow from '../SettingRow.svelte'
  import Slider from '../Slider.svelte'
  import Seg from '../Seg.svelte'
  import LayoutSchematic from './LayoutSchematic.svelte'
  import { layout, WIDGET_META, type LayoutData } from '../../stores/layout.svelte'
  import { layouts, applyLayout, resolvePreset } from '../../layouts/registry'
  import { settings } from '../../stores/settings.svelte'
  import { slots } from '../../plugins/slots.svelte'
  import { ui } from '../../stores/ui.svelte'
  import { toasts } from '../../stores/toasts.svelte'
  import { arrangeBar, isPluginBarId, mergeBarEdit, moveBarButton, PLAYER_BAR_META } from '../../layouts/playerBar'
  import { RotateCcw, Check, GripVertical } from '@lucide/svelte'

  const d = $derived(layout.d)
  const set = (p: Partial<LayoutData>) => layout.set(p)
  type Opt<T extends string> = readonly (readonly [T, string])[]
  const SIDES: Opt<'left' | 'right'> = [['left', 'Left'], ['right', 'Right']]
  const NAVS: Opt<'sidebar' | 'tabs'> = [['sidebar', 'Sidebar'], ['tabs', 'Top tabs']]
  const PBPOS: Opt<'bottom' | 'top'> = [['bottom', 'Bottom'], ['top', 'Top']]
  const PBVAR: Opt<'full' | 'compact' | 'floating'> = [['full', 'Full'], ['compact', 'Compact'], ['floating', 'Floating dock']]
  const PBAL: Opt<'center' | 'left'> = [['center', 'Centered'], ['left', 'Left']]
  const ALIGN: Opt<'center' | 'start'> = [['center', 'Centered'], ['start', 'Left']]
  const DENS: Opt<'auto' | 'comfortable' | 'compact'> = [['auto', 'Follow setting'], ['comfortable', 'Comfortable'], ['compact', 'Compact']]
  const TABS: Opt<'queue' | 'lyrics' | 'info'> = [['queue', 'Queue'], ['lyrics', 'Lyrics'], ['info', 'Info']]
  // Player bar buttons: the bar's right-hand group, in order. Plugins only show while they have a bar item.
  const barPlugins = $derived([...new Map(slots.playerBar.map((x) => [x.pluginId, x.pluginName])).entries()])
  const barList = $derived(arrangeBar(d.playerBarButtons, barPlugins.map(([id]) => id)))
  const barName = (id: string) => (isPluginBarId(id) ? (barPlugins.find(([p]) => 'plugin:' + p === id)?.[1] ?? id) : PLAYER_BAR_META[id] ?? id)
  const saveBar = (edited: typeof barList) => set({ playerBarButtons: mergeBarEdit(d.playerBarButtons, edited) })
  let dragBtn = $state('')
  let overBtn = $state('')
  const widgetName = (id: string) => WIDGET_META[id] ?? slots.homeWidgets.find((x) => x.id === id)?.title ?? null
</script>

<h2>Layout</h2>
<p class="help dim">Pick a preset to rearrange the whole app in one click (you can undo from the notification), then fine-tune anything below.</p>
<div class="presets">
  {#each layouts as p (p.id)}
    {@const preview = resolvePreset(p, d)}
    <button class="pc" class:on={d.preset === p.id} onclick={() => applyLayout(p.id)} aria-pressed={d.preset === p.id}>
      <LayoutSchematic d={preview} />
      <div class="pm">
        <span class="pi"><p.icon size={14} /></span>
        <span class="pn ellip">{p.name}</span>
        {#if d.preset === p.id}<span class="ok"><Check size={12} /></span>{/if}
      </div>
      <div class="pd dim">{p.description}</div>
    </button>
  {/each}
</div>

<h3>Customize</h3>
<div class="card sec">
  <SettingRow label="Navigation" desc="Keep navigation in the sidebar, or show it as tabs under the title bar."><Seg options={NAVS} value={d.navStyle} onpick={(v) => set({ navStyle: v })} /></SettingRow>
  <SettingRow label="Show sidebar"><label class="switch"><input type="checkbox" checked={d.sidebarVisible} onchange={(e) => set({ sidebarVisible: e.currentTarget.checked })} /><span></span></label></SettingRow>
  <SettingRow label="Sidebar side"><Seg options={SIDES} value={d.sidebarSide} onpick={(v) => set({ sidebarSide: v })} /></SettingRow>
  <SettingRow label="Collapse sidebar to icons"><label class="switch"><input type="checkbox" checked={d.sidebarCollapsed} onchange={(e) => set({ sidebarCollapsed: e.currentTarget.checked })} /><span></span></label></SettingRow>
  <SettingRow label="Player bar style" desc="Full is the classic bar, Compact a single slim row, Floating a rounded dock over the content."><Seg options={PBVAR} value={d.playerBarVariant} onpick={(v) => set({ playerBarVariant: v })} /></SettingRow>
  <SettingRow label="Player bar position"><Seg options={PBPOS} value={d.playerBarPos} onpick={(v) => set({ playerBarPos: v })} /></SettingRow>
  <SettingRow label="Player controls" desc="Center the transport controls, or align them to the left."><Seg options={PBAL} value={d.playerBar} onpick={(v) => set({ playerBar: v })} /></SettingRow>
  <SettingRow label="Side panel tab" desc="Which tab the right panel (queue, lyrics, info) shows."><Seg options={TABS} value={d.rightTab} onpick={(v) => set({ rightTab: v })} /></SettingRow>
  <SettingRow label="Show side panel"><label class="switch"><input type="checkbox" checked={d.rightOpen} onchange={(e) => set({ rightOpen: e.currentTarget.checked })} /><span></span></label></SettingRow>
</div>

<h3>Player bar buttons</h3>
<p class="help dim">Turn buttons on or off and drag them into the order you like. Play, previous, next and the seek bar always stay. On a narrow window some buttons still hide to make room.</p>
<div class="card sec">
  {#each barList as b, i (b.id)}
    {@const below = barList.findIndex((x) => x.id === dragBtn) < i}
    <div
      class="pbrow" class:over={overBtn === b.id && dragBtn && dragBtn !== b.id} class:below class:dragging={dragBtn === b.id}
      draggable="true" role="listitem"
      ondragstart={(e) => { dragBtn = b.id; e.dataTransfer!.setData('application/x-foxtrot-playerbar', b.id); e.dataTransfer!.effectAllowed = 'move' }}
      ondragover={(e) => { if (dragBtn) { e.preventDefault(); overBtn = b.id } }}
      ondrop={(e) => { e.preventDefault(); if (dragBtn) saveBar(moveBarButton(barList, dragBtn, b.id)); dragBtn = ''; overBtn = '' }}
      ondragend={() => { dragBtn = ''; overBtn = '' }}
    >
      <span class="grip" title="Drag to reorder"><GripVertical size={14} /></span>
      <SettingRow label={barName(b.id)} desc={isPluginBarId(b.id) ? 'Plugin' : ''}><label class="switch"><input type="checkbox" checked={b.visible} aria-label="Show {barName(b.id)}" onchange={(e) => saveBar(barList.map((x) => (x.id === b.id ? { ...x, visible: e.currentTarget.checked } : x)))} /><span></span></label></SettingRow>
    </div>
  {/each}
</div>

<h3>Content</h3>
<div class="card sec">
  <SettingRow label="Density" desc="Compact shows more rows and tightens spacing."><Seg options={DENS} value={d.density} onpick={(v) => set({ density: v })} /></SettingRow>
  {#if d.density === 'auto'}
    <SettingRow label="Compact mode" desc="Denser lists and a slimmer player bar."><label class="switch"><input type="checkbox" checked={settings.value.compactMode} onchange={(e) => settings.update({ compactMode: e.currentTarget.checked })} /><span></span></label></SettingRow>
  {/if}
  <SettingRow label="Content width" desc="Maximum width of pages. Far right means no limit.">
    <div class="sl"><Slider value={d.contentMaxWidth || 2600} min={900} max={2600} step={50} always oninput={(v) => set({ contentMaxWidth: v >= 2600 ? 0 : v })} /></div>
    <span class="val">{d.contentMaxWidth ? d.contentMaxWidth + ' px' : 'Full'}</span>
  </SettingRow>
  <SettingRow label="Content alignment"><Seg options={ALIGN} value={d.contentAlign} onpick={(v) => set({ contentAlign: v })} /></SettingRow>
  <SettingRow label="Cover size" desc="Size of album and playlist cards.">
    <div class="sl"><Slider value={d.coverScale} min={0.7} max={1.6} step={0.05} always oninput={(v) => set({ coverScale: v })} /></div>
    <span class="val">{Math.round(d.coverScale * 100)}%</span>
  </SettingRow>
</div>

<h3>Home</h3>
<div class="card sec">
  {#each d.homeWidgets as w (w.id)}
    {@const name = widgetName(w.id)}
    {#if name}
      <SettingRow label={name}><label class="switch"><input type="checkbox" checked={w.visible} onchange={(e) => set({ homeWidgets: d.homeWidgets.map((x) => (x.id === w.id ? { ...x, visible: e.currentTarget.checked } : x)) })} /><span></span></label></SettingRow>
    {/if}
  {/each}
  <SettingRow label="Reset layout" desc="Restore the default arrangement, widths, Home widgets and track list columns. Drag items in the sidebar, Home or column headers to rearrange them.">
    <button class="btn" onclick={async () => { const r = await ui.confirm({ title: 'Reset layout?', message: 'Panel sizes, widget order and columns return to their defaults.', confirmLabel: 'Reset' }); if (r.ok) { layout.reset(); toasts.success('Layout reset') } }}><RotateCcw size={14} /> Reset layout</button>
  </SettingRow>
</div>

<style>
  h2 { font-size: 22px; margin-bottom: 8px; }
  h3 { font-size: 14px; margin: 24px 0 10px; color: var(--text-2); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  .help { font-size: 12.5px; margin-bottom: 14px; max-width: 700px; }
  .sec { padding: 4px 22px; }
  .presets { display: grid; grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: 12px; }
  .pc { display: flex; flex-direction: column; gap: 6px; padding: 8px; text-align: left; border-radius: var(--radius-lg); border: var(--border-w) solid var(--border); background: var(--card-bg); transition: border-color var(--t), transform var(--t), box-shadow var(--t); min-width: 0; }
  .pc:hover { transform: translateY(-2px); box-shadow: var(--shadow-sm); }
  .pc.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .pm { display: flex; align-items: center; gap: 6px; padding: 0 2px; min-width: 0; }
  .pi { color: var(--accent); display: grid; place-items: center; }
  .pn { font-weight: 650; font-size: 13px; }
  .ok { margin-left: auto; width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; }
  .pd { font-size: 11.5px; line-height: 1.35; padding: 0 2px 2px; }
  .sl { width: 220px; }
  .pbrow { display: flex; align-items: center; gap: 10px; border-bottom: var(--border-w) solid var(--border); cursor: grab; }
  .pbrow:last-child { border-bottom: 0; }
  .pbrow > :global(.r) { flex: 1; border-bottom: 0; }
  .pbrow.over { box-shadow: 0 -2px 0 var(--accent); }
  .pbrow.over.below { box-shadow: 0 2px 0 var(--accent); }
  .pbrow.dragging { opacity: 0.5; }
  .grip { color: var(--text-3, var(--text-2)); display: grid; place-items: center; flex: none; }
  .val { min-width: 62px; font-size: 12.5px; font-variant-numeric: tabular-nums; color: var(--text-2); text-align: right; }
</style>
