<script lang="ts">
  import { CircleCheck, CircleAlert, RefreshCw, Send } from '@lucide/svelte'
  import type { Rx } from '../shared/rx.svelte'
  import type { ScrobbleView } from './view'

  let { view, check, sendNow }: { view: Rx<ScrobbleView>; check: () => Promise<void>; sendNow: () => Promise<void> } = $props()

  const v = $derived(view.value)
  let busy = $state(false)
  const run = async (fn: () => Promise<void>) => { busy = true; try { await fn() } finally { busy = false } }
</script>

<section class="scrobble">
  {#if !v.configured}
    <p class="dim">Paste your user token from <b>listenbrainz.org → Settings → User token</b> above to start.</p>
  {:else}
    <p class="row">
      {#if v.user}<CircleCheck size={16} class="ok" /> Signed in as <b>{v.user}</b>
      {:else if v.error}<CircleAlert size={16} class="bad" /> {v.error}
      {:else}<span class="dim">Token not checked yet.</span>{/if}
    </p>
    <p class="row dim">
      {#if v.queued > 0}{v.queued} {v.queued === 1 ? 'listen' : 'listens'} waiting to be sent{v.retryAt ? `, next try at ${new Date(v.retryAt).toLocaleTimeString()}` : ''}.
      {:else}Nothing waiting to be sent.{/if}
      {#if v.sent > 0} {v.sent} sent this session.{/if}
    </p>
    <div class="btns">
      <button class="btn sm" disabled={busy} onclick={() => run(check)}><RefreshCw size={14} /> Check token</button>
      <button class="btn sm" disabled={busy || v.queued === 0} onclick={() => run(sendNow)}><Send size={14} /> Send now</button>
    </div>
  {/if}
</section>

<style>
  .scrobble { display: flex; flex-direction: column; gap: var(--sp-2); }
  .row { display: flex; align-items: center; gap: var(--sp-2); margin: 0; }
  p { margin: 0; }
  .dim { color: var(--text-3); }
  .btns { display: flex; gap: var(--sp-2); }
  .btns .btn { display: inline-flex; align-items: center; gap: 6px; }
  .scrobble :global(.ok) { color: var(--success); }
  .scrobble :global(.bad) { color: var(--danger); }
</style>
