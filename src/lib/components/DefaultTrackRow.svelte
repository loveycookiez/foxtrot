<script lang="ts">
  /** Default cells of a track list row. A skin can replace this (see appearances: TrackRow). */
  import Cover from './Cover.svelte'
  import { COLUMN_META } from '../stores/layout.svelte'
  import { toggleFavorite } from '../actions'
  import { nav } from '../stores/router.svelte'
  import { fmtTime, fmtDate } from '../util/format'
  import { Heart } from '@lucide/svelte'
  import type { TrackRowProps } from '../appearances/types'

  let { track: t, index: i, cols, current, playing: isPlaying, dense, artistInTitle }: TrackRowProps = $props()
</script>

{#each cols as c (c.id)}
  {#if c.id === 'index'}
    <div class="c idx dim">
      {#if isPlaying}
        <span class="eq"><i></i><i></i><i></i></span>
      {:else if current}
        <span style="color:var(--accent)">{i + 1}</span>
      {:else}{i + 1}{/if}
    </div>
  {:else if c.id === 'title'}
    <div class="c title">
      {#if !dense}<Cover path={t.coverPath} title={t.title} size={36} radius={6} />{/if}
      <div class="tt">
        <div class="ellip name" class:acc={current}>{t.title}</div>
        {#if artistInTitle && !dense}<div class="ellip sub dim">{t.artist}</div>{/if}
      </div>
      <button class="fav" class:on={t.favorite} aria-label={t.favorite ? 'Unfavorite' : 'Favorite'} onclick={(e) => { e.stopPropagation(); void toggleFavorite(t) }} ondblclick={(e) => e.stopPropagation()}>
        <Heart size={15} fill={t.favorite ? 'currentColor' : 'none'} />
      </button>
    </div>
  {:else if c.id === 'artist'}
    <div class="c ellip muted"><button type="button" class="link" onclick={(e) => { e.stopPropagation(); nav.artist(t.artist) }} onkeydown={(e) => e.stopPropagation()}>{t.artist}</button></div>
  {:else if c.id === 'album'}
    <div class="c ellip muted">{#if t.album}<button type="button" class="link" onclick={(e) => { e.stopPropagation(); nav.album(t.albumArtist ?? t.artist, t.album!) }} onkeydown={(e) => e.stopPropagation()}>{t.album}</button>{/if}</div>
  {:else if c.id === 'genre'}<div class="c ellip muted">{t.genre ?? ''}</div>
  {:else if c.id === 'year'}<div class="c muted">{t.year ?? ''}</div>
  {:else if c.id === 'plays'}<div class="c muted right">{t.playCount}</div>
  {:else if c.id === 'added'}<div class="c ellip muted">{fmtDate(t.addedAt)}</div>
  {:else if c.id === 'format'}<div class="c"><span class="chip">{t.format.toUpperCase()}</span></div>
  {:else if c.id === 'duration'}<div class="c muted right tnum">{fmtTime(t.durationMs)}</div>
  {/if}
{/each}

<style>
  .c { min-width: 0; padding-right: 10px; font-size: 13px; }
  .c.right { text-align: right; }
  .idx { font-variant-numeric: tabular-nums; }
  .tnum { font-variant-numeric: tabular-nums; }
  .title { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .tt { min-width: 0; flex: 1; }
  .name { font-weight: 550; font-size: 13.5px; }
  .sub { font-size: 12px; }
  .fav { opacity: 0; color: var(--text-3); width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; transition: opacity var(--t), color var(--t); }
  :global(.row:hover) .fav, .fav.on { opacity: 1; }
  .fav.on { color: var(--accent); }
  .fav:hover { color: var(--text); }
  .fav.on:hover { color: var(--accent); }
  button.link { display: block; max-width: 100%; padding: 0; border: 0; background: none; font: inherit; color: inherit; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  button.link:hover { text-decoration: underline; color: var(--text); }
  .eq { display: inline-flex; gap: 2px; align-items: flex-end; height: 14px; }
  .eq i { width: 3px; background: var(--accent); border-radius: calc(2px * var(--radius-scale)); animation: eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: -0.3s; }
  .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq { 0%, 100% { height: 3px; } 50% { height: 14px; } }
</style>
