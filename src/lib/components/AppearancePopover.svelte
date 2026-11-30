<script lang="ts">
  /**
   * Titlebar quick switcher for theme, layout, visualizer and fullscreen style. Hovering or
   * focusing a theme previews it live on the whole app; leaving restores it; clicking applies.
   */
  import { ui } from '../stores/ui.svelte'
  import { layout } from '../stores/layout.svelte'
  import { settings } from '../stores/settings.svelte'
  import { themeManager } from '../themes/manager.svelte'
  import { pairingFor, pairingApplied, applyPairing } from '../themes/pairings'
  import { layouts, applyLayout } from '../layouts/registry'
  import { pickableVisualizers } from '../visualizers/registry'
  import { fsStyles, fsStyleOrDefault } from '../fullscreen/registry'
  import { Moon, Sun, MonitorSmartphone, Palette, Check } from '@lucide/svelte'

  let el: HTMLDivElement | undefined = $state()
  const mode = $derived(settings.value.theme === 'light' ? 'light' : settings.value.theme === 'system' ? 'system' : 'dark')
  /** The theme that is really applied (not the hover preview). */
  const realId = $derived(themeManager.mode === 'dark' ? themeManager.darkId : themeManager.lightId)
  const pair = $derived(pairingFor(realId))
  const paired = $derived(pairingApplied(realId))
  const fsId = $derived(fsStyleOrDefault(layout.d.fsStyle).id)
  let tab = $state<'theme' | 'layout' | 'viz' | 'fs'>('theme')
  const TABS = [['theme', 'Theme'], ['layout', 'Layout'], ['viz', 'Visualizer'], ['fs', 'Fullscreen']] as const

  function close() { themeManager.preview(null); ui.appearance = false }
  function pick(id: string) { themeManager.preview(null); themeManager.apply(id) }

  $effect(() => {
    el?.querySelector<HTMLElement>('button.on, button')?.focus()
    const down = (e: PointerEvent) => {
      const t = e.target as HTMLElement | null
      if (el && t && !el.contains(t) && !t.closest('[data-appearance-toggle]')) close()
    }
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      e.stopPropagation()
      close()
      document.querySelector<HTMLElement>('[data-appearance-toggle]')?.focus()
    }
    window.addEventListener('pointerdown', down, true)
    window.addEventListener('keydown', key, true)
    return () => { window.removeEventListener('pointerdown', down, true); window.removeEventListener('keydown', key, true); themeManager.preview(null) }
  })

  function tabKey(e: KeyboardEvent) {
    const i = TABS.findIndex((t) => t[0] === tab)
    if (e.key === 'ArrowRight') tab = TABS[(i + 1) % TABS.length][0]
    else if (e.key === 'ArrowLeft') tab = TABS[(i + TABS.length - 1) % TABS.length][0]
    else return
    e.preventDefault()
    const bar = e.currentTarget as HTMLElement
    requestAnimationFrame(() => bar.parentElement?.querySelector<HTMLElement>('[aria-selected=true]')?.focus())
  }
</script>

<div class="ap" bind:this={el} role="dialog" aria-label="Appearance">
  <div class="mode" role="group" aria-label="Color mode">
    <button class:on={mode === 'dark'} onclick={() => settings.update({ theme: 'dark' })} aria-pressed={mode === 'dark'}><Moon size={13} /> Dark</button>
    <button class:on={mode === 'light'} onclick={() => settings.update({ theme: 'light' })} aria-pressed={mode === 'light'}><Sun size={13} /> Light</button>
    <button class:on={mode === 'system'} onclick={() => settings.update({ theme: 'system' })} aria-pressed={mode === 'system'}><MonitorSmartphone size={13} /> System</button>
  </div>

  <div class="tabs" role="tablist">
    {#each TABS as [id, label]}
      <button role="tab" id="ap-tab-{id}" aria-selected={tab === id} aria-controls="ap-panel" tabindex={tab === id ? 0 : -1} class:on={tab === id} onclick={() => (tab = id)} onkeydown={tabKey}>{label}</button>
    {/each}
  </div>

  <div class="panel" id="ap-panel" role="tabpanel" aria-labelledby="ap-tab-{tab}">
    {#if tab === 'theme'}
      <div class="themes" onmouseleave={() => themeManager.preview(null)} role="presentation">
        {#each themeManager.all as t (t.id)}
          <button
            class="th" class:on={t.id === realId} aria-pressed={t.id === realId} title={t.description}
            onmouseenter={() => themeManager.preview(t.id)} onfocus={() => themeManager.preview(t.id)} onblur={() => themeManager.preview(null)}
            onclick={() => pick(t.id)}
          >
            <i style:background="linear-gradient(135deg, {t.preview.bg} 50%, {t.preview.accent} 50%)" style:border-color={t.preview.surface}></i>
            <span class="ellip">{t.name}</span>
            {#if t.id === realId}<Check size={12} />{/if}
          </button>
        {/each}
      </div>
    {:else if tab === 'layout'}
      <div class="list">
        {#each layouts as l (l.id)}
          <button class="it" class:on={layout.d.preset === l.id} aria-pressed={layout.d.preset === l.id} onclick={() => applyLayout(l.id)}>
            <span class="ic"><l.icon size={15} /></span>
            <span class="tx"><b>{l.name}</b><small class="dim ellip">{l.description}</small></span>
            {#if layout.d.preset === l.id}<Check size={13} />{/if}
          </button>
        {/each}
      </div>
    {:else if tab === 'viz'}
      <label class="tg"><input type="checkbox" checked={layout.d.vizEnabled} onchange={(e) => layout.set({ vizEnabled: e.currentTarget.checked })} /> Show the visualizer</label>
      <div class="chips">
        {#each pickableVisualizers as v (v.id)}
          <button class="chip-b" class:on={layout.d.vizStyle === v.id} aria-pressed={layout.d.vizStyle === v.id} title={v.description} onclick={() => layout.set({ vizStyle: v.id, vizEnabled: true })}>{v.name}</button>
        {/each}
      </div>
    {:else}
      <div class="chips">
        {#each fsStyles as s (s.id)}
          <button class="chip-b" class:on={fsId === s.id} aria-pressed={fsId === s.id} title={s.description} onclick={() => layout.set({ fsStyle: s.id })}>{s.name}</button>
        {/each}
      </div>
      <p class="dim hint">Press F to enter fullscreen, T to cycle styles.</p>
    {/if}
  </div>

  {#if pair && !paired}
    <button class="pairing" onclick={() => applyPairing(realId)}>
      <Palette size={14} />
      <span>Pairs well with <b>{pair.vizName ?? ''}</b>{pair.vizName && pair.fsName ? ' and ' : ''}<b>{pair.fsName ?? ''}</b></span>
      <em>Apply</em>
    </button>
  {/if}
</div>

<style>
  .ap { position: fixed; top: calc(var(--titlebar-h) + 6px); right: 12px; z-index: 60; width: 340px; max-width: calc(100vw - 24px); max-height: min(560px, calc(100vh - var(--titlebar-h) - 24px)); display: flex; flex-direction: column; gap: 10px; padding: 12px; background: var(--menu-bg); backdrop-filter: blur(var(--blur-strong)); border: var(--border-w) solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg); animation: fadein 120ms both; }
  .mode { display: flex; gap: 2px; background: var(--surface-2); padding: 3px; border-radius: var(--radius-pill); }
  .mode button { flex: 1; display: inline-flex; align-items: center; justify-content: center; gap: 6px; padding: 5px 0; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 600; color: var(--text-2); }
  .mode button.on { background: var(--accent); color: var(--on-accent); }
  .tabs { display: flex; gap: 2px; border-bottom: var(--border-w) solid var(--border); }
  .tabs button { flex: 1; padding: 6px 4px; font-size: 12.5px; font-weight: 600; color: var(--text-3); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { color: var(--text); border-bottom-color: var(--accent); }
  .panel { overflow-y: auto; min-height: 120px; display: flex; flex-direction: column; gap: 8px; }
  .themes { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .th { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-radius: var(--radius-md); font-size: 12.5px; text-align: left; color: var(--text-2); min-width: 0; }
  .th:hover, .th:focus-visible { background: var(--hover); color: var(--text); }
  .th.on { background: var(--accent-soft); color: var(--text); }
  .th i { width: 20px; height: 20px; flex: none; border-radius: 50%; border: 2px solid; }
  .th span { flex: 1; }
  .list { display: flex; flex-direction: column; gap: 2px; }
  .it { display: flex; align-items: center; gap: 10px; padding: 7px 8px; border-radius: var(--radius-md); text-align: left; min-width: 0; }
  .it:hover { background: var(--hover); }
  .it.on { background: var(--accent-soft); }
  .ic { width: 28px; height: 28px; border-radius: var(--radius-sm); display: grid; place-items: center; background: var(--surface-2); color: var(--text-2); flex: none; }
  .tx { display: flex; flex-direction: column; min-width: 0; flex: 1; font-size: 13px; }
  .tx small { font-size: 11.5px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip-b { padding: 5px 11px; border-radius: var(--radius-pill); font-size: 12.5px; font-weight: 550; background: var(--surface-2); color: var(--text-2); }
  .chip-b:hover { background: var(--hover); color: var(--text); }
  .chip-b.on { background: var(--accent); color: var(--on-accent); }
  .tg { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--text-2); }
  .hint { font-size: 12px; }
  .pairing { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: var(--radius-md); background: var(--accent-soft); font-size: 12.5px; text-align: left; color: var(--text); }
  .pairing span { flex: 1; }
  .pairing em { font-style: normal; font-weight: 700; color: var(--accent); }
</style>
