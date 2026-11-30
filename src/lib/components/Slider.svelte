<script lang="ts">
  let { value = $bindable(0), min = 0, max = 1, step = 0.01, always = false, label = '', oninput, onchange, disabled = false }:
    { value?: number; min?: number; max?: number; step?: number; always?: boolean; label?: string; oninput?: (v: number) => void; onchange?: (v: number) => void; disabled?: boolean } = $props()
  const pct = $derived(((value - min) / (max - min || 1)) * 100)
</script>

<input
  class="slider"
  class:always
  type="range"
  {min} {max} {step} {disabled}
  aria-label={label}
  style:--p={pct + '%'}
  bind:value
  oninput={() => oninput?.(value)}
  onchange={() => onchange?.(value)}
/>
