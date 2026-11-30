<script lang="ts">
  /** Root of a plugin overlay window ("overlay-<pluginId>[--name]"): renders that plugin's window component. */
  import { onMount } from 'svelte'
  import { pluginHost } from '../../plugins/host.svelte'
  import { parseOverlayLabel } from '../../util/win'
  import { TriangleAlert } from '@lucide/svelte'

  let { label }: { label: string } = $props()
  const parsed = $derived(parseOverlayLabel(label))
  const ctx = $derived(parsed ? pluginHost.windowContext(parsed.pluginId) : null)
  const Comp = $derived(ctx?.def.windows?.[parsed?.name ?? 'default'] ?? null)

  onMount(() => {
    document.documentElement.classList.add('overlay-window')
    return () => document.documentElement.classList.remove('overlay-window')
  })
</script>

{#if ctx && Comp}
  <svelte:boundary onerror={(e) => console.error(`[plugin ${ctx.def.id}] window`, e)}>
    <Comp api={ctx.api} settings={ctx.settings} />
    {#snippet failed(err)}
      <div class="err" data-tauri-drag-region><TriangleAlert size={16} /> {ctx.def.name} window failed: {String((err as Error)?.message ?? err)}</div>
    {/snippet}
  </svelte:boundary>
{:else}
  <div class="err" data-tauri-drag-region><TriangleAlert size={16} /> No plugin window for "{label}"</div>
{/if}

<style>
  .err { display: flex; align-items: center; gap: 8px; height: 100vh; padding: 16px; background: var(--bg); color: var(--danger); font-size: 13px; }
</style>
