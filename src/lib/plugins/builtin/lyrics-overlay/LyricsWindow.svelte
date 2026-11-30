<script lang="ts">
  import { onMount } from 'svelte'
  import { Lock, X, Music2 } from '@lucide/svelte'
  import type { PluginApi } from '../../types'
  import { createLyricsTracker, prefersReducedMotion } from '../shared/lyrics.svelte'

  let { api, settings }: { api: PluginApi; settings: Readonly<Record<string, unknown>> } = $props()

  // svelte-ignore state_referenced_locally
  const lyr = createLyricsTracker(api)
  const reduced = prefersReducedMotion()

  // Values pushed by the main window win over the (possibly stale) initial settings.
  let live = $state<Record<string, unknown>>({})
  let through = $state(false)
  const cfg = $derived({ ...settings, ...live } as Record<string, unknown>)
  const fs = $derived(Math.min(72, Math.max(12, Number(cfg.fontSize) || 34)))
  const bg = $derived(Math.min(100, Math.max(0, Number.isFinite(Number(cfg.opacity)) ? Number(cfg.opacity) : 45)) / 100)
  const align = $derived(String(cfg.align ?? 'center'))
  const color = $derived(String(cfg.color || '#ffffff'))
  const showNext = $derived(cfg.showNext !== false)

  onMount(() => {
    const offs = [
      api.onBroadcast('settings', (v) => { if (v && typeof v === 'object') live = v as Record<string, unknown> }),
      api.onBroadcast('state', (v) => { if (v && typeof v === 'object') through = !!(v as { clickThrough?: boolean }).clickThrough }),
    ]
    api.broadcast('hello', null)
    return () => offs.forEach((o) => o())
  })

  function lock() {
    through = true
    api.broadcast('set-click-through', true)
  }
  async function closeMe() {
    api.broadcast('closed', null)
    try { await api.window.close() } catch { window.close() }
  }

  const track = $derived(api.player.current)
</script>

<div class="wrap" data-tauri-drag-region style:--fs="{fs}px" style:--bgc="rgb(8 8 14 / {bg})" style:--fg={color} style:text-align={align}>
  <div class="ctl" class:hide={through}>
    <button onclick={lock} aria-label="Make click-through" title="Click-through (toggle back with the shortcut or the command palette)"><Lock size={14} /></button>
    <button onclick={closeMe} aria-label="Close overlay"><X size={14} /></button>
  </div>

  {#if !track}
    <p class="idle"><Music2 size={fs * 0.6} /> Nothing playing</p>
  {:else if lyr.has}
    {#key lyr.index}
      <p class="cur" class:still={reduced}>{lyr.current || '♪'}</p>
    {/key}
    {#if showNext && lyr.next}<p class="nxt">{lyr.next}</p>{/if}
  {:else}
    <p class="idle">{lyr.loading ? 'Loading lyrics…' : `${track.title} · ${track.artist}`}</p>
    {#if !lyr.loading}<p class="nxt">No synced lyrics</p>{/if}
  {/if}
</div>

<style>
  :global(html.overlay-window body) { overflow: hidden; }
  .wrap {
    position: relative; box-sizing: border-box; height: 100vh; padding: 10px 22px;
    display: flex; flex-direction: column; justify-content: center; gap: 6px;
    background: var(--bgc); border-radius: 18px; color: var(--fg); overflow: hidden;
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.6), 0 2px 14px rgb(0 0 0 / 0.45);
    user-select: none; font-family: var(--font-display, var(--font-ui));
  }
  p { margin: 0; pointer-events: none; }
  .cur {
    font-size: var(--fs); font-weight: 700; line-height: 1.15; letter-spacing: -0.01em; text-wrap: balance;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
    animation: rise 320ms cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  .cur.still { animation: none; }
  .nxt { font-size: calc(var(--fs) * 0.5); font-weight: 500; opacity: 0.55; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .idle { font-size: calc(var(--fs) * 0.6); opacity: 0.7; display: flex; align-items: center; gap: 10px; justify-content: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ctl { position: absolute; top: 6px; right: 8px; display: flex; gap: 4px; opacity: 0; transition: opacity 160ms; }
  .wrap:hover .ctl { opacity: 1; }
  .ctl.hide { display: none; }
  .ctl button { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; background: rgb(255 255 255 / 0.16); color: #fff; border: 0; cursor: pointer; text-shadow: none; }
  .ctl button:hover { background: rgb(255 255 255 / 0.3); }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .cur { animation: none; } }
</style>
