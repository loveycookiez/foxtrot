<script lang="ts">
  /**
   * Fullscreen player host. Shared chrome (top bar with style switcher, visualizer / lyrics
   * toggles and exit; idle auto-hide of `.fs-ctl`; hidden cursor; thin progress; HUD) around the
   * selected style from src/lib/fullscreen/styles. Keyboard (F/F11/Esc/L/V/T) is in App.svelte.
   */
  import { onMount } from 'svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { layout } from '../stores/layout.svelte'
  import { ui } from '../stores/ui.svelte'
  import { themeManager } from '../themes/manager.svelte'
  import { coverSrc } from '../util/cover'
  import { setFullscreen, fsToggles, fsVizOn, fsStyles, fsStyleOrDefault, fsHud, type FsProps } from '../fullscreen'
  import { setFsHost } from '../fullscreen/kit/context'
  import { getVisualizer, pickableVisualizers } from '../visualizers/registry'
  import { Mic2, AudioLines, Minimize2, LayoutTemplate, Check } from '@lucide/svelte'

  const style = $derived(fsStyleOrDefault(layout.d.fsStyle))
  const Style = $derived(style.component)
  const reducedMotion = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches

  let idle = $state(false)
  let holds = 0
  let timer: ReturnType<typeof setTimeout> | undefined
  let hud = $state('')
  let hudTimer: ReturnType<typeof setTimeout> | undefined

  function wake() {
    idle = false
    clearTimeout(timer)
    timer = setTimeout(() => { if (holds <= 0 && !ui.menu) idle = true }, 3000)
  }
  setFsHost({ hold: (on) => { holds = Math.max(0, holds + (on ? 1 : -1)); if (on) wake() } })

  const vizOn = $derived(fsVizOn())

  const fs: FsProps = {
    get track() { return p.current },
    get next() { return p.s.queueIndex !== null ? (p.s.queue[p.s.queueIndex + 1] ?? null) : null },
    get coverUrl() { return coverSrc(p.current?.coverPath) },
    colors: {
      get accent() { return `rgb(${themeManager.accentRgb})` },
      get accentRgb() { return themeManager.accentRgb },
      get palette() { return themeManager.palette },
    },
    get position() { return p.pos },
    get duration() { return p.duration },
    get progress() { return p.duration ? Math.min(1, p.pos / p.duration) : 0 },
    get playing() { return p.playing },
    get lyricsOn() { return style.supportsLyrics && layout.d.fsLyrics },
    get vizOn() { return vizOn },
    get vizStyle() { return getVisualizer(layout.d.vizStyle) ? layout.d.vizStyle : (pickableVisualizers[0]?.id ?? 'bars') },
    get vizPlacement() { return getVisualizer(layout.d.vizStyle)?.placement ?? 'strip' },
    get controlsVisible() { return !idle },
    get reducedMotion() { return reducedMotion },
    get styleId() { return style.id },
  }

  function styleMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    ui.openMenuAt(r.left, r.bottom + 6, fsStyles.map((s) => ({
      label: s.name, hint: s.description.length > 40 ? undefined : s.description, checked: s.id === style.id,
      action: () => fsToggles.setStyle(s.id),
    })))
  }

  onMount(() => {
    wake()
    const ev = ['mousemove', 'pointerdown', 'keydown', 'wheel', 'touchstart'] as const
    ev.forEach((e) => window.addEventListener(e, wake, { passive: true }))
    const onHud = (t: string) => { hud = t; clearTimeout(hudTimer); hudTimer = setTimeout(() => (hud = ''), 1400) }
    fsHud.listeners.add(onHud)
    return () => { ev.forEach((e) => window.removeEventListener(e, wake)); clearTimeout(timer); clearTimeout(hudTimer); fsHud.listeners.delete(onHud) }
  })
</script>

<div class="fs" class:idle data-fs-style={style.id} role="dialog" aria-label="Fullscreen player" aria-modal="true">
  <div class="layer">
    {#key style.id}<Style {fs} />{/key}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <header class="top fs-ctl" onmouseenter={() => { holds++; wake() }} onmouseleave={() => (holds = Math.max(0, holds - 1))}>
    <span class="brand">Now playing</span>
    <span class="sp"></span>
    <button class="pill" onclick={styleMenu} title="Fullscreen style (T)" aria-label="Fullscreen style: {style.name}" aria-haspopup="menu"><LayoutTemplate size={14} /> {style.name}</button>
    {#if style.supportsVisualizer}
      <button class="fb" class:on={vizOn} onclick={fsToggles.vizOnOff} aria-label="Toggle visualizer" aria-pressed={vizOn} title="Visualizer (V cycles styles)"><AudioLines size={19} /></button>
    {/if}
    {#if style.supportsLyrics}
      <button class="fb" class:on={fs.lyricsOn} onclick={fsToggles.lyrics} aria-label="Toggle lyrics" aria-pressed={fs.lyricsOn} title="Lyrics (L)"><Mic2 size={19} /></button>
    {/if}
    <button class="fb" onclick={() => void setFullscreen(false)} aria-label="Exit fullscreen" title="Exit fullscreen (Esc)"><Minimize2 size={19} /></button>
  </header>

  {#if hud}<div class="hud" role="status"><Check size={14} /> {hud}</div>{/if}

  <div class="thin" aria-hidden="true"><i style:width={fs.progress * 100 + '%'}></i></div>
</div>

<style>
  .fs {
    position: fixed; inset: 0; z-index: 800; color: var(--fs-fg); background: var(--fs-bg); overflow: hidden; animation: fsin 320ms var(--ease) both;
    /* fullscreen-local tokens (styles may override them on their own root) */
    --fs-bg: #060609; --fs-fg: #fff; --fs-fg-2: rgb(255 255 255 / 0.75); --fs-fg-3: rgb(255 255 255 / 0.5);
    --fs-hover: rgb(255 255 255 / 0.14); --fs-chip: rgb(255 255 255 / 0.08); --fs-track: rgb(255 255 255 / 0.2);
    --fs-play-bg: #fff; --fs-play-fg: #0a0a10; --fs-top: 66px; --gut: clamp(16px, 4vw, 72px);
  }
  .fs.idle { cursor: none; }
  @keyframes fsin { from { opacity: 0; transform: scale(1.02); } }
  .layer { position: absolute; inset: 0; }

  /* chrome: anything with .fs-ctl fades out while idle */
  .fs :global(.fs-ctl) { transition: opacity 400ms, transform 400ms var(--ease); }
  .fs.idle :global(.fs-ctl) { opacity: 0; pointer-events: none; }
  .fs.idle .top { transform: translateY(-10px); }

  .top { position: absolute; left: 0; right: 0; top: 0; z-index: 5; display: flex; align-items: center; gap: 8px; padding: 14px var(--gut) 0; flex-wrap: wrap; }
  .brand { font-size: 12px; text-transform: uppercase; letter-spacing: 0.14em; font-weight: 700; color: var(--fs-fg-3); }
  .sp { flex: 1; }
  .pill { display: inline-flex; align-items: center; gap: 6px; height: 38px; padding: 0 14px; border-radius: 999px; font-size: 12.5px; font-weight: 600; color: var(--fs-fg); background: var(--fs-chip); backdrop-filter: blur(12px); transition: background var(--t); }
  .pill:hover { background: var(--fs-hover); }
  .fb { display: inline-grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; color: var(--fs-fg-2); background: var(--fs-chip); backdrop-filter: blur(12px); transition: background var(--t), color var(--t), transform var(--t); }
  .fb:hover { background: var(--fs-hover); color: var(--fs-fg); }
  .fb:active { transform: scale(0.92); }
  .fb.on { color: var(--accent); background: var(--accent-soft); }

  .hud { position: absolute; left: 50%; top: 18%; transform: translateX(-50%); z-index: 6; display: inline-flex; align-items: center; gap: 8px; padding: 9px 16px; border-radius: 999px; background: rgb(0 0 0 / 0.5); backdrop-filter: blur(16px); color: #fff; font-weight: 650; font-size: 14px; pointer-events: none; animation: hud 1400ms var(--ease) both; }
  @keyframes hud { 0% { opacity: 0; transform: translate(-50%, 6px); } 12%, 75% { opacity: 1; transform: translate(-50%, 0); } 100% { opacity: 0; } }

  /* thin always-visible progress when the controls have faded out */
  .thin { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; z-index: 5; background: rgb(255 255 255 / 0.08); opacity: 0; transition: opacity 400ms; pointer-events: none; }
  .thin i { display: block; height: 100%; background: var(--accent); }
  .idle .thin { opacity: 1; }
  @media (max-height: 640px) { .top { padding-top: 8px; } }
  @media (prefers-reduced-motion: reduce) { .fs { animation: none; } }
</style>
