<script lang="ts">
  import Modal from './Modal.svelte'
  import { changelog, changelogBetween } from '../changelog'
  import { settings } from '../stores/settings.svelte'
  import { ui } from '../stores/ui.svelte'

  let { since = null, title = 'Changelog', current = null }: { since?: string | null; title?: string; current?: string | null } = $props()
  const entries = $derived(since && current ? changelogBetween(since, current) : changelog)
  const close = () => { ui.changelog = null }
  function disable() { settings.update({ showChangelog: false }); close() }
</script>

<Modal {title} onclose={close} width={560}>
  {#each entries as e (e.version)}
    <section>
      <h3>{e.version}{#if e.date}<span class="dim date">{e.date}</span>{/if}</h3>
      {#each e.groups as g}
        {#if g.title}<h4>{g.title}</h4>{/if}
        <ul>{#each g.items as it}<li>{it}</li>{/each}</ul>
      {/each}
    </section>
  {:else}
    <p class="dim">No release notes for this version.</p>
  {/each}
  {#snippet footer()}
    {#if since}<button class="link dim" onclick={disable}>Don't show after updates</button><span class="sp"></span>{/if}
    <button class="btn primary" onclick={close}>Close</button>
  {/snippet}
</Modal>

<style>
  section + section { margin-top: 18px; padding-top: 14px; border-top: var(--border-w) solid var(--border); }
  h3 { font-size: 15px; display: flex; align-items: baseline; gap: 10px; }
  .date { font-size: 12px; font-weight: 400; }
  h4 { font-size: 12px; margin: 12px 0 4px; color: var(--text-2); text-transform: var(--label-transform); letter-spacing: 0.06em; }
  ul { margin: 6px 0 0; padding-left: 18px; list-style: disc; font-size: 13px; line-height: 1.5; }
  li { margin: 4px 0; }
  .sp { flex: 1; }
  .link { font-size: 12.5px; text-decoration: underline; }
  .link:hover { color: var(--text); }
</style>
