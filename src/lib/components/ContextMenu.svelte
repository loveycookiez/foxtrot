<script lang="ts">
  import { ui, type MenuItem } from '../stores/ui.svelte'
  import { ChevronRight, Check } from '@lucide/svelte'

  let el: HTMLDivElement | undefined = $state()
  let pos = $state({ x: 0, y: 0 })
  let openSub = $state<number | null>(null)

  $effect(() => {
    const m = ui.menu
    if (!m || !el) return
    const r = el.getBoundingClientRect()
    pos = { x: Math.min(m.x, window.innerWidth - r.width - 8), y: Math.min(m.y, window.innerHeight - r.height - 8) }
    openSub = null
  })

  function run(it: MenuItem) {
    if (it.disabled || it.sub) return
    ui.closeMenu()
    it.action?.()
  }
  function onkey(e: KeyboardEvent) { if (e.key === 'Escape') ui.closeMenu() }
</script>

<svelte:window onkeydown={onkey} onblur={() => ui.closeMenu()} onresize={() => ui.closeMenu()} />

{#if ui.menu}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="scrim" onmousedown={() => ui.closeMenu()} oncontextmenu={(e) => { e.preventDefault(); ui.closeMenu() }}></div>
  <div class="menu" bind:this={el} style:left={pos.x + 'px'} style:top={pos.y + 'px'} role="menu">
    {#each ui.menu.items as it, i}
      {#if it.sep}
        <div class="sep"></div>
      {:else}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="wrap" onmouseenter={() => (openSub = it.sub ? i : null)}>
          <button class="item" class:danger={it.danger} disabled={it.disabled} role="menuitem" onclick={() => run(it)}>
            <span class="ic">{#if it.icon}{@const I = it.icon}<I size={15} />{/if}</span>
            <span class="lb ellip">{it.label}</span>
            {#if it.checked}<Check size={14} />{/if}
            {#if it.hint}<span class="hint">{it.hint}</span>{/if}
            {#if it.sub}<ChevronRight size={14} />{/if}
          </button>
          {#if it.sub && openSub === i}
            <div class="menu sub" role="menu">
              {#each it.sub as s}
                {#if s.sep}<div class="sep"></div>{:else}
                  <button class="item" role="menuitem" onclick={() => run(s)}>
                    <span class="ic">{#if s.icon}{@const I = s.icon}<I size={15} />{/if}</span>
                    <span class="lb ellip">{s.label}</span>
                  </button>
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; z-index: 990; }
  .menu {
    position: fixed; z-index: 1000; min-width: 220px; max-width: 320px; padding: 6px; border-radius: var(--radius-lg);
    background: var(--menu-bg); backdrop-filter: blur(var(--blur)) saturate(1.4); border: var(--border-w) solid var(--border);
    box-shadow: var(--shadow); animation: pop 120ms var(--ease) both;
  }
  .menu.sub { position: absolute; left: calc(100% + 4px); top: -6px; max-height: 320px; overflow: auto; }
  @keyframes pop { from { opacity: 0; transform: scale(0.96); } }
  .wrap { position: relative; }
  .item { width: 100%; display: flex; align-items: center; gap: 10px; padding: 7px 10px; border-radius: var(--radius-sm); text-align: left; font-size: 13px; }
  .item:hover:not(:disabled) { background: var(--accent-soft); }
  .item:disabled { opacity: 0.4; }
  .item.danger { color: var(--danger); }
  .ic { width: 16px; display: grid; place-items: center; color: var(--text-2); }
  .danger .ic { color: var(--danger); }
  .lb { flex: 1; }
  .hint { color: var(--text-3); font-size: 11.5px; }
  .sep { height: 1px; background: var(--border); margin: 5px 6px; }
</style>
