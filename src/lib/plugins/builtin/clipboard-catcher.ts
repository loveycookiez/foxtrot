import { ClipboardPaste } from '@lucide/svelte'
import { definePlugin } from '../types'

type Key = 'youtube' | 'soundcloud' | 'spotify'
const URL_RE = /https?:\/\/[^\s<>"]+/i
const HOSTS: { key: Key; re: RegExp; name: string }[] = [
  { key: 'youtube', re: /^(?:[\w-]+\.)?(?:youtube\.com|youtu\.be)$/i, name: 'YouTube' },
  { key: 'soundcloud', re: /^(?:[\w-]+\.)?soundcloud\.com$/i, name: 'SoundCloud' },
  { key: 'spotify', re: /^(?:open\.spotify\.com|spotify\.link)$/i, name: 'Spotify' },
]

function classify(text: string): { url: string; name: string; key: Key } | null {
  if (!text || text.length > 600) return null
  const m = URL_RE.exec(text)
  if (!m) return null
  let u: URL
  try { u = new URL(m[0].replace(/[.,;)\]]+$/, '')) } catch { return null }
  const h = HOSTS.find((x) => x.re.test(u.hostname))
  if (!h) return null
  if (u.pathname.length <= 1 && !u.search) return null // bare home page
  return { url: u.toString(), name: h.name, key: h.key }
}

export default definePlugin({
  id: 'clipboard-catcher',
  name: 'Clipboard catcher',
  description: 'Copied a YouTube, SoundCloud or Spotify link? When you come back to Foxtrot it offers to add it.',
  category: 'qol',
  icon: ClipboardPaste,
  version: '1.0.0',
  defaultEnabled: false,
  settings: [
    { key: 'youtube', label: 'YouTube links', type: 'boolean', default: true },
    { key: 'soundcloud', label: 'SoundCloud links', type: 'boolean', default: true },
    { key: 'spotify', label: 'Spotify links', type: 'boolean', default: true },
    { key: 'duration', label: 'Prompt stays for', type: 'number', min: 4, max: 30, step: 1, unit: 's', default: 12 },
    { key: 'maxItems', label: 'Max songs from a playlist link', type: 'number', min: 1, max: 200, step: 1, default: 50 },
  ],
  setup(api, settings) {
    const SEEN = 'seen'
    const seen: string[] = api.storage.get<string[]>(SEEN, [])
    let busy = false
    let lastCheck = 0

    const remember = (url: string) => {
      if (seen.includes(url)) return
      seen.push(url)
      while (seen.length > 40) seen.shift()
      api.storage.set(SEEN, seen.slice())
    }

    const add = async (url: string) => {
      api.toast.info('Looking up the link...')
      try {
        const res = await api.invoke.downloads.resolve(url)
        const items = res.items.slice(0, Math.max(1, settings.maxItems))
        if (items.length === 0) return api.toast.error('Nothing found at that link')
        await api.invoke.downloads.enqueue(items.map((track) => ({ track })))
        const what = items.length === 1 ? `"${items[0].title}"` : `${items.length} songs`
        api.toast.success(`Downloading ${what}`)
      } catch (e) {
        api.toast.error(`Could not add the link: ${e instanceof Error ? e.message : String(e)}`)
      }
    }

    const check = async (silent = false) => {
      const now = Date.now()
      if (busy || now - lastCheck < 800) return
      busy = true
      lastCheck = now
      try {
        const text = await api.clipboard.readText()
        if (api.signal.aborted) return
        const hit = classify(text)
        if (!hit || seen.includes(hit.url)) return
        remember(hit.url)
        if (silent || !settings[hit.key]) return
        const short = hit.url.replace(/^https?:\/\/(www\.)?/, '')
        api.toast.show(`Add to Foxtrot? ${hit.name}: ${short.length > 48 ? short.slice(0, 47) + '…' : short}`, {
          kind: 'info',
          ms: settings.duration * 1000,
          action: { label: 'Add', run: () => void add(hit.url) },
        })
      } catch {
        /* clipboard unavailable or permission denied: stay quiet */
      } finally {
        busy = false
      }
    }

    // Whatever is already in the clipboard at startup counts as seen.
    void check(true)

    const onFocus = () => void check()
    const onVis = () => { if (!document.hidden) void check() }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onVis)
    return () => {
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onVis)
    }
  },
})
