<script lang="ts">
  /** Vertical drag handle. Reports the horizontal delta from where the drag started. */
  let { onstart, onmove, onend, side = 'right' }: { onstart?: () => void; onmove: (dx: number) => void; onend?: () => void; side?: 'left' | 'right' } = $props()
  let dragging = $state(false)

  function down(e: PointerEvent) {
    const x0 = e.clientX
    dragging = true
    onstart?.()
    const mv = (ev: PointerEvent) => onmove(ev.clientX - x0)
    const up = () => {
      dragging = false
      window.removeEventListener('pointermove', mv)
      window.removeEventListener('pointerup', up)
      document.body.style.cursor = ''
      onend?.()
    }
    document.body.style.cursor = 'col-resize'
    window.addEventListener('pointermove', mv)
    window.addEventListener('pointerup', up)
    e.preventDefault()
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="rz {side}" class:dragging onpointerdown={down} role="separator" aria-orientation="vertical"></div>

<style>
  .rz { position: absolute; top: 0; bottom: 0; width: 8px; z-index: 20; cursor: col-resize; }
  .rz.right { right: -4px; }
  .rz.left { left: -4px; }
  .rz::after { content: ''; position: absolute; top: 0; bottom: 0; left: 3px; width: 2px; background: var(--accent); opacity: 0; transition: opacity var(--t); }
  .rz:hover::after, .rz.dragging::after { opacity: 0.7; }
</style>
