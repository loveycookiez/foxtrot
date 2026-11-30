<script lang="ts">
  /** Placeholder for a song without a cover: flat theme-tinted field, accent bar and a big initial. */
  import './art.css'
  import { initial, NEUTRALS } from './lib'
  import { hash } from '../../util/format'

  let { seed = '', mini = false }: { seed?: string; mini?: boolean } = $props()
  const h = $derived(hash(seed || '?'))
  const tone = $derived(NEUTRALS[h % NEUTRALS.length])
  const flip = $derived((h >>> 3) % 2 === 1)
</script>

<div class="fx-art {tone}">
  <svg viewBox="0 0 100 100" preserveAspectRatio="xMidYMid slice" aria-hidden="true" focusable="false">
    <!-- one consistent placeholder: a bar of accent and a big, left-set initial -->
    <rect x={flip ? 60 : 12} y="10" width={mini ? 28 : 26} height={mini ? 9 : 6} fill="var(--s)" />
    <text x={flip ? 88 : 12} text-anchor={flip ? 'end' : 'start'} y="90" font-size="72" fill="var(--k)">{initial(seed)}</text>
  </svg>
</div>

<style>
  .fx-art { width: 100%; height: 100%; background: var(--f); }
  svg { display: block; width: 100%; height: 100%; }
  text { text-transform: none; font-weight: 700; }
</style>
