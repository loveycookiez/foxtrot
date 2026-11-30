/** True on macOS (and iOS/iPadOS), detected from the browser or WebView. */
export const isMac =
  typeof navigator !== 'undefined' &&
  /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent || '')

/** Label for the primary modifier key in shortcut hints. */
export const MOD = isMac ? '⌘' : 'Ctrl'
