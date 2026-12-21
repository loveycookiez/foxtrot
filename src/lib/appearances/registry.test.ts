import { describe, expect, it, vi } from 'vitest'

// The skins import components that touch browser globals at import time (the router reads location).
vi.hoisted(() => {
  const g = globalThis as Record<string, unknown>
  g.location ??= { hash: '', search: '', href: 'http://localhost/' }
})

import { appearances, getAppearance, resolveAppearance, validateAppearance, DEFAULT_APPEARANCE } from './registry'
import { skinCss } from './manager.svelte'
import { defaultLayout, normalize } from '../stores/layout.svelte'
import { getLayout } from '../layouts/registry'
import { getTheme } from '../themes/registry'
import type { Appearance } from './types'

describe('appearance registry', () => {
  it('has the default and the two skins, with unique ids', () => {
    const ids = appearances.map((a) => a.id)
    expect(ids).toEqual(expect.arrayContaining(['default', 'deck', 'studio']))
    expect(new Set(ids).size).toBe(ids.length)
    expect(getAppearance(DEFAULT_APPEARANCE)?.components).toBeUndefined()
  })

  it('references only layouts and themes that exist, in the right mode', () => {
    for (const a of appearances) {
      if (a.layout) expect(getLayout(a.layout), `${a.id} layout`).toBeDefined()
      if (a.themes?.dark) expect(getTheme(a.themes.dark)?.mode, `${a.id} dark`).toBe('dark')
      if (a.themes?.light) expect(getTheme(a.themes.light)?.mode, `${a.id} light`).toBe('light')
    }
  })

  it('skin css only has rules scoped to {skin}', () => {
    for (const a of appearances) {
      if (!a.css) continue
      const rules = a.css.replace(/\/\*[\s\S]*?\*\//g, '').split('\n').filter((l) => /\{\s*$|\}\s*$|\{.*\}/.test(l) && l.trim())
      for (const r of rules) expect(r.trim().startsWith('{skin}'), `${a.id}: ${r}`).toBe(true)
    }
  })

  it('validateAppearance rejects broken entries', () => {
    const ok = getAppearance('deck') as Appearance
    expect(validateAppearance(ok)).toBeNull()
    expect(validateAppearance({ ...ok, preview: undefined as never })).toMatch(/preview/)
    expect(validateAppearance({ ...ok, components: 3 as never })).toMatch(/components/)
  })
})

describe('resolveAppearance', () => {
  it('sets the id, themes, layout overrides and keeps personal data', () => {
    const base = { ...defaultLayout(), plugins: { x: true }, sidebarSide: 'right' as const }
    const next = resolveAppearance(getAppearance('deck')!, base)
    expect(next.appearance).toBe('deck')
    expect(next.themeDark).toBe('deck')
    expect(next.themeLight).toBe('deck-beige')
    expect(next.sidebarSide).toBe('left') // structural keys reset to the preset
    expect(next.miniViz).toBe(true)
    expect(next.plugins).toEqual({ x: true })
  })

  it('going back to the default restores the default themes', () => {
    const deck = resolveAppearance(getAppearance('deck')!, defaultLayout())
    const back = resolveAppearance(getAppearance('default')!, deck)
    expect(back.appearance).toBe('default')
    expect(back.themeDark).toBe('foxfire')
    expect(back.themeLight).toBe('daylight')
  })
})

describe('layout normalize with appearances', () => {
  it('old stored layouts without an appearance load as the default', () => {
    const old = { v: 2, preset: 'classic', sidebarWidth: 300 }
    expect(normalize(old).appearance).toBe('default')
    expect(normalize(old).sidebarWidth).toBe(300)
  })
  it('keeps a stored appearance id, even an unknown one (a removed skin falls back at render time)', () => {
    expect(normalize({ appearance: 'studio' }).appearance).toBe('studio')
    expect(normalize({ appearance: 'gone' }).appearance).toBe('gone')
    expect(normalize({ appearance: 42 }).appearance).toBe('default')
  })
})

describe('skinCss', () => {
  it('scopes {skin} to the data attribute', () => {
    expect(skinCss('deck', '{skin} .x { color: red; }')).toBe(':root[data-skin="deck"] .x { color: red; }')
    expect(skinCss('deck', undefined)).toBe('')
  })
})
