<script lang="ts">
  /** Automatic art for manual playlists: distinct album covers laid out like a print, never a gradient tile. */
  import './art.css'
  import { coverSrc } from '../../util/cover'

  let { covers, name = '', mini = false }: { covers: string[]; name?: string; mini?: boolean } = $props()
  const srcs = $derived(covers.map((c) => coverSrc(c)).filter((s): s is string => !!s))
  const n = $derived(Math.min(srcs.length, 4))
</script>

<div class="fx-art col n{n}" class:mini>
  {#if n === 1}
    <img class="full" src={srcs[0]} alt="" loading="lazy" decoding="async" draggable="false" />
    {#if !mini}<span class="band">{name}</span>{/if}
  {:else}
    {#each srcs.slice(0, n) as s}
      <img src={s} alt="" loading="lazy" decoding="async" draggable="false" />
    {/each}
  {/if}
  {#if !mini}<span class="grain"></span>{/if}
</div>

<style>
  .col { position: relative; width: 100%; height: 100%; display: grid; gap: 2px; background: var(--paper); container-type: size; }
  .mini { gap: 1px; }
  img { width: 100%; height: 100%; object-fit: cover; display: block; min-width: 0; min-height: 0; background: var(--surface-2); }
  .n4 { grid-template: 1fr 1fr / 1fr 1fr; }
  .n3 { grid-template: 1fr 1fr / 1.4fr 1fr; }
  .n3 img:first-child { grid-row: 1 / 3; }
  .n2 { grid-template: 1fr / 1.65fr 1fr; }
  .n1 { display: block; }
  .full { position: absolute; inset: 0; }
  .band { position: absolute; left: 0; right: 0; bottom: 0; padding: 3cqh 5cqw 3.4cqh; background: var(--paper); color: var(--ink); font-family: var(--font-display, var(--font-ui)); font-weight: 800; font-size: 6.4cqw; line-height: 1; letter-spacing: -0.01em; text-transform: uppercase; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .grain { mix-blend-mode: multiply; opacity: 0.12; }
</style>
