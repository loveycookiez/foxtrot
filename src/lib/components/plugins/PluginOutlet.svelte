<script lang="ts">
  /**
   * Renders plugin-registered components, each inside an error boundary: a component that throws
   * shows a small badge instead of breaking the surrounding UI, and the error is reported to the
   * plugin host (Settings > Plugins shows it).
   */
  import type { ComponentEntry } from '../../plugins/slots.svelte'
  import { slots } from '../../plugins/slots.svelte'
  import { TriangleAlert } from '@lucide/svelte'

  let { entries, compact = false }: { entries: ComponentEntry[]; compact?: boolean } = $props()
</script>

{#each entries as e (e.uid)}
  <svelte:boundary onerror={(err) => slots.onError(e.pluginId, 'render', err)}>
    <e.component {...e.props} />
    {#snippet failed(_err, reset)}
      <button class="pfail" class:compact onclick={reset} title="{e.pluginName} failed to render. Click to retry."><TriangleAlert size={13} />{#if !compact}<span>{e.pluginName}</span>{/if}</button>
    {/snippet}
  </svelte:boundary>
{/each}

<style>
  .pfail { display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px; border-radius: var(--radius-pill); background: color-mix(in srgb, var(--danger) 14%, transparent); color: var(--danger); font-size: 11.5px; font-weight: 600; }
  .pfail.compact { padding: 4px; }
</style>
