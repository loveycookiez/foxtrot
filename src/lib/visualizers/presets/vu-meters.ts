import { defineVisualizer } from '../types'
import { roundRect, alphaCache, parseRgb } from '../util'

/**
 * VU meters: a pair of analog needle meters (low and high half of the spectrum) with real
 * spring-damper ballistics, a backlit face tinted by the theme, a hot zone in the companion
 * colour and a peak LED that lights and fades. Needles rest at zero when paused.
 */

const TAU = Math.PI * 2
const A0 = (-50 * Math.PI) / 180
const A1 = (50 * Math.PI) / 180
const LABELS = ['-20', '-10', '-6', '-3', '0', '+3']
const NAMES = ['LOW', 'HIGH']

export default defineVisualizer({
  id: 'vu-meters',
  name: 'VU meters',
  description: 'A pair of analog needle meters with ballistics and peak LEDs.',
  placement: 'strip',
  order: 43,
  create() {
    const pos = new Float32Array(2)
    const vel = new Float32Array(2)
    const led = new Float32Array(2)
    const tgt = new Float32Array(2)
    const face = alphaCache()
    const ink = alphaCache()
    const hot = alphaCache()
    const lamp = alphaCache()
    const shade = alphaCache()
    let textRgb: [number, number, number] = [240, 240, 240]
    let bgRgb: [number, number, number] = [20, 20, 20]
    let grad: CanvasGradient | null = null
    let gv = -1
    let gy = -1
    let gh = -1
    let fontSize = -1
    let fontStr = ''
    let smallStr = ''

    return {
      render(f, g, W, H) {
        const gap = Math.max(6, W * 0.025)
        let mh = H - 4
        let mw = (W - gap * 3) / 2
        if (mw > mh * 2.1) mw = mh * 2.1
        if (mw < 20 || mh < 16) return
        const x0 = (W - (mw * 2 + gap)) / 2
        mh = Math.min(mh, mw * 1.2)
        const y0 = (H - mh) / 2
        if (f.colors.version !== gv || y0 !== gy || mh !== gh) {
          gv = f.colors.version
          gy = y0
          gh = mh
          textRgb = parseRgb(f.colors.text) ?? textRgb
          bgRgb = parseRgb(f.colors.bg) ?? bgRgb
          grad = g.createLinearGradient(0, y0, 0, y0 + mh)
          grad.addColorStop(0, face(f.colors.accentRgb, 0.22))
          grad.addColorStop(1, face(f.colors.accentRgb, 0.06))
        }
        const fs = Math.max(7, Math.round(mh * 0.085))
        if (fs !== fontSize) {
          fontSize = fs
          fontStr = `600 ${fs}px ui-monospace, Consolas, monospace`
          smallStr = `700 ${Math.max(7, Math.round(fs * 1.05))}px ui-monospace, Consolas, monospace`
        }

        // levels: left = lows, right = highs (one spectrum, so the pair shows its two halves)
        if (f.playing) {
          tgt[0] = Math.min(1.05, Math.pow(f.bass * 0.75 + f.mid * 0.55, 0.85) * 1.1)
          tgt[1] = Math.min(1.05, Math.pow(f.mid * 0.35 + f.treble * 1.5, 0.85) * 1.1)
        } else {
          tgt[0] = 0
          tgt[1] = 0
        }
        const dt = Math.min(0.05, f.dt / 1000)
        const detail = !f.mini && mh > 60
        const R = Math.min(mw * 0.56, mh * 0.82)
        for (let m = 0; m < 2; m++) {
          // needle ballistics: under-damped spring, so it overshoots a touch like real iron
          vel[m] += ((tgt[m] - pos[m]) * 95 - vel[m] * 11) * dt
          pos[m] += vel[m] * dt
          if (pos[m] < -0.03) { pos[m] = -0.03; vel[m] = 0 }
          if (pos[m] > 1.06) { pos[m] = 1.06; vel[m] = 0 }
          led[m] = pos[m] > 0.86 ? 1 : Math.max(0, led[m] - f.dt / 450)

          const mx = x0 + m * (mw + gap)
          const cx = mx + mw / 2
          const cy = y0 + mh * 0.93
          const rr = Math.min(12, mh * 0.12)

          // housing + backlit face
          roundRect(g, mx, y0, mw, mh, rr)
          g.fillStyle = face(bgRgb, 0.55)
          g.fill()
          roundRect(g, mx + 2, y0 + 2, mw - 4, mh - 4, Math.max(2, rr - 2))
          g.fillStyle = grad!
          g.fill()
          g.lineWidth = 1.5
          g.strokeStyle = ink(textRgb, 0.28)
          g.stroke()

          // clip the scale/needle to the face
          g.save()
          g.beginPath()
          g.rect(mx + 3, y0 + 3, mw - 6, mh - 6)
          g.clip()

          // scale arcs
          const ra = R * 0.9
          g.lineWidth = Math.max(1, mh * 0.012)
          g.strokeStyle = ink(textRgb, 0.55)
          g.beginPath()
          g.arc(cx, cy, ra, A0 - Math.PI / 2, A0 + (A1 - A0) * 0.8 - Math.PI / 2)
          g.stroke()
          g.lineWidth = Math.max(2, mh * 0.04)
          g.strokeStyle = hot(f.colors.accent2Rgb, 0.9)
          g.beginPath()
          g.arc(cx, cy, ra, A0 + (A1 - A0) * 0.8 - Math.PI / 2, A1 - Math.PI / 2)
          g.stroke()

          // ticks: minor every 5%, major every 20%
          g.lineWidth = 1
          g.strokeStyle = ink(textRgb, 0.55)
          g.beginPath()
          for (let i = 0; i <= 20; i++) {
            if (i % 4 === 0 || i >= 16) continue
            const a = A0 + (A1 - A0) * (i / 20)
            const s = Math.sin(a), c = -Math.cos(a)
            g.moveTo(cx + s * ra * 0.9, cy + c * ra * 0.9)
            g.lineTo(cx + s * ra, cy + c * ra)
          }
          g.stroke()
          g.lineWidth = 1.5
          g.beginPath()
          for (let i = 0; i <= 16; i += 4) {
            const a = A0 + (A1 - A0) * (i / 20)
            const s = Math.sin(a), c = -Math.cos(a)
            g.moveTo(cx + s * ra * 0.82, cy + c * ra * 0.82)
            g.lineTo(cx + s * ra, cy + c * ra)
          }
          g.stroke()
          g.strokeStyle = hot(f.colors.accent2Rgb, 0.95)
          g.beginPath()
          for (let i = 16; i <= 20; i++) {
            const a = A0 + (A1 - A0) * (i / 20)
            const s = Math.sin(a), c = -Math.cos(a)
            g.moveTo(cx + s * ra * (i % 4 === 0 ? 0.82 : 0.9), cy + c * ra * (i % 4 === 0 ? 0.82 : 0.9))
            g.lineTo(cx + s * ra, cy + c * ra)
          }
          g.stroke()

          if (detail) {
            g.font = fontStr
            g.textAlign = 'center'
            g.textBaseline = 'middle'
            g.fillStyle = ink(textRgb, 0.7)
            for (let i = 0; i < LABELS.length; i++) {
              const a = A0 + (A1 - A0) * (i / 5)
              g.fillText(LABELS[i], cx + Math.sin(a) * ra * 0.68, cy - Math.cos(a) * ra * 0.68)
            }
            g.font = smallStr
            g.textAlign = 'left'
            g.textBaseline = 'top'
            g.fillStyle = ink(textRgb, 0.8)
            g.fillText(NAMES[m], mx + mw * 0.07, y0 + mh * 0.08)
            g.textAlign = 'center'
            g.textBaseline = 'alphabetic'
            g.fillStyle = ink(textRgb, 0.4)
            g.fillText('VU', cx, y0 + mh * 0.5)
          }

          // needle (with a soft drop shadow), then the hub
          const a = A0 + (A1 - A0) * pos[m]
          const s = Math.sin(a), c = -Math.cos(a)
          g.lineCap = 'round'
          g.lineWidth = Math.max(1.5, mh * 0.016)
          g.strokeStyle = shade(bgRgb, 0.45)
          g.beginPath()
          g.moveTo(cx - s * R * 0.12 + 2, cy - c * R * 0.12 + 2)
          g.lineTo(cx + s * R * 0.95 + 2, cy + c * R * 0.95 + 2)
          g.stroke()
          g.strokeStyle = ink(textRgb, 0.95)
          g.beginPath()
          g.moveTo(cx - s * R * 0.12, cy - c * R * 0.12)
          g.lineTo(cx + s * R * 0.95, cy + c * R * 0.95)
          g.stroke()
          g.restore()

          g.beginPath()
          g.arc(cx, cy, Math.max(3, mh * 0.045), 0, TAU)
          g.fillStyle = face(bgRgb, 0.95)
          g.fill()
          g.lineWidth = 1.5
          g.strokeStyle = ink(textRgb, 0.6)
          g.stroke()

          // glass glare across the upper half
          g.beginPath()
          g.moveTo(mx + 4, y0 + 4)
          g.lineTo(mx + mw - 4, y0 + 4)
          g.lineTo(mx + mw - 4, y0 + mh * 0.3)
          g.quadraticCurveTo(cx, y0 + mh * 0.42, mx + 4, y0 + mh * 0.3)
          g.closePath()
          g.fillStyle = ink(textRgb, 0.045)
          g.fill()

          // peak LED
          const lx = mx + mw - Math.max(10, mh * 0.1)
          const ly = y0 + Math.max(10, mh * 0.1)
          const lr = Math.max(3, mh * 0.04)
          g.beginPath()
          g.arc(lx, ly, lr, 0, TAU)
          g.fillStyle = ink(textRgb, 0.14)
          g.fill()
          if (led[m] > 0.02) {
            g.globalAlpha = led[m]
            g.beginPath()
            g.arc(lx, ly, lr * 2.2, 0, TAU)
            g.fillStyle = lamp(f.colors.accent2Rgb, 0.3)
            g.fill()
            g.beginPath()
            g.arc(lx, ly, lr, 0, TAU)
            g.fillStyle = lamp(f.colors.accent2Rgb, 1)
            g.fill()
            g.globalAlpha = 1
          }
        }
      },
    }
  },
})
