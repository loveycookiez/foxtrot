<script lang="ts">
  /** Auto-generated form for a plugin's declared settings. */
  import SettingRow from '../SettingRow.svelte'
  import Slider from '../Slider.svelte'
  import { pluginHost } from '../../plugins/host.svelte'
  import type { PluginDefinition } from '../../plugins/types'
  import { hotkeyFromEvent, formatHotkey } from '../../util/hotkey'
  import { RotateCcw, Keyboard, X, Eye, EyeOff } from '@lucide/svelte'

  let { def }: { def: PluginDefinition } = $props()
  const values = $derived(pluginHost.settingsOf(def.id))
  const set = (k: string, v: unknown) => pluginHost.setSetting(def.id, k, v)
  let capturing = $state<string | null>(null)
  /** Secret fields currently shown in plain text. */
  let revealed = $state<Record<string, boolean>>({})

  function capture(e: KeyboardEvent, key: string) {
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape') { capturing = null; return }
    if (e.key === 'Backspace' || e.key === 'Delete') { set(key, ''); capturing = null; return }
    const hk = hotkeyFromEvent(e)
    if (hk) { set(key, hk); capturing = null }
  }
</script>

{#each def.settings ?? [] as s (s.key)}
  {@const v = values[s.key]}
  <SettingRow label={s.label} desc={s.description}>
    {#if s.type === 'boolean'}
      <label class="switch"><input type="checkbox" checked={!!v} onchange={(e) => set(s.key, e.currentTarget.checked)} aria-label={s.label} /><span></span></label>
    {:else if s.type === 'number'}
      <div class="sl"><Slider value={Number(v)} min={s.min} max={s.max} step={s.step ?? 1} always oninput={(x) => set(s.key, x)} /></div>
      <span class="val">{Number(v)}{s.unit ? ' ' + s.unit : ''}</span>
    {:else if s.type === 'select'}
      <select class="input" value={String(v)} onchange={(e) => set(s.key, e.currentTarget.value)} aria-label={s.label}>
        {#each s.options as o}<option value={o.value}>{o.label}</option>{/each}
      </select>
    {:else if s.type === 'string'}
      {#if s.multiline}
        <textarea class="input" rows="3" value={String(v)} placeholder={s.placeholder} onchange={(e) => set(s.key, e.currentTarget.value)} aria-label={s.label}></textarea>
      {:else if s.secret}
        <input class="input" type={revealed[s.key] ? 'text' : 'password'} value={String(v)} placeholder={s.placeholder} onchange={(e) => set(s.key, e.currentTarget.value)} aria-label={s.label} autocomplete="off" spellcheck="false" />
        <button class="icon-btn sm" onclick={() => (revealed[s.key] = !revealed[s.key])} aria-label="{revealed[s.key] ? 'Hide' : 'Show'} {s.label}" title={revealed[s.key] ? 'Hide' : 'Show'}>
          {#if revealed[s.key]}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
        </button>
      {:else}
        <input class="input" value={String(v)} placeholder={s.placeholder} onchange={(e) => set(s.key, e.currentTarget.value)} aria-label={s.label} />
      {/if}
    {:else if s.type === 'hotkey'}
      <button class="btn sm hk" class:cap={capturing === s.key} onclick={() => (capturing = s.key)} onkeydown={(e) => capturing === s.key && capture(e, s.key)} onblur={() => (capturing = null)} aria-label="{s.label}: {formatHotkey(String(v)) || 'none'}">
        <Keyboard size={13} /> {capturing === s.key ? 'Press keys…' : formatHotkey(String(v)) || 'Not set'}
      </button>
      {#if v}<button class="icon-btn sm" onclick={() => set(s.key, '')} aria-label="Clear shortcut"><X size={14} /></button>{/if}
    {:else if s.type === 'color'}
      <input type="color" class="clr" value={String(v)} oninput={(e) => set(s.key, e.currentTarget.value)} aria-label={s.label} />
    {/if}
  </SettingRow>
{/each}
{#if def.settings?.length}
  <div class="reset"><button class="btn sm ghost" onclick={() => pluginHost.resetSettings(def.id)}><RotateCcw size={13} /> Reset to defaults</button></div>
{/if}

<style>
  .sl { width: 200px; }
  .val { min-width: 56px; font-size: 12.5px; font-variant-numeric: tabular-nums; color: var(--text-2); text-align: right; }
  .hk { font-family: var(--font-mono); min-width: 130px; justify-content: center; }
  .hk.cap { outline: var(--focus-ring); }
  .clr { width: 32px; height: 28px; padding: 0; border: 0; background: none; cursor: pointer; }
  .reset { display: flex; justify-content: flex-end; padding: 8px 0 12px; }
</style>
