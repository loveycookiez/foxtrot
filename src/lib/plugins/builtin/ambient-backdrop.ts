import { mount, unmount } from 'svelte'
import { Layers } from '@lucide/svelte'
import { definePlugin } from '../types'
import Backdrop from './ambient-backdrop/Backdrop.svelte'

export default definePlugin({
  id: 'ambient-backdrop',
  name: 'Ambient backdrop',
  description: 'A soft, slowly drifting wash of the current cover art behind the whole main view. It is mounted behind your content, so nothing gets covered or blocked.',
  category: 'fun',
  icon: Layers,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'intensity', label: 'Intensity', type: 'number', min: 5, max: 100, step: 5, unit: '%', default: 40 },
    { key: 'blur', label: 'Softness', description: 'How strongly the cover is blurred.', type: 'number', min: 20, max: 140, step: 10, unit: 'px', default: 80 },
    { key: 'drift', label: 'Slow drift animation', description: 'Always off when the system asks for reduced motion.', type: 'boolean', default: true },
    { key: 'onlyWhilePlaying', label: 'Drift only while music plays', type: 'boolean', default: true },
  ],
  // The component reads the live settings, so no restart is needed.
  onSettingsChange() {},
  setup(api, settings) {
    if (api.context !== 'main') return
    let host: HTMLElement | null = null
    let view: HTMLElement | null = null
    let prevIsolation = ''
    let instance: Record<string, unknown> | null = null

    const attach = () => {
      if (instance) return true
      const el = document.querySelector<HTMLElement>('main.view')
      if (!el) return false
      view = el
      prevIsolation = el.style.isolation
      // Make <main> a stacking context so our z-index:-1 layer sits behind the page, not behind the app.
      el.style.isolation = 'isolate'
      host = document.createElement('div')
      host.className = 'foxtrot-ambient-host'
      host.setAttribute('aria-hidden', 'true')
      host.style.cssText = 'position:absolute;inset:0;z-index:-1;pointer-events:none;overflow:hidden;'
      el.prepend(host)
      instance = mount(Backdrop, { target: host, props: { api, settings } })
      return true
    }

    // <main> exists as soon as App mounts, but be patient in case plugins start first.
    if (!attach()) {
      const off = api.every(250, () => { if (attach()) off() })
    }

    return () => {
      try { if (instance) void unmount(instance, { outro: false }) } catch { /* already gone */ }
      instance = null
      host?.remove()
      if (view) view.style.isolation = prevIsolation
      host = null
      view = null
    }
  },
})
