<script lang="ts">
  import { untrack } from 'svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { lyricsStore as ls } from '../stores/lyrics.svelte'
  import { ui } from '../stores/ui.svelte'
  import { RefreshCw, Pencil, Minus, Plus, Check, X, Mic2, Search } from '@lucide/svelte'
  import Empty from './Empty.svelte'

  /** big: larger type (Now Playing). fs: centred, fullscreen-player styling without the toolbar. */
  let { big = false, fs = false }: { big?: boolean; fs?: boolean } = $props()

  let editing = $state(false)
  let draft = $state('')
  let box: HTMLDivElement | undefined = $state()
  let lastId = -1
  const tid = $derived(p.current?.id ?? null)
  const data = $derived(ls.data)
  const loading = $derived(ls.loading)

  $effect(() => {
    const id = tid
    untrack(() => ls.ensure(id))
    if ((tid ?? -1) !== lastId) { lastId = tid ?? -1; editing = false }
  })

  const lines = $derived(data?.synced ?? null)
  const active = $derived.by(() => {
    if (!lines) return -1
    const t = p.pos - (data?.offsetMs ?? 0)
    let lo = 0, hi = lines.length - 1, ans = -1
    while (lo <= hi) {
      const m = (lo + hi) >> 1
      if (lines[m].timeMs <= t) { ans = m; lo = m + 1 } else hi = m - 1
    }
    return ans
  })

  $effect(() => {
    if (active < 0 || !box) return
    const el = box.querySelector<HTMLElement>(`[data-i="${active}"]`)
    if (el) box.scrollTo({ top: el.offsetTop - box.clientHeight / 2 + el.clientHeight / 2, behavior: 'smooth' })
  })

  function startEdit() {
    draft = data?.synced ? data.synced.map((l) => `[${stamp(l.timeMs)}]${l.text}`).join('\n') : (data?.plain ?? '')
    editing = true
  }
  function stamp(ms: number) {
    const m = Math.floor(ms / 60000), s = (ms % 60000) / 1000
    return `${String(m).padStart(2, '0')}:${s.toFixed(2).padStart(5, '0')}`
  }
  async function save() { if (await ls.save(draft)) editing = false }
  const search = () => (ui.lyricsSearch = true)
</script>

<div class="lv" class:big class:fs>
  {#if !p.current}
    <Empty icon={Mic2} title="Nothing playing" text="Lyrics will appear here when a song is playing." compact />
  {:else if editing}
    <textarea class="input ed" bind:value={draft} placeholder="Paste lyrics. Use [mm:ss.xx] tags for synced lyrics."></textarea>
    <div class="bar">
      <button class="btn sm ghost" onclick={() => (editing = false)}><X size={14} /> Cancel</button>
      <button class="btn sm primary" onclick={save}><Check size={14} /> Save</button>
    </div>
  {:else}
    {#if !fs}
      <div class="bar top">
        <button class="icon-btn sm" onclick={() => ls.load(true)} title="Fetch again" aria-label="Fetch lyrics again"><RefreshCw size={14} class={loading ? 'spin' : ''} /></button>
        <button class="icon-btn sm" onclick={search} title="Search lyrics" aria-label="Search lyrics"><Search size={14} /></button>
        <button class="icon-btn sm" onclick={startEdit} title="Edit lyrics" aria-label="Edit lyrics"><Pencil size={14} /></button>
        {#if lines}
          <span class="sp"></span>
          <button class="icon-btn sm" onclick={() => ls.offset(-250)} title="Lyrics earlier (-250ms)" aria-label="Offset earlier"><Minus size={14} /></button>
          <span class="off dim">{data!.offsetMs >= 0 ? '+' : ''}{(data!.offsetMs / 1000).toFixed(2)}s</span>
          <button class="icon-btn sm" onclick={() => ls.offset(250)} title="Lyrics later (+250ms)" aria-label="Offset later"><Plus size={14} /></button>
        {/if}
      </div>
    {/if}
    <div class="scroll" bind:this={box}>
      {#if loading && !data}
        <div class="skels">{#each Array(8) as _, i}<div class="skel" style:width={50 + ((i * 37) % 45) + '%'} style:height="18px"></div>{/each}</div>
      {:else if data?.instrumental}
        <Empty title="Instrumental" text="This track has no vocals." compact />
      {:else if lines}
        <div class="pad"></div>
        {#each lines as l, i}
          <button class="line" class:active={i === active} class:past={i < active} data-i={i} onclick={() => void p.seek(l.timeMs + (data?.offsetMs ?? 0))}>{l.text || '♪'}</button>
        {/each}
        <div class="pad"></div>
      {:else if data?.plain}
        <pre class="plain">{data.plain}</pre>
      {:else}
        <Empty icon={Mic2} title="No lyrics found" text="Search other sources, or add them yourself." compact>
          <button class="btn sm primary" onclick={search}><Search size={14} /> Search lyrics</button>
          {#if !fs}<button class="btn sm" onclick={startEdit}>Add lyrics</button>{/if}
        </Empty>
      {/if}
    </div>
  {/if}
</div>

<style>
  .lv { display: flex; flex-direction: column; height: 100%; min-height: 0; min-width: 0; }
  .bar { display: flex; align-items: center; gap: 4px; padding: 6px 8px; flex-wrap: wrap; }
  .bar.top { padding: 4px 6px; }
  .sp { flex: 1; }
  .off { font-size: 11.5px; width: 48px; text-align: center; font-variant-numeric: tabular-nums; }
  .scroll { flex: 1; overflow-y: auto; overflow-x: hidden; padding: 0 16px; scroll-behavior: smooth; mask-image: linear-gradient(to bottom, transparent, #000 8%, #000 92%, transparent); }
  .pad { height: 35%; }
  .line { display: block; width: 100%; text-align: left; padding: 6px 0; font-size: 17px; font-weight: 650; color: var(--text-3); line-height: 1.35; transition: color 250ms, transform 250ms var(--ease), opacity 250ms; transform-origin: left; opacity: 0.7; overflow-wrap: anywhere; }
  .line:hover { color: var(--text-2); }
  .line.past { opacity: 0.55; }
  .line.active { color: var(--text); transform: scale(1.04); opacity: 1; text-shadow: 0 0 30px var(--accent-glow); }
  .big .line { font-size: clamp(20px, 2.2vw, 30px); padding: 10px 0; letter-spacing: -0.015em; }
  .big .scroll { padding: 0 8px; }
  .plain { white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; font-size: 15px; line-height: 1.8; color: var(--text-2); padding: 16px 0; user-select: text; }
  .big .plain { font-size: 20px; }
  .ed { flex: 1; resize: none; margin: 8px; width: auto; font-family: var(--font-mono); font-size: 12.5px; }
  .skels { display: flex; flex-direction: column; gap: 16px; padding: 24px 0; }

  /* fullscreen player variant: white-on-dark, centred, big */
  .fs { color: var(--fs-fg, #fff); }
  .fs .scroll { padding: 0 12px; text-align: center; }
  .fs .line { text-align: center; transform-origin: center; font-size: clamp(22px, 2.9vw, 52px); line-height: 1.25; padding: 0.35em 0; color: var(--fs-fg-3, rgb(255 255 255 / 0.5)); font-family: var(--font-display); letter-spacing: -0.02em; opacity: 0.55; }
  .fs .line:hover { color: var(--fs-fg-2, rgb(255 255 255 / 0.85)); }
  .fs .line.past { opacity: 0.4; }
  .fs .line.active { color: var(--fs-fg, #fff); opacity: 1; transform: scale(1.06); text-shadow: 0 0 40px var(--accent-glow); }
  .fs .plain { font-size: clamp(18px, 1.9vw, 30px); color: var(--fs-fg-2, rgb(255 255 255 / 0.85)); text-align: center; }
  .fs :global(.empty) { color: var(--fs-fg-2, rgb(255 255 255 / 0.7)); }
  .fs :global(.empty h3) { color: var(--fs-fg, #fff); }
  @media (prefers-reduced-motion: reduce) { .line { transition: none; } .scroll { scroll-behavior: auto; } }
</style>
