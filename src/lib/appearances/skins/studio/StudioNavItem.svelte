<script lang="ts">
  /** Quiet sidebar entry: a small accent-coloured icon and a sentence-case label. */
  import type { NavItemProps } from '../../types'

  let { id, label, icon: I, collapsed, badge }: NavItemProps = $props()
</script>

<span class="ic"><I size={collapsed ? 18 : 16} strokeWidth={1.8} /></span>
{#if !collapsed}<span class="ellip lb">{label}</span>{/if}
{#if id === 'downloads' && badge > 0}<span class="badge" class:abs={collapsed}>{badge}</span>{/if}

<style>
  .ic { display: grid; place-items: center; width: 20px; flex: none; color: var(--accent); }
  .lb { font-size: 13px; }
</style>
