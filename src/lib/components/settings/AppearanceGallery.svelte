<script lang="ts">
  /** Settings > Appearance: whole-app looks (theme + layout + replaced surfaces) with Undo. */
  import AppearanceCard from './AppearanceCard.svelte'
  import { appearances, applyAppearance, activeAppearance } from '../../appearances/registry'

  const activeId = $derived(activeAppearance()?.id)
</script>

<p class="help dim">An appearance changes how the app is built, not just its colours: the player bar, sidebar entries and track rows get a different design, and it picks matching dark and light themes and a layout. You can undo it from the notification, then change any theme or layout detail below.</p>
<div class="grid">
  {#each appearances as a (a.id)}
    <AppearanceCard appearance={a} active={a.id === activeId} onpick={() => applyAppearance(a.id)} />
  {/each}
</div>

<style>
  .help { font-size: 12.5px; padding: 8px 0 14px; max-width: 720px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; padding-bottom: 16px; }
</style>
