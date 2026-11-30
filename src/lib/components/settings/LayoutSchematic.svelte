<script lang="ts">
  /** Tiny wireframe of a layout (drawn purely from LayoutData). */
  import type { LayoutData } from '../../stores/layout.svelte'

  let { d }: { d: LayoutData } = $props()
  const W = 120, H = 78, TB = 6
  const tabs = $derived(d.navStyle === 'tabs')
  const top0 = $derived(TB + (tabs ? 6 : 0))
  const pbH = $derived(d.playerBarVariant === 'compact' ? 7 : 10)
  const pbTop = $derived(d.playerBarPos === 'top')
  const floating = $derived(d.playerBarVariant === 'floating')
  const midTop = $derived(top0 + (pbTop && !floating ? pbH : 0))
  const midBot = $derived(H - (!pbTop && !floating ? pbH : 0))
  const sbW = $derived(!d.sidebarVisible ? 0 : d.sidebarCollapsed ? 8 : Math.round((d.sidebarWidth / 1280) * W * 1.25))
  const rpW = $derived(d.rightOpen ? Math.round((d.rightWidth / 1280) * W * 1.1) : 0)
  const sbX = $derived(d.sidebarSide === 'right' ? W - sbW : 0)
  const contentX = $derived(d.sidebarSide === 'right' ? 0 : sbW)
  const contentW = $derived(W - sbW - rpW)
  const rpX = $derived(d.sidebarSide === 'right' ? W - sbW - rpW : W - rpW)
  const pageW = $derived(d.contentMaxWidth > 0 ? Math.min(contentW - 6, (d.contentMaxWidth / 1500) * (contentW - 6)) : contentW - 6)
  const pageX = $derived(d.contentAlign === 'start' ? contentX + 3 : contentX + (contentW - pageW) / 2)
  const cardsN = $derived(Math.max(2, Math.min(6, Math.round(4 / d.coverScale))))
</script>

<svg viewBox="0 0 {W} {H}" class="sch" aria-hidden="true">
  <rect x="0" y="0" width={W} height={H} rx="5" class="bg" />
  <rect x="0" y="0" width={W} height={TB} class="tb" />
  {#if tabs}
    {#each [0, 1, 2, 3] as i}<rect x={6 + i * 15} y={TB + 1.5} width="12" height="3" rx="1.5" class={i === 0 ? 'ac' : 'ln'} />{/each}
  {/if}
  {#if sbW}
    <rect x={sbX} y={midTop} width={sbW} height={midBot - midTop} class="sb" />
    {#each [0, 1, 2, 3, 4] as i}{#if !(tabs && i < 3)}<rect x={sbX + 2} y={midTop + 3 + i * 5} width={sbW - 4} height="3" rx="1.5" class={i === 0 && !tabs ? 'ac' : 'ln'} />{/if}{/each}
  {/if}
  {#if rpW}
    <rect x={rpX} y={midTop} width={rpW} height={midBot - midTop} class="rp" />
    {#each [0, 1, 2, 3] as i}<rect x={rpX + 2} y={midTop + 3 + i * 5} width={rpW - 4} height="3" rx="1.5" class="ln" />{/each}
  {/if}
  <rect x={pageX} y={midTop + 3} width={pageW * 0.45} height="4" rx="2" class="hd" />
  {#each Array(cardsN) as _, i}
    {@const cw = (pageW - (cardsN - 1) * 2) / cardsN}
    <rect x={pageX + i * (cw + 2)} y={midTop + 10} width={cw} height={Math.min(cw, 16)} rx="2" class="cd" />
  {/each}
  {#each [0, 1, 2] as i}<rect x={pageX} y={midTop + 30 + i * (d.density === 'compact' ? 4 : 6)} width={pageW} height={d.density === 'compact' ? 2.5 : 4} rx="1" class="ln" />{/each}
  {#if floating}
    <rect x={contentX + contentW * 0.12} y={pbTop ? midTop + 2 : midBot - pbH - 3} width={contentW * 0.76} height={pbH} rx={pbH / 2} class="pb fl" />
  {:else}
    <rect x="0" y={pbTop ? top0 : H - pbH} width={W} height={pbH} class="pb" />
  {/if}
  <circle cx={floating ? contentX + contentW / 2 : W / 2} cy={floating ? (pbTop ? midTop + 2 + pbH / 2 : midBot - 3 - pbH / 2) : pbTop ? top0 + pbH / 2 : H - pbH / 2} r={pbH / 3.2} class="ac" />
</svg>

<style>
  .sch { display: block; width: 100%; height: auto; }
  .bg { fill: var(--bg-2); stroke: var(--border); }
  .tb { fill: var(--surface-2); }
  .sb, .rp { fill: var(--surface-2); }
  .pb { fill: var(--surface-3); }
  .pb.fl { stroke: var(--border-strong); stroke-width: 0.6; }
  .ln { fill: var(--surface-3); }
  .hd { fill: var(--text-3); }
  .cd { fill: var(--accent-soft); stroke: var(--accent); stroke-width: 0.4; }
  .ac { fill: var(--accent); }
</style>
