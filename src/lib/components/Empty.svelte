<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  let { icon, title, text = '', children, compact = false }: { icon?: Component<any>; title: string; text?: string; children?: Snippet; compact?: boolean } = $props()
  const Icon = $derived(icon)
</script>

<div class="empty fade-in" class:compact>
  {#if Icon}<div class="ic"><Icon size={compact ? 22 : 30} strokeWidth={1.5} /></div>{/if}
  <h3>{title}</h3>
  {#if text}<p>{text}</p>{/if}
  {#if children}<div class="cta">{@render children()}</div>{/if}
</div>

<style>
  .empty { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 8px; padding: 56px 24px; color: var(--text-2); }
  .empty.compact { padding: 24px 12px; }
  .ic { width: 64px; height: 64px; border-radius: calc(20px * var(--radius-scale)); display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); margin-bottom: 6px; }
  .compact .ic { width: 44px; height: 44px; border-radius: calc(14px * var(--radius-scale)); }
  h3 { color: var(--text); font-size: 16px; }
  p { max-width: 380px; font-size: 13px; }
  .cta { margin-top: 10px; display: flex; gap: 8px; }
</style>
