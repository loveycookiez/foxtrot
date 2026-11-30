<script lang="ts">
  import Resizer from './Resizer.svelte'
  import QueuePanel from './QueuePanel.svelte'
  import LyricsView from './LyricsView.svelte'
  import InfoPanel from './InfoPanel.svelte'
  import { layout, type RightTab } from '../stores/layout.svelte'
  import { X } from '@lucide/svelte'

  const tabs: { id: RightTab; label: string }[] = [{ id: 'queue', label: 'Queue' }, { id: 'lyrics', label: 'Lyrics' }, { id: 'info', label: 'Info' }]
  let w0 = 0
</script>

{#if layout.d.rightOpen}
  <aside class="rp" style:width={layout.d.rightWidth + 'px'}>
    <Resizer side="left" onstart={() => (w0 = layout.d.rightWidth)} onmove={(dx) => layout.set({ rightWidth: Math.max(260, Math.min(620, w0 - dx)) })} />
    <div class="tabs" role="tablist">
      {#each tabs as t}
        <button role="tab" aria-selected={layout.d.rightTab === t.id} class:on={layout.d.rightTab === t.id} onclick={() => layout.set({ rightTab: t.id })}>{t.label}</button>
      {/each}
      <span class="sp"></span>
      <button class="icon-btn sm" onclick={() => layout.set({ rightOpen: false })} aria-label="Close panel"><X size={15} /></button>
    </div>
    <div class="content">
      {#if layout.d.rightTab === 'queue'}<QueuePanel />
      {:else if layout.d.rightTab === 'lyrics'}<LyricsView />
      {:else}<InfoPanel />{/if}
    </div>
  </aside>
{/if}

<style>
  .rp { position: relative; flex: none; display: flex; flex-direction: column; background: var(--rightpanel-bg); backdrop-filter: blur(var(--blur)); border-left: var(--border-w) solid var(--border); min-height: 0; animation: slide 200ms var(--ease) both; }
  @keyframes slide { from { opacity: 0; transform: translateX(16px); } }
  .tabs { display: flex; align-items: center; gap: 2px; padding: 8px 10px 4px; }
  .tabs button[role='tab'] { padding: 6px 12px; border-radius: var(--radius-pill); font-weight: 600; font-size: 13px; color: var(--text-2); transition: background var(--t), color var(--t); }
  .tabs button[role='tab']:hover { color: var(--text); }
  .tabs button[role='tab'].on { background: var(--surface-2); color: var(--text); }
  .sp { flex: 1; }
  .content { flex: 1; min-height: 0; }
</style>
