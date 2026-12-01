<script lang="ts">
  import type { Track } from '../api'
  import { ui } from '../stores/ui.svelte'
  import { Globe, Search } from '@lucide/svelte'

  let { track }: { track: Track } = $props()

  const provider = $derived(track.matchProvider === 'deezer' ? ' (Deezer)' : track.matchProvider === 'itunes' ? ' (iTunes)' : '')
  const label = $derived(
    track.matchStatus === 'matched' ? 'Matched online' + provider
    : track.matchStatus === 'manual' ? (track.matchProvider ? 'Matched by you' + provider : 'No online match (set by you)')
    : track.matchStatus === 'none' ? 'No online match'
    : track.matchStatus === 'pending' ? 'Waiting to match' : '',
  )
</script>

{#if track.source === 'local'}
  <div class="ms">
    <Globe size={13} />
    <span class="lb">{label || 'Not matched online'}</span>
    <button class="btn sm ghost" onclick={() => (ui.matchTrack = track)}><Search size={12} /> Find match…</button>
  </div>
{/if}

<style>
  .ms { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: 12.5px; color: var(--text-2); margin-top: 6px; }
  .ms .lb { flex: 1; min-width: 0; }
  .ms .btn { padding: 3px 8px; font-size: 11.5px; }
</style>
