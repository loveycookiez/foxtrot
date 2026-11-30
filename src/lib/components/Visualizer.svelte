<script lang="ts">
  /**
   * Visualizer host. Owns the canvas (DPR), the rAF loop (paused when hidden or idle), the
   * refcounted backend spectrum feed, smoothing, adaptive gain, peaks, beat detection and theme
   * colours, then hands a ready VizFrame to the selected preset (src/lib/visualizers/presets).
   */
  import { onMount } from 'svelte'
  import { spectrum, BANDS } from '../stores/spectrum.svelte'
  import { playerStore as p } from '../stores/player.svelte'
  import { appVisibility } from '../stores/appVisibility.svelte'
  import { themeManager } from '../themes/manager.svelte'
  import { getVisualizer, visualizerOrDefault, type VizFrame, type VizInstance, type VisualizerPreset, type RGB } from '../visualizers/registry'
  import { parseRgb, shiftHue } from '../visualizers/util'

  let { style = 'bars', mini = false, label = 'Audio visualizer', fps = 0 }:
    { style?: string; mini?: boolean; label?: string; /** Frame-rate cap (0 = every frame; the mini bars default to 30). */ fps?: number } = $props()

  let wrap: HTMLDivElement | undefined = $state()
  let canvas: HTMLCanvasElement | undefined = $state()
  let W = 0
  let H = 0
  let dpr = 1
  let raf = 0
  let visible = true
  let last = 0
  let t0 = 0
  let runPeak = 0.15
  let bassAvg = 0
  let lastBeat = 0
  let drewQuiet = false

  const reduced = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches

  // ---- reusable frame (never reallocated)
  const frame: VizFrame = {
    bands: new Float32Array(BANDS), peaks: new Float32Array(BANDS), bass: 0, mid: 0, treble: 0, energy: 0,
    beat: false, beatPulse: 0, time: 0, dt: 16, playing: false, mini: false, reducedMotion: reduced, dpr: 1,
    colors: {
      accent: 'rgb(242 106 40)', accent2: 'rgb(255 70 120)', bg: '#09090d', text: '#f3f3f8', palette: [],
      accentRgb: [242, 106, 40], accent2Rgb: [255, 70, 120], paletteRgb: [], version: 0,
    },
  }
  const peakV = new Float32Array(BANDS)

  // ---- colours (re-read from CSS ~2.5x per second; cheap)
  let colAt = 0
  let colKey = ''
  function readColors(now: number) {
    if (now - colAt < 400 && colAt) return
    colAt = now
    const cs = getComputedStyle(document.documentElement)
    const acc = parseRgb(cs.getPropertyValue('--accent-rgb')) ?? [242, 106, 40]
    const bg = cs.getPropertyValue('--bg').trim() || '#09090d'
    const text = cs.getPropertyValue('--text').trim() || '#f3f3f8'
    const pal = themeManager.palette
    const key = acc.join(',') + bg + text + pal.join('|')
    if (key === colKey) return
    colKey = key
    const palRgb: RGB[] = pal.map((c) => parseRgb(c)).filter((x): x is [number, number, number] => !!x)
    const acc2: RGB = palRgb.find((c) => Math.abs(c[0] - acc[0]) + Math.abs(c[1] - acc[1]) + Math.abs(c[2] - acc[2]) > 90) ?? shiftHue(acc, 40)
    const fullPal: RGB[] = palRgb.length >= 3 ? palRgb : [acc, acc2, shiftHue(acc, -35), shiftHue(acc, 80), shiftHue(acc, 160)]
    const c = frame.colors
    c.accentRgb = acc
    c.accent2Rgb = acc2
    c.accent = `rgb(${acc[0]} ${acc[1]} ${acc[2]})`
    c.accent2 = `rgb(${acc2[0]} ${acc2[1]} ${acc2[2]})`
    c.bg = bg
    c.text = text
    c.paletteRgb = fullPal
    c.palette = fullPal.map((x) => `rgb(${x[0]} ${x[1]} ${x[2]})`)
    c.version++
  }

  // ---- preset instance
  let preset: VisualizerPreset | null = null
  let inst: VizInstance | null = null
  let failed = new Set<string>()

  function wanted(): VisualizerPreset {
    const id = mini ? (style && style !== 'bars' && getVisualizer(style) ? style : 'mini') : style
    const v = getVisualizer(id)
    return v && !failed.has(v.id) ? v : visualizerOrDefault(failed.has('bars') ? null : 'bars')
  }

  function mount() {
    unmountPreset()
    if (!canvas || !wrap) return
    preset = wanted()
    try {
      inst = preset.create({ canvas, container: wrap, mini, reducedMotion: reduced })
      if (inst.canvas) {
        inst.canvas.classList.add('own')
        wrap.appendChild(inst.canvas)
        canvas.style.visibility = 'hidden'
      }
      sizeOwn()
      inst.resize?.(W, H, dpr)
    } catch (e) {
      fail(e)
    }
  }
  function unmountPreset() {
    if (inst) {
      try { inst.destroy?.() } catch (e) { console.warn('[visualizer] destroy failed', e) }
      inst.canvas?.remove()
    }
    if (canvas) canvas.style.visibility = ''
    inst = null
  }
  function fail(e: unknown) {
    console.error(`[visualizer] preset "${preset?.id}" failed, falling back`, e)
    if (preset) failed.add(preset.id)
    if (failed.has('bars') && preset?.id === 'bars') { unmountPreset(); preset = null; return }
    mount()
  }
  function sizeOwn() {
    if (!inst?.canvas) return
    inst.canvas.width = Math.round(W * dpr)
    inst.canvas.height = Math.round(H * dpr)
  }

  function resize() {
    if (!canvas) return
    const r = canvas.getBoundingClientRect()
    dpr = Math.min(3, window.devicePixelRatio || 1)
    W = Math.max(1, Math.round(r.width))
    H = Math.max(1, Math.round(r.height))
    canvas.width = Math.round(W * dpr)
    canvas.height = Math.round(H * dpr)
    frame.dpr = dpr
    sizeOwn()
    try { inst?.resize?.(W, H, dpr) } catch (e) { fail(e) }
  }

  function step(now: number) {
    raf = 0
    if (!canvas || document.hidden || !visible || !appVisibility.visible) return
    const cap = fps || (mini ? 30 : 0)
    if (cap && last && now - last < 1000 / cap - 3) { raf = requestAnimationFrame(step); return }
    const dt = Math.min(64, now - (last || now)) || 16
    last = now
    if (!t0) t0 = now
    readColors(now)

    const live = p.playing && now - spectrum.lastAt < 500
    const aUp = 1 - Math.exp(-dt / 38)
    const aDn = 1 - Math.exp(-dt / 140)
    // adaptive gain: slowly decaying running peak so quiet and loud masters both fill the view
    let fp = 0
    for (let i = 0; i < BANDS; i++) if (spectrum.target[i] > fp) fp = spectrum.target[i]
    runPeak = Math.max(fp, runPeak * Math.exp(-dt / 4000), 0.15)
    const d = frame.bands
    const pk = frame.peaks
    let energy = 0, bass = 0, mid = 0, treble = 0
    for (let i = 0; i < BANDS; i++) {
      const t = live ? Math.min(1, spectrum.target[i] / runPeak) : 0
      d[i] += (t - d[i]) * (t > d[i] ? aUp : aDn)
      if (d[i] >= pk[i]) { pk[i] = d[i]; peakV[i] = 0 }
      else { peakV[i] += dt * 0.0000028; pk[i] = Math.max(d[i], pk[i] - peakV[i] * dt) }
      energy += d[i]
      if (i < 6) bass += d[i]
      else if (i < 30) mid += d[i]
      else treble += d[i]
    }
    frame.energy = energy / BANDS
    frame.bass = bass / 6
    frame.mid = mid / 24
    frame.treble = treble / (BANDS - 30)
    // onset detection on the bass: jump well above its ~1 s moving average, at most ~5 per second
    bassAvg += (frame.bass - bassAvg) * (1 - Math.exp(-dt / 1000))
    frame.beat = live && frame.bass > bassAvg * 1.3 + 0.06 && now - lastBeat > 200
    if (frame.beat) lastBeat = now
    frame.beatPulse = Math.max(0, 1 - (now - lastBeat) / 300)
    frame.time = (now - t0) / 1000
    frame.dt = dt
    frame.playing = live
    frame.mini = mini

    // mini bars: nothing to redraw while silent and fully decayed (frame data unchanged)
    const quiet = mini && !live && energy < 0.002
    if (quiet && drewQuiet) { if (p.playing) raf = requestAnimationFrame(step); return }
    drewQuiet = quiet
    const g = canvas.getContext('2d')
    if (g && inst && preset) {
      g.setTransform(dpr, 0, 0, dpr, 0, 0)
      if (preset.autoClear !== false) g.clearRect(0, 0, W, H)
      try { inst.render(frame, g, W, H) } catch (e) { fail(e) }
    }
    // keep animating while there is motion, or while playing (frames may resume any moment)
    if (energy > 0.01 || p.playing) raf = requestAnimationFrame(step)
  }
  function kick() { if (!raf && visible && !document.hidden && appVisibility.visible) { last = 0; raf = requestAnimationFrame(step) } }

  // wake the loop when playback starts
  $effect(() => { if (p.playing) kick() })
  // (re)create the preset when the style changes
  $effect(() => {
    void style; void mini
    if (!canvas) return
    failed = new Set()
    mount()
    kick()
  })

  onMount(() => {
    // hold the backend spectrum feed only while the window is actually visible (minimised: analysis off)
    let held = false
    const hold = (on: boolean) => { if (on === held) return; held = on; if (on) spectrum.acquire(); else spectrum.release() }
    hold(appVisibility.visible)
    resize()
    const ro = new ResizeObserver(() => { resize(); kick() })
    ro.observe(canvas!)
    const io = new IntersectionObserver((e) => { visible = e[e.length - 1].isIntersecting; if (visible) kick() })
    io.observe(canvas!)
    const unsub = appVisibility.subscribe((v) => { hold(v); if (v) kick() })
    kick()
    return () => {
      hold(false)
      cancelAnimationFrame(raf)
      raf = 0
      unmountPreset()
      ro.disconnect(); io.disconnect()
      unsub()
    }
  })
</script>

<div class="viz" bind:this={wrap}><canvas bind:this={canvas} aria-label={label}></canvas></div>

<style>
  .viz { position: relative; width: 100%; height: 100%; pointer-events: none; }
  canvas, .viz :global(canvas.own) { display: block; position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
</style>
