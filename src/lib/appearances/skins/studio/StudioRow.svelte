<script lang="ts">
  /** Airy row: the number turns into a play glyph on hover, a larger cover, the artist under the title when its column is hidden. */
  import Cover from '../../../components/Cover.svelte'
  import { toggleFavorite } from '../../../actions'
  import { nav } from '../../../stores/router.svelte'
  import { fmtTime, fmtDate } from '../../../util/format'
  import { Heart, Play } from '@lucide/svelte'
  import type { TrackRowProps } from '../../types'

  let { track: t, index: i, cols, current, playing, dense, artistInTitle }: TrackRowProps = $props()
</script>

{#each cols as c (c.id)}
  {#if c.id === 'index'}
    <div class="c idx">
      {#if current && playing}<span class="eq"><i></i><i></i><i></i></span>
      {:else}<span class="n" class:acc={current}>{i + 1}</span><span class="pg"><Play size={12} fill="currentColor" /></span>{/if}
    </div>
  {:else if c.id === 'title'}
    <div class="c title">
      {#if !dense}<Cover path={t.coverPath} title={t.title} size={40} radius={5} />{/if}
      <div class="tt">
        <div class="ellip name" class:acc={current}>{t.title}</div>
        {#if artistInTitle && !dense}<div class="ellip sub">{t.artist}</div>{/if}
      </div>
      <button class="fav" class:on={t.favorite} aria-label={t.favorite ? 'Unfavorite' : 'Favorite'} onclick={(e) => { e.stopPropagation(); void toggleFavorite(t) }} ondblclick={(e) => e.stopPropagation()}>
        <Heart size={14} fill={t.favorite ? 'currentColor' : 'none'} />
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
  {:else if c.id === 'format'}<div class="c muted">{t.format.toUpperCase()}</div>
  {:else if c.id === 'duration'}<div class="c muted right tnum">{fmtTime(t.durationMs)}</div>
  {/if}
{/each}

<style>
  .c { min-width: 0; padding-right: 12px; font-size: 13px; }
  .c.right { text-align: right; }
  .tnum { font-variant-numeric: tabular-nums; }
  .idx { display: grid; place-items: center start; color: var(--text-3); font-variant-numeric: tabular-nums; height: 100%; position: relative; }
  .pg { display: none; color: var(--text); }
  :global(.row:hover) .idx .n { display: none; }
  :global(.row:hover) .idx .pg { display: block; }
  .n.acc { color: var(--accent); }
  .title { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .tt { min-width: 0; flex: 1; line-height: 1.3; }
  .name { font-weight: 500; font-size: 13px; }
  .name.acc { color: var(--accent); }
  .sub { font-size: 12px; color: var(--text-2); }
  .fav { opacity: 0; color: var(--text-3); width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; }
  :global(.row:hover) .fav, .fav.on { opacity: 1; }
  .fav.on { color: var(--accent); }
  .fav:hover { color: var(--text); }
  button.link { display: block; max-width: 100%; padding: 0; border: 0; background: none; font: inherit; color: inherit; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  button.link:hover { text-decoration: underline; color: var(--text); }
  .eq { display: inline-flex; gap: 2px; align-items: flex-end; height: 12px; }
  .eq i { width: 2.5px; background: var(--accent); border-radius: 1px; animation: eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: -0.3s; }
  .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq { 0%, 100% { height: 3px; } 50% { height: 12px; } }
</style>
