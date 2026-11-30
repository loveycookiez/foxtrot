<script lang="ts" generics="T extends string">
  /** Segmented control: one of a few options. */
  let { options, value, onpick, size = 'md' }: { options: readonly (readonly [T, string])[]; value: T; onpick: (v: T) => void; size?: 'sm' | 'md' } = $props()
</script>

<div class="seg {size}" role="group">
  {#each options as [v, l] (v)}<button class:on={value === v} aria-pressed={value === v} onclick={() => onpick(v)}>{l}</button>{/each}
</div>

<style>
  .seg { display: flex; gap: 2px; background: var(--surface-2); padding: 3px; border-radius: var(--radius-pill); flex-wrap: wrap; }
  .seg button { padding: 5px 14px; border-radius: var(--radius-pill); font-size: 13px; font-weight: 600; color: var(--text-2); white-space: nowrap; transition: background var(--t), color var(--t); }
  .seg button:hover:not(.on) { color: var(--text); }
  .seg button.on { background: var(--accent); color: var(--on-accent); }
  .sm button { padding: 3px 11px; font-size: 12px; }
</style>
