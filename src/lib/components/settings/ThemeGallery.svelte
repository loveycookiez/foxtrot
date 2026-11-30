<script lang="ts">
  /** Settings > Appearance theme gallery + dark/light/system mode and System pairing. */
  import ThemeCard from './ThemeCard.svelte'
  import SettingRow from '../SettingRow.svelte'
  import { themeManager } from '../../themes/manager.svelte'
  import { settings } from '../../stores/settings.svelte'
  import { Moon, Sun, MonitorSmartphone } from '@lucide/svelte'

  const mode = $derived(settings.value.theme === 'light' ? 'light' : settings.value.theme === 'system' ? 'system' : 'dark')
  let filter = $state<'all' | 'dark' | 'light'>('all')
  const list = $derived(themeManager.all.filter((t) => filter === 'all' || t.mode === filter))
  const darks = $derived(themeManager.all.filter((t) => t.mode === 'dark'))
  const lights = $derived(themeManager.all.filter((t) => t.mode === 'light'))
  const activeId = $derived(themeManager.active.id)
</script>

<SettingRow label="Mode" desc="System follows Windows and switches between your dark and light pick.">
  <div class="seg">
    <button class:on={mode === 'dark'} onclick={() => settings.update({ theme: 'dark' })}><Moon size={13} /> Dark</button>
    <button class:on={mode === 'light'} onclick={() => settings.update({ theme: 'light' })}><Sun size={13} /> Light</button>
    <button class:on={mode === 'system'} onclick={() => settings.update({ theme: 'system' })}><MonitorSmartphone size={13} /> System</button>
  </div>
</SettingRow>
{#if mode === 'system'}
  <SettingRow label="System pairing" desc="Which theme to use when Windows is in dark or light mode.">
    <label class="pair"><Moon size={13} /><select class="input" value={themeManager.darkId} onchange={(e) => themeManager.setPair('dark', e.currentTarget.value)} aria-label="Dark theme">{#each darks as t}<option value={t.id}>{t.name}</option>{/each}</select></label>
    <label class="pair"><Sun size={13} /><select class="input" value={themeManager.lightId} onchange={(e) => themeManager.setPair('light', e.currentTarget.value)} aria-label="Light theme">{#each lights as t}<option value={t.id}>{t.name}</option>{/each}</select></label>
  </SettingRow>
{/if}

<div class="gh">
  <span class="dim small">{themeManager.all.length} themes</span>
  <div class="seg sm">{#each [['all', 'All'], ['dark', 'Dark'], ['light', 'Light']] as [v, l]}<button class:on={filter === v} onclick={() => (filter = v as typeof filter)}>{l}</button>{/each}</div>
</div>
<div class="grid">
  {#each list as t (t.id)}
    <ThemeCard theme={t} active={t.id === activeId} paired={mode === 'system' && (t.id === themeManager.darkId || t.id === themeManager.lightId)} onpick={() => themeManager.apply(t.id)} />
  {/each}
</div>

<style>
  .seg { display: flex; gap: 2px; background: var(--surface-2); padding: 3px; border-radius: var(--radius-pill); }
  .seg button { display: inline-flex; align-items: center; gap: 6px; padding: 5px 14px; border-radius: var(--radius-pill); font-size: 13px; font-weight: 600; color: var(--text-2); }
  .seg button.on { background: var(--accent); color: var(--on-accent); }
  .seg.sm button { padding: 3px 11px; font-size: 12px; }
  .pair { display: flex; align-items: center; gap: 6px; color: var(--text-2); }
  .pair :global(.input) { min-width: 150px; }
  .gh { display: flex; justify-content: space-between; align-items: center; padding: 14px 0 10px; }
  .small { font-size: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 12px; padding-bottom: 16px; }
</style>
