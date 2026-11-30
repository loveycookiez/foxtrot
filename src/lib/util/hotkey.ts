/**
 * Hotkey strings like "Ctrl+Shift+K", "Alt+ArrowUp", "Shift+/", "F8".
 * Modifiers: Ctrl (also matches Cmd on macOS), Alt, Shift, Meta. Key: a KeyboardEvent.key
 * (case-insensitive for letters) or a KeyboardEvent.code such as "KeyK" / "Digit1" / "Space".
 */
export interface Hotkey { ctrl: boolean; alt: boolean; shift: boolean; meta: boolean; key: string }

const ALIASES: Record<string, string> = { esc: 'escape', space: ' ', spacebar: ' ', up: 'arrowup', down: 'arrowdown', left: 'arrowleft', right: 'arrowright', del: 'delete', plus: '+', cmdorctrl: 'ctrl', commandorcontrol: 'ctrl', cmd: 'ctrl', control: 'ctrl', option: 'alt' }

export function parseHotkey(s: string): Hotkey | null {
  if (!s || typeof s !== 'string') return null
  const parts = s.split('+').map((x) => x.trim()).filter(Boolean)
  if (s.endsWith('++')) parts.push('+')
  const hk: Hotkey = { ctrl: false, alt: false, shift: false, meta: false, key: '' }
  for (const raw of parts) {
    const p = ALIASES[raw.toLowerCase()] ?? raw.toLowerCase()
    if (p === 'ctrl') hk.ctrl = true
    else if (p === 'alt') hk.alt = true
    else if (p === 'shift') hk.shift = true
    else if (p === 'meta' || p === 'super' || p === 'win') hk.meta = true
    else hk.key = p
  }
  return hk.key ? hk : null
}

export function matchHotkey(e: KeyboardEvent, hk: Hotkey | string | null): boolean {
  const h = typeof hk === 'string' ? parseHotkey(hk) : hk
  if (!h) return false
  const ctrl = e.ctrlKey || e.metaKey
  if (ctrl !== (h.ctrl || h.meta) || e.altKey !== h.alt) return false
  const key = e.key.toLowerCase()
  const code = e.code.toLowerCase()
  const keyMatch = key === h.key || code === h.key || code === 'key' + h.key || code === 'digit' + h.key
  if (!keyMatch) return false
  // Shift is implied for symbols like "?" so only enforce it for letters/named keys
  if (h.shift !== e.shiftKey && (h.key.length > 1 || /[a-z0-9]/.test(h.key))) return false
  return true
}

const NICE: Record<string, string> = { ' ': 'Space', arrowup: '↑', arrowdown: '↓', arrowleft: '←', arrowright: '→', escape: 'Esc' }

/** Human-readable form ("Ctrl+Shift+K"). */
export function formatHotkey(hk: Hotkey | string | null): string {
  const h = typeof hk === 'string' ? parseHotkey(hk) : hk
  if (!h) return ''
  const k = NICE[h.key] ?? (h.key.length === 1 ? h.key.toUpperCase() : h.key[0].toUpperCase() + h.key.slice(1))
  return [h.ctrl && 'Ctrl', h.alt && 'Alt', h.shift && 'Shift', h.meta && 'Meta', k].filter(Boolean).join('+')
}

/** Build a hotkey string from a keydown event (for "press a key" capture fields). Null for bare modifiers. */
export function hotkeyFromEvent(e: KeyboardEvent): string | null {
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return null
  const key = e.code === 'Space' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key
  return [e.ctrlKey || e.metaKey ? 'Ctrl' : '', e.altKey ? 'Alt' : '', e.shiftKey ? 'Shift' : '', key].filter(Boolean).join('+')
}

/** Convert to a Tauri global-shortcut accelerator ("CommandOrControl+Shift+K"). */
export function toAccelerator(s: string): string {
  const h = parseHotkey(s)
  if (!h) return s
  const key = h.key === ' ' ? 'Space' : h.key.length === 1 ? h.key.toUpperCase() : h.key[0].toUpperCase() + h.key.slice(1)
  return [h.ctrl && 'CommandOrControl', h.alt && 'Alt', h.shift && 'Shift', h.meta && 'Super', key].filter(Boolean).join('+')
}
