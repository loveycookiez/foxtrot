<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'crt',
    name: 'CRT',
    description: 'A retro phosphor terminal: scanlines, curved glass, monospace track info and an ASCII spectrum.',
    supportsLyrics: false,
    supportsVisualizer: true,
    defaultVisualizer: true,
    order: 80,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, gradientFor } from '../kit'
  import { spectrum } from '../../stores/spectrum.svelte'

  let { fs }: { fs: FsProps } = $props()

  const COLS = 40
  const ROWS = 7
  const BLOCKS = '▁▂▃▄▅▆▇'

  let art = $state('')
  const title = $derived(fs.track?.title ?? 'NO MEDIA')

  function mmss(ms: number): string {
    const s = Math.max(0, Math.floor(ms / 1000))
    return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`
  }

  const BAR = 36
  const bar = $derived.by(() => {
    const n = Math.min(BAR, Math.max(0, Math.round((fs.progress || 0) * BAR)))
    return '#'.repeat(n) + '.'.repeat(BAR - n)
  })

  // Spectrum feed + ASCII renderer, only while the visualizer toggle is on.
  $effect(() => {
    if (!fs.vizOn) { art = ''; return }
    spectrum.acquire()
    const lv = new Float32Array(COLS)
    let gain = 0.3
    let raf = 0
    let last = 0
    const frame = (t: number) => {
      raf = requestAnimationFrame(frame)
      if (t - last < 42) return
      last = t
      const live = fs.playing && performance.now() - spectrum.lastAt < 500
      let mx = 0
      for (let c = 0; c < COLS; c++) {
        const a = Math.floor((c / COLS) * 64)
        const b = Math.max(a + 1, Math.floor(((c + 1) / COLS) * 64))
        let v = 0
        for (let i = a; i < b; i++) v = Math.max(v, spectrum.target[i])
        if (!live) v = 0
        if (v > mx) mx = v
        lv[c] = v > lv[c] ? v : lv[c] * 0.82
      }
      gain = Math.max(0.25, gain * 0.995, mx)
      const out: string[] = []
      for (let r = 0; r < ROWS; r++) {
        let line = ''
        const base = (ROWS - 1 - r) * 8
        for (let c = 0; c < COLS; c++) {
          const v = Math.min(1, lv[c] / gain) * ROWS * 8 - base
          line += (v >= 8 ? '█' : v >= 0.75 ? BLOCKS[Math.min(6, Math.max(0, Math.round(v) - 1))] : r === ROWS - 1 ? '_' : ' ') + ' '
        }
        out.push(line)
      }
      art = out.join('\n')
    }
    raf = requestAnimationFrame(frame)
    return () => {
      cancelAnimationFrame(raf)
      spectrum.release()
    }
  })
</script>

<div class="crt">
  <div class="screen" class:flicker={!fs.reducedMotion}>
    <div class="content">
      <p class="hd">FOXTROT TERMINAL v1.0 <span class="sp"></span> {fs.playing ? '[ PLAY ]' : '[ HOLD ]'}</p>
      <div class="row">
        <div class="shot" aria-hidden="true">
          {#if fs.coverUrl}
            <img src={fs.coverUrl} alt="" draggable="false" />
          {:else}
            <div class="ph" style:background={gradientFor(title)}></div>
          {/if}
        </div>
        <div class="info">
          {#key fs.track?.id}
            <p class="ln"><span class="k">&gt; TITLE</span> <span class="v type" class:on={!fs.reducedMotion} style:--n={Math.max(1, title.length)}>{title}</span></p>
          {/key}
          <p class="ln"><span class="k">&gt; ARTIST</span> <span class="v">{fs.track?.artist ?? '--'}</span></p>
          <p class="ln"><span class="k">&gt; ALBUM</span> <span class="v">{fs.track?.album ?? '--'}</span></p>
          <p class="ln"><span class="k">&gt; META</span> <span class="v">{[fs.track?.year, fs.track?.format?.toUpperCase(), fs.track?.bitrateKbps ? `${fs.track.bitrateKbps}K` : null].filter(Boolean).join(' / ') || '--'}</span></p>
          <p class="ln time"><span class="k">&gt; TIME</span> <span class="v">[{bar}] {mmss(fs.position)}/{mmss(fs.duration)}</span></p>
          <p class="ln dim"><span class="k">&gt; NEXT</span> <span class="v">{fs.next ? `${fs.next.title} - ${fs.next.artist}` : 'END OF QUEUE'}</span></p>
          <p class="ln prompt">&gt; <i class="cur" class:blink={!fs.reducedMotion}></i></p>
        </div>
      </div>
      {#if fs.vizOn}
        <pre class="spec" aria-hidden="true">{art}</pre>
      {:else}
        <p class="ln dim off">&gt; SPECTRUM OFFLINE (PRESS V)</p>
      {/if}
    </div>
    <div class="lines" aria-hidden="true"></div>
    <div class="roll" class:on={!fs.reducedMotion} aria-hidden="true"></div>
    <div class="glass" aria-hidden="true"></div>
  </div>
  <footer class="bottom"><FsControls variant="minimal" showVolume={false} /></footer>
</div>

<style>
  .crt { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); background: #020503; --ph: #4dff88; --ph-d: #1d8a45; --ph-g: rgb(77 255 136 / 0.45); }
  .screen {
    position: relative; flex: 1; min-height: 0; margin: 0 clamp(8px, 2.4vmin, 36px); overflow: hidden;
    border-radius: 5vmin / 6vmin; background: radial-gradient(ellipse at 50% 45%, #0a2a14 0%, #041109 62%, #010603 100%);
    box-shadow: inset 0 0 9vmin 1vmin rgb(0 0 0 / 0.85), 0 0 5vmin rgb(77 255 136 / 0.12);
    color: var(--ph); font-family: var(--font-mono, 'JetBrains Mono', monospace);
  }
  .screen.flicker { animation: flick 5s steps(1) infinite; }
  .content { position: absolute; inset: 0; padding: clamp(18px, 5vmin, 64px) clamp(22px, 6vmin, 84px); display: flex; flex-direction: column; justify-content: center; gap: clamp(12px, 3vh, 34px); font-size: clamp(11px, min(1.55vw, 2.6vh), 26px); line-height: 1.55; text-shadow: 0 0 6px var(--ph-g), 0 0 18px rgb(77 255 136 / 0.22); }
  .hd { display: flex; border-bottom: 1px dashed var(--ph-d); padding-bottom: 0.5em; letter-spacing: 0.12em; }
  .sp { flex: 1; }
  .row { display: flex; gap: clamp(14px, 3vw, 44px); align-items: flex-start; min-width: 0; }
  .shot { position: relative; flex: none; width: clamp(90px, 18vw, 300px); aspect-ratio: 1; border: 1px solid var(--ph-d); background: #03130a; overflow: hidden; isolation: isolate; box-shadow: 0 0 16px rgb(77 255 136 / 0.18); }
  .shot img, .shot .ph { width: 100%; height: 100%; object-fit: cover; display: block; filter: grayscale(1) contrast(1.5) brightness(0.9); image-rendering: pixelated; }
  .shot::after { content: ''; position: absolute; inset: 0; background: var(--ph); mix-blend-mode: multiply; }
  .info { flex: 1; min-width: 0; }
  .ln { display: flex; gap: 1ch; min-width: 0; white-space: nowrap; }
  .k { flex: none; color: var(--ph-d); filter: brightness(1.35); min-width: 9ch; }
  .v { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .ln:first-child .v { font-weight: 700; }
  .type.on { animation: typing 0.9s steps(var(--n)) both; }
  .time .v { overflow: visible; }
  .dim { opacity: 0.65; }
  .prompt { margin-top: 0.3em; }
  .cur { display: inline-block; width: 0.6em; height: 1.1em; background: var(--ph); vertical-align: text-bottom; box-shadow: 0 0 10px var(--ph); }
  .cur.blink { animation: blink 1.05s steps(1) infinite; }
  .spec { margin: 0; font: inherit; font-size: 0.95em; line-height: 1.02; letter-spacing: 0; white-space: pre; overflow: hidden; color: var(--ph); }
  .off { margin: 0; }

  .lines { position: absolute; inset: 0; pointer-events: none; z-index: 5; background: repeating-linear-gradient(to bottom, rgb(0 0 0 / 0.32) 0 1px, transparent 1px 3px); mix-blend-mode: multiply; }
  .roll { position: absolute; left: 0; right: 0; top: -20%; height: 18%; pointer-events: none; z-index: 5; background: linear-gradient(to bottom, transparent, rgb(120 255 170 / 0.05), transparent); display: none; }
  .roll.on { display: block; animation: roll 9s linear infinite; }
  .glass { position: absolute; inset: 0; pointer-events: none; z-index: 6; border-radius: inherit; background: radial-gradient(ellipse at 50% 50%, transparent 55%, rgb(0 0 0 / 0.55) 100%), linear-gradient(155deg, rgb(255 255 255 / 0.06), transparent 35%); }
  .bottom { padding: 8px var(--gut) clamp(10px, 2vh, 22px); }

  @keyframes typing { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0 0 0 0); } }
  @keyframes blink { 50% { opacity: 0; } }
  @keyframes roll { to { transform: translateY(700%); } }
  @keyframes flick { 0%, 100% { opacity: 1; } 47% { opacity: 0.97; } 48% { opacity: 1; } 71% { opacity: 0.98; } 72% { opacity: 1; } }
</style>
