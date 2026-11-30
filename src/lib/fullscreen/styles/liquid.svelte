<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'liquid',
    name: 'Liquid',
    description: 'The cover melts into a slow flowing gradient, with a glassy info card and optional lyrics card.',
    supportsLyrics: true,
    supportsVisualizer: true,
    defaultVisualizer: false,
    order: 70,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, Visualizer, Cover } from '../kit'
  import { Music } from '@lucide/svelte'

  let { fs }: { fs: FsProps } = $props()

  let cv = $state<HTMLCanvasElement>()
  const W = 192, H = 108

  // Colours as [r,g,b] for the blobs, taken from the palette (falls back to the accent triplet)
  const cols = $derived.by(() => {
    const src = fs.colors.palette.length ? [...fs.colors.palette] : []
    const out: string[] = src.slice(0, 4)
    const a = `rgb(${fs.colors.accentRgb.split(/\s+/).join(',')})`
    while (out.length < 4) out.push(out.length === 0 ? a : out[out.length - 1])
    return out
  })

  // Load the cover as an image for the warped slices
  let img = $state.raw<HTMLImageElement | null>(null)
  let imgReady = $state(false)
  let morphStart = performance.now()
  $effect(() => {
    const url = fs.coverUrl
    imgReady = false
    img = null
    morphStart = performance.now()
    if (!url) return
    const im = new Image()
    im.onload = () => { if (im.naturalWidth > 0 && im.naturalHeight > 0) { img = im; imgReady = true } }
    im.src = url
    return () => { im.onload = null; im.src = "" }
  })

  $effect(() => {
    const c = cv
    if (!c) return
    const g = c.getContext('2d')
    if (!g) return
    c.width = W; c.height = H
    const still = fs.reducedMotion
    const ready = imgReady, pic = img
    let raf = 0, last = 0, t = 0, lastWall = performance.now()
    const SL = 36 // strips
    const draw = (morph: number) => {
      g.globalCompositeOperation = 'source-over'
      g.globalAlpha = 1
      g.fillStyle = '#05050a'
      g.fillRect(0, 0, W, H)
      // cover, sliced and wobbled; amplitude grows with `morph` (0 = intact cover)
      if (ready && pic) {
        const iw = pic.naturalWidth, ih = pic.naturalHeight
        const s = Math.max(W / iw, H / ih) * 1.25
        const dw = iw * s, dh = ih * s
        const sh = ih / SL, dsh = dh / SL
        for (let i = 0; i < SL; i++) {
          const y = i / SL
          const off = (Math.sin(t * 0.5 + y * 6.0) * 10 + Math.sin(t * 0.31 + y * 11.0 + 1.7) * 6) * morph
          const sc = 1 + Math.sin(t * 0.2 + y * 3) * 0.04 * morph
          const w2 = dw * sc
          g.drawImage(pic, 0, i * sh, iw, sh + 1, (W - w2) / 2 + off, (H - dh) / 2 + i * dsh, w2, dsh + 1)
        }
      }
      // flowing colour blobs
      g.globalCompositeOperation = ready ? 'soft-light' : 'lighter'
      for (let i = 0; i < 4; i++) {
        const a = t * (0.11 + i * 0.045) + i * 1.9
        const x = W * (0.5 + 0.42 * Math.sin(a * 1.1 + i)) * 1
        const y = H * (0.5 + 0.42 * Math.cos(a * 0.9 + i * 2.3))
        const r = Math.max(W, H) * (0.45 + 0.12 * Math.sin(a * 1.7))
        const gr = g.createRadialGradient(x, y, 0, x, y, r)
        gr.addColorStop(0, cols[i])
        gr.addColorStop(1, 'transparent')
        g.globalAlpha = ready ? 0.9 : 0.55
        g.fillStyle = gr
        g.fillRect(0, 0, W, H)
      }
      g.globalAlpha = 1
      g.globalCompositeOperation = 'source-over'
    }
    if (still) { draw(0.6); return }
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop)
      if (now - last < 33) return // ~30 fps is plenty for a slow, blurred field
      last = now
      const dt = Math.min(0.1, (now - lastWall) / 1000)
      lastWall = now
      t += dt * (fs.playing ? 1 : 0.3)
      const morph = Math.min(1, (now - morphStart) / 7000)
      draw(morph * morph * (3 - 2 * morph))
    }
    raf = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(raf)
  })

  const strip = $derived(fs.vizOn && fs.vizPlacement !== 'ring')
</script>

<div class="lq" class:lyr={fs.lyricsOn}>
  <div class="bd" aria-hidden="true">
    <canvas bind:this={cv}></canvas>
    <div class="veil"></div>
  </div>

  {#if strip}
    <div class="vizstrip" class:backdrop={fs.vizPlacement === 'backdrop'}><Visualizer style={fs.vizStyle} /></div>
  {/if}

  <main class="stage">
    {#if fs.track}
      <section class="card info">
        <div class="art">
          {#if fs.vizOn && fs.vizPlacement === 'ring'}<div class="rv"><Visualizer style={fs.vizStyle} /></div>{/if}
          <div class="art-in"><Cover path={fs.track.coverPath} title={fs.track.title} fill radius={18} round={fs.vizOn && fs.vizPlacement === 'ring'} /></div>
        </div>
        <div class="meta">
          <h1 class="title">{fs.track.title}</h1>
          <p class="artist">{fs.track.artist}</p>
          {#if fs.track.album}<p class="album">{fs.track.album}</p>{/if}
        </div>
      </section>
      {#if fs.lyricsOn}
        <section class="card lcard"><FsLyrics /></section>
      {/if}
    {:else}
      <div class="nothing"><Music size={56} strokeWidth={1.3} /><p>Nothing is playing</p></div>
    {/if}
  </main>

  <footer class="bottom"><FsControls variant="full" /></footer>
</div>

<style>
  .lq { position: absolute; inset: 0; display: flex; flex-direction: column; padding-top: var(--fs-top); background: #05050a; }

  .bd { position: absolute; inset: 0; overflow: hidden; z-index: 0; }
  .bd canvas { position: absolute; inset: -6%; width: 112%; height: 112%; filter: blur(26px) saturate(1.45) contrast(1.05); image-rendering: auto; }
  .veil { position: absolute; inset: 0; background: linear-gradient(to top, rgb(0 0 0 / 0.55), transparent 55%), radial-gradient(ellipse at 50% 40%, transparent 50%, rgb(0 0 0 / 0.4)); }

  .vizstrip { position: absolute; left: 0; right: 0; bottom: 0; height: 26vh; z-index: 1; opacity: 0.7; pointer-events: none; mask-image: linear-gradient(to top, #000 55%, transparent); }
  .vizstrip.backdrop { top: 0; height: auto; opacity: 0.45; mask-image: none; }

  .stage { flex: 1; min-height: 0; min-width: 0; position: relative; z-index: 2; display: flex; align-items: flex-end; gap: clamp(16px, 3vw, 48px); padding: 0 var(--gut) clamp(10px, 2vh, 24px); }
  .card { background: rgb(255 255 255 / 0.1); border: 1px solid rgb(255 255 255 / 0.2); box-shadow: 0 24px 80px rgb(0 0 0 / 0.35), inset 0 1px 0 rgb(255 255 255 / 0.25); backdrop-filter: blur(28px) saturate(1.6); -webkit-backdrop-filter: blur(28px) saturate(1.6); border-radius: 28px; }
  .info { display: flex; align-items: center; gap: clamp(14px, 2vw, 28px); padding: clamp(14px, 2vw, 26px); max-width: min(720px, 60%); min-width: 0; }
  .lyr .info { max-width: min(560px, 44%); }
  .art { position: relative; flex: none; width: clamp(88px, 16vh, 220px); aspect-ratio: 1; }
  .art-in { position: relative; z-index: 1; width: 100%; filter: drop-shadow(0 12px 30px rgb(0 0 0 / 0.4)); }
  .rv { position: absolute; inset: -30%; z-index: 0; }
  .meta { min-width: 0; }
  .title { font-family: var(--font-display); font-size: clamp(20px, 2.8vw, 44px); line-height: 1.1; letter-spacing: -0.02em; font-weight: 750; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .artist { font-size: clamp(14px, 1.6vw, 24px); color: var(--fs-fg-2); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .album { font-size: clamp(12px, 1.1vw, 16px); color: var(--fs-fg-3); margin-top: 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .lcard { flex: 1; min-width: 0; align-self: stretch; margin-top: clamp(0px, 1vh, 12px); overflow: hidden; padding: 0 clamp(8px, 1.4vw, 24px); }
  .nothing { margin: auto; display: grid; place-items: center; gap: 12px; color: var(--fs-fg-3); }

  .bottom { position: relative; z-index: 3; padding: 0 var(--gut) clamp(14px, 3vh, 32px); }
</style>
