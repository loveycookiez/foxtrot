import type { Component } from 'svelte'
import type { Track } from '../api'

export interface MenuItem {
  label?: string
  icon?: Component<any>
  action?: () => void
  danger?: boolean
  sep?: boolean
  sub?: MenuItem[]
  disabled?: boolean
  checked?: boolean
  hint?: string
}

interface ConfirmState {
  title: string
  message: string
  confirmLabel: string
  danger: boolean
  checkbox?: string
  checkboxDefault?: boolean
  resolve: (r: { ok: boolean; checked: boolean }) => void
}
interface PromptState {
  title: string
  label: string
  value: string
  confirmLabel: string
  multiline: boolean
  resolve: (v: string | null) => void
}

class UI {
  menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null)
  palette = $state(false)
  shortcuts = $state(false)
  /** Titlebar Appearance quick-switcher popover. */
  appearance = $state(false)
  /** What's new / onboarding dialog. */
  whatsNew = $state(false)
  /** Update details dialog (opened by clicking the quiet notice). */
  updateModal = $state(false)
  /** Changelog dialog: versions newer than `since` (null = all). */
  changelog = $state<{ since: string | null; title?: string } | null>(null)
  tagEditor = $state<Track | null>(null)
  /** Track whose online match is being chosen (Find match dialog). */
  matchTrack = $state<Track | null>(null)
  reviewJobId = $state<string | null>(null)
  confirmState = $state<ConfirmState | null>(null)
  promptState = $state<PromptState | null>(null)
  smartEditor = $state<{ id: number | null } | null>(null)
  searchQuery = $state('')
  focusSearch = $state(0)
  /** Dedicated fullscreen player overlay. */
  fullscreen = $state(false)
  lyricsSearch = $state(false)

  /** Track ids currently being dragged (dataTransfer is unreadable during dragover). */
  dragTracks: number[] = []

  openMenu(e: MouseEvent, items: MenuItem[]) {
    e.preventDefault()
    e.stopPropagation()
    this.menu = { x: e.clientX, y: e.clientY, items }
  }
  openMenuAt(x: number, y: number, items: MenuItem[]) { this.menu = { x, y, items } }
  closeMenu() { this.menu = null }

  confirm(o: { title: string; message: string; confirmLabel?: string; danger?: boolean; checkbox?: string; checkboxDefault?: boolean }) {
    return new Promise<{ ok: boolean; checked: boolean }>((resolve) => {
      this.confirmState = { confirmLabel: 'Confirm', danger: false, ...o, resolve }
    })
  }
  prompt(o: { title: string; label?: string; value?: string; confirmLabel?: string; multiline?: boolean }) {
    return new Promise<string | null>((resolve) => {
      this.promptState = { label: '', value: '', confirmLabel: 'Save', multiline: false, ...o, resolve }
    })
  }
}
export const ui = new UI()
