<script lang="ts">
  /** Numbered, uppercase menu entry, like the function list of a deck: "01 HOME". */
  import type { NavItemProps } from '../../types'

  let { id, label, icon: I, active, collapsed, badge, index }: NavItemProps = $props()
</script>

{#if collapsed}
  <I size={16} strokeWidth={2} />
{:else}
  <span class="no">{String(index + 1).padStart(2, '0')}</span>
  <span class="ellip lb">{label}</span>
{/if}
{#if id === 'downloads' && badge > 0}<span class="badge" class:abs={collapsed}>{badge}</span>{/if}

<style>
  .no { font: 10.5px var(--font-mono); opacity: 0.65; width: 16px; flex: none; }
  .lb { text-transform: uppercase; letter-spacing: 0.08em; font-size: 11.5px; font-weight: 600; }
</style>
