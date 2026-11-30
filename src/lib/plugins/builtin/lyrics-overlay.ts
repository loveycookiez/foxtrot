import { Captions } from '@lucide/svelte'
import { definePlugin, type OverlayWindowHandle } from '../types'
import LyricsWindow from './lyrics-overlay/LyricsWindow.svelte'

export default definePlugin({
  id: 'lyrics-overlay',
  name: 'Lyrics overlay',
  description: 'A transparent, always-on-top window with the current and next synced lyric line. Drag it anywhere, and make it click-through so it never gets in the way.',
  category: 'fun',
  icon: Captions,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'autoOpen', label: 'Open when Foxtrot starts', type: 'boolean', default: false },
    { key: 'fontSize', label: 'Font size', type: 'number', min: 16, max: 72, step: 1, unit: 'px', default: 34 },
    { key: 'opacity', label: 'Background opacity', description: 'Opacity of the dark pill behind the text. 0 = text only.', type: 'number', min: 0, max: 100, step: 5, unit: '%', default: 45 },
    { key: 'showNext', label: 'Show the next line', type: 'boolean', default: true },
    { key: 'align', label: 'Alignment', type: 'select', default: 'center', options: [{ value: 'left', label: 'Left' }, { value: 'center', label: 'Centre' }, { value: 'right', label: 'Right' }] },
    { key: 'color', label: 'Text colour', type: 'color', default: '#ffffff' },
    { key: 'hotkey', label: 'Toggle click-through (global)', description: 'Works while Foxtrot is in the background.', type: 'hotkey', default: 'Ctrl+Alt+L' },
  ],
  windows: { default: LyricsWindow },
  async setup(api, settings) {
    let handle: OverlayWindowHandle | null = null
    let isOpen = false
    let clickThrough = api.storage.get('clickThrough', false)
    const live = { ...settings } as Record<string, unknown>

    const size = () => {
      const fs = Number(live.fontSize) || 34
      return { width: Math.round(Math.max(420, fs * 18)), height: Math.round(fs * (live.showNext ? 3.4 : 2.1) + 44) }
    }
    const sendState = () => {
      api.broadcast('state', { clickThrough })
      api.broadcast('settings', { ...live })
    }

    async function open() {
      const { width, height } = size()
      handle = await api.openWindow({ width, height, transparent: true, alwaysOnTop: true, decorations: false, clickThrough, skipTaskbar: true, title: 'Foxtrot lyrics' })
      isOpen = true
      sendState()
    }
    async function close() {
      isOpen = false
      try { await handle?.close() } catch { /* already gone */ }
      handle = null
    }
    async function setThrough(on: boolean) {
      clickThrough = on
      api.storage.set('clickThrough', on)
      try { await handle?.setClickThrough(on) } catch (e) { api.log('click-through failed', e) }
      sendState()
      api.toast.info(on ? 'Lyrics overlay is now click-through' : 'Lyrics overlay is draggable again')
    }
    const toggleThrough = async () => {
      if (!isOpen) await open()
      await setThrough(!clickThrough)
    }

    api.onBroadcast('closed', () => { isOpen = false; handle = null })
    api.onBroadcast('set-click-through', (v) => { void setThrough(!!v) })
    api.onBroadcast('hello', sendState)

    api.registerCommand({ id: 'toggle', label: 'Toggle lyrics overlay', icon: Captions, keywords: 'floating desktop lyrics window', run: async () => { if (isOpen) await close(); else await open() } })
    api.registerCommand({ id: 'click-through', label: 'Lyrics overlay: toggle click-through', keywords: 'lock unlock drag', run: toggleThrough })

    if (settings.hotkey) {
      api.registerGlobalShortcut(settings.hotkey, () => { void toggleThrough() }).then(
        (d) => { if (api.signal.aborted) d() },
        () => api.toast.error(`Could not register ${settings.hotkey} (another app may use it)`),
      )
    }

    if (settings.autoOpen) await open().catch((e) => api.log('open failed', e))

    return () => { isOpen = false; handle = null }
  },
  onSettingsChange(s, api) {
    // No restart: push the new values to the overlay window, which merges them over its initial settings.
    api.broadcast('settings', { ...s })
  },
})
