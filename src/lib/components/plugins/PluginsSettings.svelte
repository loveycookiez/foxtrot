<script lang="ts">
  /** Settings > Plugins: browse, toggle and configure plugins. */
  import PluginSettingsForm from './PluginSettingsForm.svelte'
  import PluginOutlet from './PluginOutlet.svelte'
  import { pluginHost } from '../../plugins/host.svelte'
  import { slots } from '../../plugins/slots.svelte'
  import type { PluginCategory } from '../../plugins/types'
  import { formatHotkey } from '../../util/hotkey'
  import { Search, ChevronDown, TriangleAlert, LayoutGrid, List, Puzzle } from '@lucide/svelte'

  const CATS: [PluginCategory | 'all', string][] = [['all', 'All'], ['qol', 'Quality of life'], ['fun', 'Fun'], ['integration', 'Integrations'], ['stats', 'Stats']]
  let cat = $state<PluginCategory | 'all'>('all')
  let q = $state('')
  let open = $state<string | null>(null)
  let view = $state<'grid' | 'list'>('grid')

  const list = $derived(pluginHost.defs.filter((d) => (cat === 'all' || d.category === cat) && (!q.trim() || `${d.name} ${d.description}`.toLowerCase().includes(q.trim().toLowerCase()))))
  const enabledCount = $derived(pluginHost.defs.filter((d) => pluginHost.isEnabled(d.id)).length)
</script>

<h2>Plugins</h2>
<p class="help dim">Plugins add features to Foxtrot. They run inside the app, can be switched on and off at any time, and a plugin that misbehaves is stopped without affecting anything else. {enabledCount} of {pluginHost.defs.length} enabled.</p>

<div class="bar">
  <div class="seg">{#each CATS as [v, l]}<button class:on={cat === v} onclick={() => (cat = v)}>{l}</button>{/each}</div>
  <label class="srch"><Search size={14} /><input placeholder="Filter plugins" bind:value={q} aria-label="Filter plugins" /></label>
  <div class="seg views">
    <button class:on={view === 'grid'} onclick={() => (view = 'grid')} aria-label="Grid view"><LayoutGrid size={14} /></button>
    <button class:on={view === 'list'} onclick={() => (view = 'list')} aria-label="List view"><List size={14} /></button>
  </div>
</div>

{#if !pluginHost.defs.length}
  <div class="card empty"><Puzzle size={28} /><p>No plugins installed.</p></div>
{/if}

<div class="pl" class:grid={view === 'grid'}>
  {#each list as d (d.id)}
    {@const on = pluginHost.isEnabled(d.id)}
    {@const st = pluginHost.statusOf(d.id)}
    {@const sections = slots.settingsSections.filter((x) => x.pluginId === d.id)}
    {@const keys = slots.shortcuts.filter((x) => x.pluginId === d.id)}
    {@const hasMore = !!d.settings?.length || sections.length > 0 || keys.length > 0}
    <article class="card pc" class:on class:err={!!st.error} class:open={open === d.id}>
      <div class="hd">
        <span class="ic"><d.icon size={20} /></span>
        <div class="tt">
          <div class="nm">{d.name} {#if st.error}<span class="chip err" title={st.error}><TriangleAlert size={11} /> {st.crashed ? 'Stopped' : 'Error'}</span>{/if}</div>
          <div class="meta dim">{CATS.find((c) => c[0] === d.category)?.[1]}{d.version ? ' · v' + d.version : ''}{d.author ? ' · ' + d.author : ''}</div>
        </div>
        <label class="switch"><input type="checkbox" checked={on} onchange={(e) => pluginHost.setEnabled(d.id, e.currentTarget.checked)} aria-label="Enable {d.name}" /><span></span></label>
      </div>
      <p class="desc muted">{d.description}</p>
      {#if st.error}<p class="errmsg">{st.error}</p>{/if}
      {#if hasMore}
        <button class="more" onclick={() => (open = open === d.id ? null : d.id)} aria-expanded={open === d.id}>
          Settings <ChevronDown size={14} style="transform: rotate({open === d.id ? 180 : 0}deg); transition: transform var(--t)" />
        </button>
        {#if open === d.id}
          <div class="body">
            <PluginSettingsForm def={d} />
            {#if keys.length}
              <div class="keys">
                {#each keys as k (k.uid)}<div class="key"><kbd>{formatHotkey(k.keys)}</kbd> <span class="dim">{k.label ?? 'Shortcut'}</span></div>{/each}
              </div>
            {/if}
            {#if sections.length}<div class="extra"><PluginOutlet entries={sections} /></div>{/if}
            {#if !on && sections.length === 0 && !d.settings?.length}<p class="dim small">Enable the plugin to see its options.</p>{/if}
          </div>
        {/if}
      {/if}
    </article>
  {:else}
    {#if pluginHost.defs.length}<p class="dim">No plugins match.</p>{/if}
  {/each}
</div>

<style>
  h2 { font-size: 22px; margin-bottom: 8px; }
  .help { font-size: 12.5px; margin-bottom: 14px; max-width: 720px; }
  .bar { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 14px; }
  .seg { display: flex; gap: 2px; background: var(--surface-2); padding: 3px; border-radius: var(--radius-pill); }
  .seg button { display: inline-flex; align-items: center; gap: 4px; padding: 5px 12px; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .seg button.on { background: var(--accent); color: var(--on-accent); }
  .views button { padding: 5px 9px; }
  .srch { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 160px; padding: 6px 12px; border-radius: var(--radius-pill); background: var(--input-bg); border: var(--border-w) solid var(--border); color: var(--text-3); }
  .srch input { flex: 1; background: none; border: 0; outline: none; min-width: 0; }
  .pl { display: flex; flex-direction: column; gap: 10px; }
  .pl.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(320px, 100%), 1fr)); align-items: start; }
  .pc { padding: 14px 16px; transition: border-color var(--t), box-shadow var(--t); min-width: 0; }
  .pc.on { border-color: color-mix(in srgb, var(--accent) 40%, var(--border)); }
  .pc.err { border-color: color-mix(in srgb, var(--danger) 50%, var(--border)); }
  .pc.open { grid-column: 1 / -1; }
  .hd { display: flex; align-items: center; gap: 12px; }
  .ic { width: 38px; height: 38px; border-radius: var(--radius); display: grid; place-items: center; background: var(--surface-2); color: var(--text-2); flex: none; }
  .on .ic { background: var(--accent-soft); color: var(--accent); }
  .tt { flex: 1; min-width: 0; }
  .nm { font-weight: 650; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .meta { font-size: 11.5px; }
  .desc { font-size: 12.5px; margin-top: 8px; }
  .errmsg { margin-top: 6px; font-size: 12px; color: var(--danger); font-family: var(--font-mono); overflow-wrap: anywhere; }
  .more { display: inline-flex; align-items: center; gap: 4px; margin-top: 8px; font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .more:hover { color: var(--text); }
  .body { margin-top: 8px; border-top: var(--border-w) solid var(--border); }
  .keys { display: flex; flex-wrap: wrap; gap: 8px 16px; padding: 10px 0; font-size: 12.5px; }
  kbd { padding: 2px 7px; border-radius: var(--radius-xs); background: var(--surface-2); border: var(--border-w) solid var(--border); font-size: 11.5px; }
  .extra { padding: 10px 0; }
  .empty { display: grid; place-items: center; gap: 8px; padding: 40px; color: var(--text-3); }
  .small { font-size: 12px; padding: 8px 0; }
</style>
