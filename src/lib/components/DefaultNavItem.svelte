<script lang="ts">
  /** Default content of a sidebar navigation button (icon, label, badge). Skins can replace it (see appearances). */
  import type { NavItemProps } from '../appearances/types'

  let { id, label, icon: I, active, collapsed, badge }: NavItemProps = $props()
</script>

<I size={18} strokeWidth={active ? 2.3 : 1.9} />
{#if !collapsed}<span class="ellip">{label}</span>{/if}
{#if id === 'downloads' && badge > 0}<span class="badge" class:abs={collapsed}>{badge}</span>{/if}
