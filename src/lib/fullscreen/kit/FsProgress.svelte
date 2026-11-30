<script lang="ts">
  /** Seek bar with elapsed / total time. Hides with the other controls (class fs-ctl) unless `always`. */
  import SeekBar from '../../components/SeekBar.svelte'
  import { playerStore as p } from '../../stores/player.svelte'
  import { fmtTime } from '../../util/format'

  let { maxWidth = 1100, times = true, always = false }: { maxWidth?: number; times?: boolean; always?: boolean } = $props()
</script>

<div class="seekrow" class:fs-ctl={!always} style:max-width={maxWidth ? maxWidth + 'px' : 'none'}>
  {#if times}<span class="time">{fmtTime(p.pos)}</span>{/if}
  <SeekBar value={p.pos} duration={p.duration} onseek={(ms) => void p.seek(ms)} />
  {#if times}<span class="time">{fmtTime(p.duration)}</span>{/if}
</div>

<style>
  .seekrow { display: flex; align-items: center; gap: 12px; width: 100%; margin: 0 auto; }
  .time { font-size: 13px; color: var(--fs-fg-2); width: 46px; text-align: center; font-variant-numeric: tabular-nums; }
  .seekrow :global(.seek .track) { background: var(--fs-track); }
</style>
