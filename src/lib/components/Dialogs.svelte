<script lang="ts">
  import Modal from './Modal.svelte'
  import { ui } from '../stores/ui.svelte'

  let checked = $state(false)
  let text = $state('')
  $effect(() => { if (ui.confirmState) checked = ui.confirmState.checkboxDefault ?? false })
  $effect(() => { if (ui.promptState) text = ui.promptState.value })

  function doneConfirm(ok: boolean) {
    const c = ui.confirmState
    ui.confirmState = null
    c?.resolve({ ok, checked })
  }
  function donePrompt(save: boolean) {
    const p = ui.promptState
    ui.promptState = null
    p?.resolve(save ? text : null)
  }
</script>

{#if ui.confirmState}
  {@const c = ui.confirmState}
  <Modal title={c.title} width={440} onclose={() => doneConfirm(false)}>
    <p class="muted">{c.message}</p>
    {#if c.checkbox}
      <label class="chk"><input type="checkbox" bind:checked /> {c.checkbox}</label>
    {/if}
    {#snippet footer()}
      <button class="btn ghost" onclick={() => doneConfirm(false)}>Cancel</button>
      <button class="btn primary" class:danger={c.danger} class:solid={c.danger} onclick={() => doneConfirm(true)}>{c.confirmLabel}</button>
    {/snippet}
  </Modal>
{/if}

{#if ui.promptState}
  {@const p = ui.promptState}
  <Modal title={p.title} width={440} onclose={() => donePrompt(false)}>
    <!-- svelte-ignore a11y_label_has_associated_control -->
    <label class="lbl">{p.label}</label>
    {#if p.multiline}
      <textarea class="input" rows="4" bind:value={text}></textarea>
    {:else}
      <input class="input" bind:value={text} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); donePrompt(true) } }} />
    {/if}
    {#snippet footer()}
      <button class="btn ghost" onclick={() => donePrompt(false)}>Cancel</button>
      <button class="btn primary" onclick={() => donePrompt(true)}>{p.confirmLabel}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .chk { display: flex; gap: 8px; align-items: center; margin-top: 14px; font-size: 13px; cursor: pointer; }
  .lbl { display: block; font-size: 12px; color: var(--text-2); margin-bottom: 6px; }
</style>
