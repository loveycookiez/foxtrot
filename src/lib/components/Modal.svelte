<script lang="ts">
  import type { Snippet } from 'svelte'
  import { X } from '@lucide/svelte'

  let { title, onclose, width = 520, children, footer }:
    { title: string; onclose: () => void; width?: number; children: Snippet; footer?: Snippet } = $props()

  let el: HTMLDivElement | undefined = $state()
  $effect(() => {
    const prev = document.activeElement as HTMLElement | null
    el?.querySelector<HTMLElement>('input, textarea, select, button.primary')?.focus()
    return () => prev?.focus?.()
  })
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); onclose() }
    if (e.key === 'Tab' && el) {
      // keep keyboard focus inside the dialog
      const f = [...el.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')].filter((x) => x.offsetParent !== null)
      if (!f.length) return
      const first = f[0], last = f[f.length - 1]
      if (e.shiftKey && (document.activeElement === first || !el.contains(document.activeElement))) { e.preventDefault(); last.focus() }
      else if (!e.shiftKey && (document.activeElement === last || !el.contains(document.activeElement))) { e.preventDefault(); first.focus() }
    }
  }
</script>

<svelte:window onkeydown={key} />
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="modal" bind:this={el} style:width={width + 'px'} role="dialog" aria-modal="true" aria-label={title}>
    <header>
      <h3>{title}</h3>
      <button class="icon-btn sm" onclick={onclose} aria-label="Close"><X size={16} /></button>
    </header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 900; background: var(--scrim); backdrop-filter: blur(6px); display: grid; place-items: center; animation: fadein 150ms both; }
  .modal { max-width: calc(100vw - 40px); max-height: calc(100vh - 60px); display: flex; flex-direction: column; background: var(--bg-2); border: var(--border-w) solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 16px 20px 8px; }
  h3 { font-size: 17px; }
  .body { padding: 8px 20px 16px; overflow: auto; }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 12px 20px 16px; border-top: var(--border-w) solid var(--border); }
</style>
