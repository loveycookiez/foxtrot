<script lang="ts">
  import { toasts } from '../stores/toasts.svelte'
  import { CheckCircle2, AlertCircle, Info, X } from '@lucide/svelte'
</script>

<div class="toasts" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div class="toast {t.kind}">
      {#if t.kind === 'success'}<CheckCircle2 size={17} />{:else if t.kind === 'error'}<AlertCircle size={17} />{:else}<Info size={17} />{/if}
      <span>{t.msg}</span>
      {#if t.action}<button class="act" onclick={() => { t.action?.run(); toasts.dismiss(t.id) }}>{t.action.label}</button>{/if}
      <button class="icon-btn sm" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 20px; bottom: var(--toast-bottom, calc(var(--player-h) + 20px)); z-index: 1200; display: flex; flex-direction: column; gap: 8px; align-items: flex-end; pointer-events: none; }
  .toast { pointer-events: auto; display: flex; align-items: center; gap: 10px; max-width: min(420px, calc(100vw - 40px)); padding: 10px 10px 10px 14px; border-radius: var(--radius-lg); background: var(--menu-bg); backdrop-filter: blur(var(--blur)); border: var(--border-w) solid var(--border); box-shadow: var(--shadow); font-size: 13px; animation: fadein 200ms var(--ease) both; }
  .toast > span { min-width: 0; overflow-wrap: anywhere; }
  .toast > :global(svg), .toast > button { flex: none; }
  .toast.success :global(svg:first-child) { color: var(--success); }
  .toast.error :global(svg:first-child) { color: var(--danger); }
  .toast.info :global(svg:first-child) { color: var(--accent); }
  .act { color: var(--accent); font-weight: 600; padding: 2px 6px; }
</style>
