<script lang="ts">
  import Modal from './Modal.svelte'
  import { updates } from '../stores/updates.svelte'
  import { ui } from '../stores/ui.svelte'
  import { openExternal } from '../util/win'

  const a = $derived(updates.available)
  const st = $derived(updates.status)
  const busy = $derived(updates.busy)
  /** No in-app install for this copy (e.g. a Linux .deb): offer the release page instead. */
  const manualUrl = $derived(a?.manualDownloadUrl ?? null)

  /** Release notes (markdown) as plain headings / bullets / paragraphs. No HTML is ever injected. */
  const lines = $derived.by(() => {
    const out: { kind: 'h' | 'li' | 'p'; text: string }[] = []
    for (const raw of (a?.notes ?? '').split(/\r?\n/)) {
      const l = raw.trim()
      if (!l) continue
      const h = /^#{1,6}\s+(.+)$/.exec(l)
      const li = /^[-*]\s+(.+)$/.exec(l)
      if (h) out.push({ kind: 'h', text: h[1] })
      else if (li) out.push({ kind: 'li', text: li[1] })
      else out.push({ kind: 'p', text: l })
    }
    return out
  })
  const close = () => { if (!busy) ui.updateModal = false }
  async function later() { updates.later(); ui.updateModal = false }
  async function skip() { if (a) { await updates.skip(a.version); ui.updateModal = false } }
</script>

<Modal title={a ? `Foxtrot ${a.version} is available` : 'Update'} onclose={close} width={480}>
  {#if a}
    <p class="dim sub">You have {a.currentVersion}{a.date ? ` · released ${a.date}` : ''}</p>
    {#if lines.length}
      <div class="notes">
        {#each lines as l}
          {#if l.kind === 'h'}<h4>{l.text}</h4>
          {:else if l.kind === 'li'}<div class="li"><span>•</span><span>{l.text}</span></div>
          {:else}<p>{l.text}</p>{/if}
        {/each}
      </div>
    {/if}
    {#if st.phase === 'downloading' || st.phase === 'installing'}
      <div class="bar" role="progressbar" aria-valuenow={Math.round(st.progress * 100)} aria-valuemin="0" aria-valuemax="100"><i style:width={st.phase === 'installing' ? '100%' : st.progress * 100 + '%'}></i></div>
      <p class="dim small">{st.phase === 'installing' ? 'Installing. Foxtrot will reopen in a moment…' : `Downloading… ${Math.round(st.progress * 100)}%`}</p>
    {:else if manualUrl}
      <p class="dim small hint">This copy of Foxtrot can't update itself. Download the new version from the release page and install it the same way as before. Your library and settings are kept.</p>
    {:else}
      <p class="dim small hint">Foxtrot will close, install the update and reopen. Your library and settings are kept.</p>
    {/if}
    {#if st.lastError}<p class="err small">{st.lastError}</p>{/if}
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={skip} disabled={busy}>Skip this version</button>
    <button class="btn" onclick={later} disabled={busy}>Later</button>
    {#if manualUrl}
      <button class="btn primary" onclick={() => openExternal(manualUrl)} disabled={!a}>Download</button>
    {:else}
      <button class="btn primary" onclick={() => updates.install()} disabled={busy || !a}>Update and restart</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .sub { font-size: 12.5px; margin-bottom: 10px; }
  .notes { max-height: 260px; overflow: auto; padding: 10px 12px; border-radius: var(--radius-md); background: var(--card-bg); border: var(--border-w) solid var(--border); font-size: 13px; line-height: 1.5; }
  h4 { font-size: 12px; margin: 8px 0 4px; color: var(--text-2); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  h4:first-child { margin-top: 0; }
  .li { display: flex; gap: 8px; margin: 3px 0; }
  .li span:first-child { color: var(--text-3); }
  p { margin: 4px 0; }
  .hint { margin-top: 12px; }
  .small { font-size: 12px; }
  .err { color: var(--danger, #e5484d); margin-top: 8px; }
  .bar { height: 6px; border-radius: 3px; background: var(--hover); overflow: hidden; margin-top: 14px; }
  .bar i { display: block; height: 100%; background: var(--accent); transition: width 200ms linear; }
</style>
