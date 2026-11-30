<script lang="ts">
  import type { Track } from '../api'
  import Cover from './Cover.svelte'
  import { layout, COLUMN_META } from '../stores/layout.svelte'
  import { playerStore } from '../stores/player.svelte'
  import { Selection } from '../stores/selection.svelte'
  import { ui, type MenuItem } from '../stores/ui.svelte'
  import { trackMenu, toggleFavorite, deleteTracks } from '../actions'
  import { nav } from '../stores/router.svelte'
  import { fmtTime, fmtDate } from '../util/format'
  import { Heart, ArrowUp, ArrowDown } from '@lucide/svelte'

  let {
    tracks, context = null, reorderable = false, onmove, onremove, sortable = true, hiddenColumns = [], emptyText = 'No tracks',
  }: {
    tracks: Track[]
    context?: string | null
    reorderable?: boolean
    onmove?: (from: number, to: number) => void
    onremove?: (positions: number[]) => void
    sortable?: boolean
    hiddenColumns?: string[]
    emptyText?: string
  } = $props()

  const sel = new Selection()
  let sortKey = $state<string | null>(null)
  let sortDir = $state<1 | -1>(1)
  let scrollTop = $state(0)
  let viewH = $state(600)
  let scroller: HTMLDivElement | undefined = $state()
  let dropIndex = $state<number | null>(null)

  const dense = $derived(layout.compact)
  const rowH = $derived(dense ? 34 : 48)
  let tw = $state(0)
  const wanted = $derived(layout.d.columns.filter((c) => c.visible && !hiddenColumns.includes(c.id)))
  // Columns that stretch with the available width; the rest keep their configured width.
  const FLEX = new Set(['title', 'artist', 'album', 'genre', 'added'])
  const TITLE_MIN = 150
  // least important first: these disappear when the table gets narrow
  const DROP_ORDER = ['genre', 'format', 'year', 'plays', 'added', 'album', 'artist']
  const minOf = (c: { id: string; width: number }) => (c.id === 'title' ? TITLE_MIN : FLEX.has(c.id) ? COLUMN_META[c.id].min : c.width)
  const cols = $derived.by(() => {
    if (!tw) return wanted
    const avail = tw - 40
    let list = wanted
    for (const id of DROP_ORDER) {
      if (list.reduce((a, c) => a + minOf(c), 0) <= avail) break
      list = list.filter((c) => c.id !== id)
    }
    return list
  })
  const template = $derived(cols.map((c) => (FLEX.has(c.id) ? `minmax(${minOf(c)}px, ${c.width}fr)` : `${c.width}px`)).join(' '))

  const SORTERS: Record<string, (a: Track, b: Track) => number> = {
    title: (a, b) => a.title.localeCompare(b.title),
    artist: (a, b) => a.artist.localeCompare(b.artist),
    album: (a, b) => (a.album ?? '').localeCompare(b.album ?? ''),
    genre: (a, b) => (a.genre ?? '').localeCompare(b.genre ?? ''),
    year: (a, b) => (a.year ?? 0) - (b.year ?? 0),
    plays: (a, b) => a.playCount - b.playCount,
    added: (a, b) => a.addedAt - b.addedAt,
    format: (a, b) => a.format.localeCompare(b.format),
    duration: (a, b) => a.durationMs - b.durationMs,
  }
  const rows = $derived.by(() => {
    if (!sortable || !sortKey || !SORTERS[sortKey]) return tracks
    const f = SORTERS[sortKey]
    const d = sortDir
    return [...tracks].sort((a, b) => f(a, b) * d)
  })
  const order = $derived(rows.map((t) => t.id))
  const start = $derived(Math.max(0, Math.floor(scrollTop / rowH) - 6))
  const end = $derived(Math.min(rows.length, Math.ceil((scrollTop + viewH) / rowH) + 6))
  const visible = $derived(rows.slice(start, end))

  // a changed track list invalidates selection that points to missing ids
  $effect(() => {
    const ids = new Set(tracks.map((t) => t.id))
    if ([...sel.ids].some((i) => !ids.has(i))) sel.set([...sel.ids].filter((i) => ids.has(i)))
  })

  function clickHeader(id: string) {
    if (!sortable || id === 'index') { sortKey = null; return }
    if (sortKey === id) { if (sortDir === 1) sortDir = -1; else sortKey = null } else { sortKey = id; sortDir = 1 }
  }

  function selectedTracks(): Track[] { return rows.filter((t) => sel.has(t.id)) }

  function rowClick(e: MouseEvent, i: number) {
    sel.click(i, order, e)
  }
  function resizeKey(e: KeyboardEvent, id: string, w: number) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
    e.preventDefault()
    e.stopPropagation()
    const min = COLUMN_META[id].min
    layout.setColumn(id, { width: Math.max(min, w + (e.key === 'ArrowRight' ? 8 : -8)) })
  }
  function play(i: number) { void playerStore.playTracks(rows, i, context) }

  function rowMenu(e: MouseEvent, i: number) {
    const t = rows[i]
    if (!sel.has(t.id)) sel.click(i, order, { shiftKey: false, ctrlKey: false, metaKey: false })
    const chosen = selectedTracks()
    ui.openMenu(e, trackMenu(chosen, {
      context, all: rows, index: i,
      removeFromPlaylist: onremove ? () => onremove(positionsOf(chosen)) : undefined,
    }))
  }
  function positionsOf(chosen: Track[]) {
    const orig = new Map(tracks.map((t, i) => [t, i]))
    return chosen.map((t) => orig.get(t) ?? -1).filter((i) => i >= 0).sort((a, b) => a - b)
  }

  function headMenu(e: MouseEvent) {
    const items: MenuItem[] = layout.d.columns.filter((c) => c.id !== 'title').map((c) => ({
      label: COLUMN_META[c.id].label === '#' ? 'Index (#)' : COLUMN_META[c.id].label,
      checked: c.visible,
      action: () => layout.setColumn(c.id, { visible: !c.visible }),
    }))
    ui.openMenu(e, items)
  }

  function scrollIntoView(i: number) {
    if (!scroller) return
    const top = i * rowH
    if (top < scroller.scrollTop + 40) scroller.scrollTop = top - 40
    else if (top + rowH > scroller.scrollTop + viewH) scroller.scrollTop = top + rowH - viewH + 4
  }
  function keydown(e: KeyboardEvent) {
    const cur = sel.anchor >= 0 ? sel.anchor : -1
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      const n = Math.max(0, Math.min(rows.length - 1, cur + (e.key === 'ArrowDown' ? 1 : -1)))
      sel.click(n, order, { shiftKey: e.shiftKey, ctrlKey: false, metaKey: false })
      if (e.shiftKey) sel.anchor = cur >= 0 ? cur : n
      scrollIntoView(n)
    } else if (e.key === 'Enter' && cur >= 0) play(cur)
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') { e.preventDefault(); sel.selectAll(order) }
    else if (e.key === 'Delete' && sel.size) {
      if (onremove) onremove(positionsOf(selectedTracks())); else void deleteTracks(selectedTracks())
    } else if (e.key === 'Escape') sel.clear()
  }

  // ----- row drag (to playlists / queue reorder)
  function dragStart(e: DragEvent, i: number) {
    const t = rows[i]
    if (!sel.has(t.id)) sel.click(i, order, { shiftKey: false, ctrlKey: false, metaKey: false })
    const ids = reorderable && !sortKey ? [t.id] : selectedTracks().map((x) => x.id)
    ui.dragTracks = ids
    e.dataTransfer!.effectAllowed = 'copyMove'
    e.dataTransfer!.setData('application/x-foxtrot-tracks', JSON.stringify(ids))
    e.dataTransfer!.setData('application/x-foxtrot-row', String(i))
    e.dataTransfer!.setData('text/plain', ids.length + ' track(s)')
    const ghost = document.createElement('div')
    ghost.textContent = ids.length === 1 ? t.title : `${ids.length} tracks`
    ghost.style.cssText = 'position:fixed;top:-100px;padding:6px 12px;border-radius:var(--radius-sm);background:var(--menu-bg);color:var(--text);border:1px solid var(--border);font:13px var(--font-ui)'
    document.body.appendChild(ghost)
    e.dataTransfer!.setDragImage(ghost, 10, 10)
    setTimeout(() => ghost.remove())
  }
  function dragOver(e: DragEvent, i: number) {
    if (!reorderable || sortKey || !e.dataTransfer?.types.includes('application/x-foxtrot-row')) return
    e.preventDefault()
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    dropIndex = e.clientY < r.top + r.height / 2 ? i : i + 1
  }
  function drop(e: DragEvent) {
    if (!reorderable || sortKey || dropIndex === null) return
    e.preventDefault()
    const from = Number(e.dataTransfer?.getData('application/x-foxtrot-row'))
    let to = dropIndex
    dropIndex = null
    if (isNaN(from)) return
    if (to > from) to--
    if (to !== from) onmove?.(from, to)
  }

  // ----- header column drag/resize
  function colDragStart(e: DragEvent, id: string) {
    e.dataTransfer!.setData('application/x-foxtrot-col', id)
    e.dataTransfer!.effectAllowed = 'move'
  }
  function colDrop(e: DragEvent, id: string) {
    const from = e.dataTransfer?.getData('application/x-foxtrot-col')
    if (from) { e.preventDefault(); layout.moveColumn(from, id) }
  }
  function resizeStart(e: PointerEvent, id: string, w0: number) {
    e.preventDefault()
    e.stopPropagation()
    const x0 = e.clientX
    const min = COLUMN_META[id].min
    const mv = (ev: PointerEvent) => layout.setColumn(id, { width: Math.max(min, Math.round(w0 + ev.clientX - x0)) })
    const up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up) }
    window.addEventListener('pointermove', mv)
    window.addEventListener('pointerup', up)
  }
</script>

<div class="table">
  <div
    class="scroll"
    bind:this={scroller}
    bind:clientHeight={viewH}
    bind:clientWidth={tw}
    onscroll={(e) => (scrollTop = (e.currentTarget as HTMLElement).scrollTop)}
    onkeydown={keydown}
    role="grid"
    tabindex="0"
    aria-label="Tracks"
    aria-multiselectable="true"
    aria-rowcount={rows.length}
  >
    <div class="inner">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="head" style:grid-template-columns={template} oncontextmenu={headMenu}>
        {#each cols as c (c.id)}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <div
            class="hc"
            class:right={COLUMN_META[c.id].align === 'right'}
            class:active={sortKey === c.id}
            draggable={c.id !== 'index'}
            ondragstart={(e) => colDragStart(e, c.id)}
            ondragover={(e) => e.dataTransfer?.types.includes('application/x-foxtrot-col') && e.preventDefault()}
            ondrop={(e) => colDrop(e, c.id)}
            onclick={() => clickHeader(c.id)}
            onkeydown={(e) => e.key === 'Enter' && clickHeader(c.id)}
            role="columnheader"
            tabindex="0"
          >
            <span class="ellip">{COLUMN_META[c.id].label}</span>
            {#if sortKey === c.id}{#if sortDir === 1}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}{/if}
            <button
              type="button"
              class="rs"
              aria-label="Resize {COLUMN_META[c.id].label} column (arrow keys)"
              onpointerdown={(e) => resizeStart(e, c.id, c.width)}
              onclick={(e) => e.stopPropagation()}
              onkeydown={(e) => resizeKey(e, c.id, c.width)}
              ondragstart={(e) => { e.preventDefault(); e.stopPropagation() }}
              draggable="false"
            ></button>
          </div>
        {/each}
      </div>

      {#if rows.length === 0}
        <div class="none dim">{emptyText}</div>
      {:else}
        <div class="body" style:height={rows.length * rowH + 'px'}>
          {#each visible as t, k (start + k)}
            {@const i = start + k}
            {@const playing = playerStore.current?.id === t.id}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div
              class="row"
              class:sel={sel.has(t.id)}
              class:playing
              class:dropbefore={dropIndex === i}
              class:dropafter={dropIndex === i + 1 && i === rows.length - 1}
              style:top={i * rowH + 'px'}
              style:height={rowH + 'px'}
              style:grid-template-columns={template}
              draggable="true"
              role="row"
              tabindex="-1"
              aria-selected={sel.has(t.id)}
              onclick={(e) => rowClick(e, i)}
              ondblclick={() => play(i)}
              oncontextmenu={(e) => rowMenu(e, i)}
              ondragstart={(e) => dragStart(e, i)}
              ondragover={(e) => dragOver(e, i)}
              ondrop={drop}
              ondragend={() => { dropIndex = null; ui.dragTracks = [] }}
            >
              {#each cols as c (c.id)}
                {#if c.id === 'index'}
                  <div class="c idx dim">
                    {#if playing && playerStore.playing}
                      <span class="eq"><i></i><i></i><i></i></span>
                    {:else if playing}
                      <span style="color:var(--accent)">{i + 1}</span>
                    {:else}{i + 1}{/if}
                  </div>
                {:else if c.id === 'title'}
                  <div class="c title">
                    {#if !dense}<Cover path={t.coverPath} title={t.title} size={36} radius={6} />{/if}
                    <div class="tt">
                      <div class="ellip name" class:acc={playing}>{t.title}</div>
                      {#if !cols.some((x) => x.id === 'artist') && !dense}<div class="ellip sub dim">{t.artist}</div>{/if}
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
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .table { height: 100%; min-height: 0; display: flex; flex-direction: column; }
  .scroll { flex: 1; overflow-y: auto; overflow-x: hidden; outline: none; position: relative; }
  .inner { position: relative; }
  .head {
    position: sticky; top: 0; z-index: 5; display: grid; padding: 0 16px; height: 34px; align-items: center;
    background: var(--bg-2); border-bottom: var(--border-w) solid var(--border); font-size: 11.5px; font-weight: 600; text-transform: uppercase;
    letter-spacing: 0.06em; color: var(--text-3);
  }
  .hc { display: flex; align-items: center; gap: 4px; height: 100%; padding-right: 10px; position: relative; cursor: pointer; min-width: 0; transition: color var(--t); }
  .hc:hover, .hc.active { color: var(--text); }
  .hc.right { justify-content: flex-end; }
  .rs { position: absolute; right: -3px; top: 6px; bottom: 6px; width: 7px; padding: 0; border: 0; border-radius: 0; background: none; cursor: col-resize; z-index: 2; }
  .rs::after { content: ''; position: absolute; left: 3px; top: 0; bottom: 0; width: 1px; background: var(--border); }
  .rs:hover::after, .rs:focus-visible::after { background: var(--accent); width: 2px; }
  .rs:focus-visible { outline: none; }
  button.link { display: block; max-width: 100%; padding: 0; border: 0; background: none; font: inherit; color: inherit; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  button.link:hover { text-decoration: underline; color: var(--text); }
  .body { position: relative; }
  .row {
    position: absolute; left: 0; right: 0; display: grid; align-items: center; padding: 0 16px; border-radius: var(--radius-md);
    margin: 0 4px; transition: background 100ms;
  }
  .row:hover { background: var(--surface); }
  .row.sel { background: var(--accent-soft); }
  .row.playing .name { color: var(--accent); }
  .row.dropbefore::before, .row.dropafter::after { content: ''; position: absolute; left: 8px; right: 8px; height: 2px; background: var(--accent); border-radius: calc(2px * var(--radius-scale)); }
  .row.dropbefore::before { top: -1px; }
  .row.dropafter::after { bottom: -1px; }
  .c { min-width: 0; padding-right: 10px; font-size: 13px; }
  .c.right { text-align: right; }
  .idx { font-variant-numeric: tabular-nums; }
  .tnum { font-variant-numeric: tabular-nums; }
  .title { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .tt { min-width: 0; flex: 1; }
  .name { font-weight: 550; font-size: 13.5px; }
  .sub { font-size: 12px; }
  .fav { opacity: 0; color: var(--text-3); width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; transition: opacity var(--t), color var(--t); }
  .row:hover .fav, .fav.on { opacity: 1; }
  .fav.on { color: var(--accent); }
  .fav:hover { color: var(--text); }
  .fav.on:hover { color: var(--accent); }
  .none { padding: 40px; text-align: center; }
  .eq { display: inline-flex; gap: 2px; align-items: flex-end; height: 14px; }
  .eq i { width: 3px; background: var(--accent); border-radius: calc(2px * var(--radius-scale)); animation: eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: -0.3s; }
  .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq { 0%, 100% { height: 3px; } 50% { height: 14px; } }
</style>
