<script lang="ts">
  /** Dense playlist-style row: two-digit numbers, a play marker, no covers, small text. */
  import { toggleFavorite } from '../../../actions'
  import { nav } from '../../../stores/router.svelte'
  import { fmtTime, fmtDate } from '../../../util/format'
  import type { TrackRowProps } from '../../types'

  let { track: t, index: i, cols, current, playing }: TrackRowProps = $props()
</script>

{#each cols as c (c.id)}
  {#if c.id === 'index'}
    <div class="c idx">{current ? (playing ? '\u25B6' : '\u2759\u2759') : String(i + 1).padStart(2, '0')}</div>
  {:else if c.id === 'title'}
    <div class="c title">
      <span class="ellip name" class:acc={current}>{t.title}</span>
      <button class="fav" class:on={t.favorite} aria-label={t.favorite ? 'Unfavorite' : 'Favorite'} onclick={(e) => { e.stopPropagation(); void toggleFavorite(t) }} ondblclick={(e) => e.stopPropagation()}>{t.favorite ? '\u2605' : '\u2606'}</button>
    </div>
  {:else if c.id === 'artist'}
    <div class="c ellip muted"><button type="button" class="link" onclick={(e) => { e.stopPropagation(); nav.artist(t.artist) }} onkeydown={(e) => e.stopPropagation()}>{t.artist}</button></div>
  {:else if c.id === 'album'}
    <div class="c ellip muted">{#if t.album}<button type="button" class="link" onclick={(e) => { e.stopPropagation(); nav.album(t.albumArtist ?? t.artist, t.album!) }} onkeydown={(e) => e.stopPropagation()}>{t.album}</button>{/if}</div>
  {:else if c.id === 'genre'}<div class="c ellip muted">{t.genre ?? ''}</div>
  {:else if c.id === 'year'}<div class="c muted">{t.year ?? ''}</div>
  {:else if c.id === 'plays'}<div class="c muted right">{t.playCount}</div>
  {:else if c.id === 'added'}<div class="c ellip muted">{fmtDate(t.addedAt)}</div>
  {:else if c.id === 'format'}<div class="c muted">{t.format.toUpperCase()}</div>
  {:else if c.id === 'duration'}<div class="c muted right">{fmtTime(t.durationMs)}</div>
  {/if}
{/each}

<style>
  .c { min-width: 0; padding-right: 8px; font-size: 12px; font-variant-numeric: tabular-nums; }
  .c.right { text-align: right; }
  .idx { font-family: var(--font-mono); font-size: 11px; color: var(--text-3); }
  :global(.row.playing) .idx { color: var(--accent); }
  .title { display: flex; align-items: center; gap: 6px; }
  .name { font-weight: 500; flex: 1; }
  .fav { width: 18px; font-size: 12px; line-height: 1; color: var(--text-3); opacity: 0; }
  :global(.row:hover) .fav, .fav.on { opacity: 1; }
  .fav.on { color: var(--accent-2); }
  button.link { display: block; max-width: 100%; padding: 0; border: 0; background: none; font: inherit; color: inherit; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  button.link:hover { text-decoration: underline; color: var(--text); }
</style>
