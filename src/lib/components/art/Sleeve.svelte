<script lang="ts">
  /** Designed typographic sleeves for playlists without an image. Flat fields, print grain, theme-derived colour. */
  import './art.css'
  import { fitLines, initial, toneFor, type SleeveKind } from './lib'
  import { hash } from '../../util/format'

  let { kind, name = '', mini = false }: { kind: SleeveKind | 'type'; name?: string; mini?: boolean } = $props()

  const tone = $derived(kind === 'most' ? 'ta' : kind === 'fav' ? 'te' : kind === 'recent' ? 'tc' : kind === 'never' ? 'td' : kind === 'rules' ? 'tb' : toneFor(name))
  const h = $derived(hash(name || '?'))
  const headW = $derived(kind === 'fav' ? 72 : kind === 'never' ? 46 : kind === 'most' ? 56 : 82)
  const head = $derived(fitLines(name, headW, 2, kind === 'recent' || kind === 'rules' ? 14 : 13, 8)
    .map((l, i, all) => ({ ...l, y: 10 + all.slice(0, i + 1).reduce((a, x) => a + x.size * 0.96, 0) })))
  const knobs = $derived([18 + (h % 50), 30 + ((h >>> 4) % 50), 14 + ((h >>> 8) % 60)])
  const variant = $derived(h % 3)
  const big = $derived(fitLines(name, 82, 3, 30, 11))
  const alt = $derived(fitLines(name, 80, 2, 10, 6))
  // recently added: a month of days, the newest week filled
  const days = Array.from({ length: 30 }, (_, i) => i)
  const mdays = Array.from({ length: 16 }, (_, i) => i)
  const HEART = 'M50 90 C21 71 3 53 6 33 C8 16 28 8 41 21 C45 25 48 29 50 35 C53 28 58 22 66 19 C81 13 96 25 94 42 C92 59 72 76 50 90 Z'
  const CAP = 'letter-spacing:.14em;font-weight:700'
</script>

{#snippet heading()}
  {#each head as l}
    <text x="9" y={l.y} font-size={l.size} textLength={l.len} lengthAdjust="spacingAndGlyphs" fill="var(--k)">{l.t}</text>
  {/each}
{/snippet}

<div class="fx-art {tone}" class:mini>
  <svg viewBox="0 0 100 100" preserveAspectRatio="xMidYMid slice" aria-hidden="true" focusable="false">
    <rect width="100" height="100" fill="var(--f)" />

    {#if kind === 'most'}
      {#if mini}
        {#each [[14, 40], [40, 62], [66, 88]] as [x, ht], i}
          <line x1={x + 10} y1="104" x2={x + 10} y2={104 - ht} stroke={i === 2 ? 'var(--s)' : 'var(--k)'} stroke-width="22" stroke-dasharray="11 3.4" />
        {/each}
      {:else}
        {#each [[58, 26], [68, 40], [78, 56], [88, 74]] as [x, ht], i}
          <line x1={x} y1="104" x2={x} y2={104 - ht} stroke={i === 3 ? 'var(--s)' : 'var(--k)'} stroke-width="8.4" stroke-dasharray="5 1.6" />
        {/each}
        {@render heading()}
        <line x1="9" y1="85" x2="36" y2="85" stroke="var(--k)" stroke-width=".8" />
        <text x="9" y="91" font-size="4.4" fill="var(--k)" style={CAP}>PLAY COUNT</text>
      {/if}

    {:else if kind === 'fav'}
      {#if mini}
        <g transform="translate(8 10) rotate(-8 41 40) scale(.84)"><path d={HEART} fill="var(--s)" /></g>
      {:else}
        <g transform="translate(40 36) rotate(-12 50 50) scale(.6)"><path d={HEART} fill="var(--s)" /></g>
        {@render heading()}
        <line x1="9" y1="85" x2="30" y2="85" stroke="var(--k)" stroke-width=".8" />
        <text x="9" y="91" font-size="4.4" fill="var(--k)" style={CAP}>LOVED</text>
      {/if}

    {:else if kind === 'recent'}
      {#if mini}
        {#each mdays as d}
          {@const cx = 11 + (d % 4) * 20.5}
          {@const cy = 11 + Math.floor(d / 4) * 20.5}
          {#if d >= 11}
            <rect x={cx} y={cy} width="17" height="17" fill={d === 15 ? 'var(--k)' : 'var(--s)'} />
          {:else}
            <rect x={cx + 1} y={cy + 1} width="15" height="15" fill="none" stroke="var(--k)" stroke-opacity=".5" stroke-width="2" />
          {/if}
        {/each}
      {:else}
        {#each days as d}
          {@const cx = 9 + (d % 6) * 14}
          {@const cy = 48 + Math.floor(d / 6) * 8.4}
          {#if d >= 23}
            <rect x={cx} y={cy} width="11.6" height="6.4" fill={d === 29 ? 'var(--k)' : 'var(--s)'} />
          {:else}
            <rect x={cx + 0.5} y={cy + 0.5} width="10.6" height="5.4" fill="none" stroke="var(--k)" stroke-opacity=".55" stroke-width=".9" />
          {/if}
        {/each}
        {@render heading()}
        <text x="9" y="95" font-size="4.4" fill="var(--k)" style={CAP}>LAST 30 DAYS</text>
      {/if}

    {:else if kind === 'never'}
      {#if mini}
        <circle cx="58" cy="60" r="46" fill="var(--k)" />
        <circle cx="58" cy="60" r="32" fill="none" stroke="var(--f)" stroke-opacity=".25" stroke-width="1.6" />
        <circle cx="58" cy="60" r="16" fill="var(--s)" />
        <circle cx="58" cy="60" r="2.6" fill="var(--f)" />
      {:else}
        <circle cx="76" cy="72" r="42" fill="var(--k)" />
        {#each [35, 28, 21] as r}<circle cx="76" cy="72" r={r} fill="none" stroke="var(--f)" stroke-opacity=".2" stroke-width=".5" />{/each}
        <circle cx="76" cy="72" r="14" fill="var(--s)" />
        <circle cx="76" cy="72" r="1.7" fill="var(--f)" />
        <!-- price-sticker style seal, fully inside the tile -->
        <g transform="rotate(-9 76 72)">
          <rect x="60" y="66.5" width="32" height="11" fill="var(--f)" />
          <rect x="60" y="66.5" width="32" height="11" fill="none" stroke="var(--s)" stroke-width=".8" />
          <text x="76" y="74.3" font-size="5" text-anchor="middle" fill="var(--k)" style={CAP}>SEALED</text>
        </g>
        {@render heading()}
        <line x1="9" y1="85" x2="22" y2="85" stroke="var(--k)" stroke-width=".8" />
        <text x="9" y="91" font-size="4.4" fill="var(--k)" style={CAP}>0 PLAYS</text>
      {/if}

    {:else if kind === 'rules'}
      {#if mini}
        {#each [24, 50, 76] as y, i}
          {@const kx = 12 + knobs[i] * 0.62}
          <line x1="12" y1={y} x2="88" y2={y} stroke="var(--k)" stroke-opacity=".3" stroke-width="7" />
          <line x1="12" y1={y} x2={kx} y2={y} stroke="var(--k)" stroke-width="7" />
          <rect x={kx} y={y - 12} width="12" height="24" fill="var(--s)" />
        {/each}
      {:else}
        {#each [52, 65, 78] as y, i}
          {@const kx = 9 + knobs[i] * 0.72}
          <line x1="9" y1={y} x2="91" y2={y} stroke="var(--k)" stroke-opacity=".3" stroke-width="3" />
          <line x1="9" y1={y} x2={kx} y2={y} stroke="var(--k)" stroke-width="3" />
          <rect x={kx} y={y - 6} width="7" height="12" fill="var(--s)" />
        {/each}
        {@render heading()}
        <text x="9" y="94" font-size="4.4" fill="var(--k)" style={CAP}>BY RULE</text>
      {/if}

    {:else if mini}
      <!-- typographic sleeve, mark only -->
      {#if variant === 2}
        <rect width="26" height="100" fill="var(--k)" />
        <circle cx="64" cy="52" r="22" fill="none" stroke="var(--s)" stroke-width="8" />
      {:else}
        <rect x={variant === 0 ? 14 : 12} y="9" width="32" height="8" fill={variant === 0 ? 'var(--k)' : 'var(--s)'} />
        <text x={variant === 0 ? 14 : 86} text-anchor={variant === 0 ? 'start' : 'end'} y="92" font-size="78" fill={variant === 0 ? 'var(--s)' : 'var(--k)'} style="letter-spacing:-.04em">{initial(name)}</text>
      {/if}
    {:else if variant === 0}
      <!-- title sits clear above the cropped initial -->
      {#each alt as l, i}
        <text x="9" y={10 + alt.slice(0, i + 1).reduce((a, x) => a + x.size * 0.96, 0)} font-size={l.size} textLength={l.len} lengthAdjust="spacingAndGlyphs" fill="var(--k)">{l.t}</text>
      {/each}
      <line x1="9" y1="32" x2="91" y2="32" stroke="var(--k)" stroke-width=".7" />
      <text x="91" y="97" text-anchor="end" font-size="74" fill="var(--s)" style="letter-spacing:-.04em">{initial(name)}</text>
    {:else if variant === 1}
      <rect x="9" y="9" width="30" height="5" fill="var(--s)" />
      <line x1="9" y1="20" x2="91" y2="20" stroke="var(--k)" stroke-width=".7" />
      {#each big as l, i}
        <text x="9" y={96 - (big.length - 1 - i) * (l.size * 0.98)} font-size={l.size} textLength={l.len} lengthAdjust="spacingAndGlyphs" fill="var(--k)">{l.t}</text>
      {/each}
    {:else}
      <rect width="23" height="100" fill="var(--k)" />
      <text transform="translate(16 94) rotate(-90)" font-size="10" fill="var(--f)" textLength={Math.min(80, Math.max(20, (name || ' ').length * 6.2))} lengthAdjust="spacingAndGlyphs">{name.toUpperCase()}</text>
      <circle cx="64" cy="50" r="23" fill="none" stroke="var(--s)" stroke-width="7" />
      <circle cx="64" cy="50" r="4.5" fill="var(--s)" />
      <line x1="34" y1="88" x2="91" y2="88" stroke="var(--k)" stroke-width=".8" />
    {/if}
  </svg>
  {#if !mini}<span class="grain"></span>{/if}
</div>

<style>
  .fx-art { position: relative; width: 100%; height: 100%; overflow: hidden; background: var(--f); }
  svg { display: block; width: 100%; height: 100%; }
</style>
