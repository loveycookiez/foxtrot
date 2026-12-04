import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { collect } from '../util/registry'
import { DEFAULT_DARK, DEFAULT_LIGHT, getTheme, themeOrDefault, themes } from './registry'
import type { ThemePreset } from './types'
import { validateTheme } from './validate'

const theme = (over: Partial<ThemePreset> & Record<string, unknown> = {}): ThemePreset => ({
  id: 'test-theme',
  name: 'Test',
  description: '',
  mode: 'dark',
  preview: { bg: '#000', surface: '#111', text: '#fff', accent: '#f00' },
  tokens: { '--bg': '#000' },
  ...over,
} as ThemePreset)

const mods = (...ts: unknown[]) => Object.fromEntries(ts.map((t, i) => [`./presets/t${i}.ts`, { default: t }]))

describe('validateTheme', () => {
  it('accepts a complete theme', () => {
    expect(validateTheme(theme())).toBeNull()
    expect(validateTheme(theme({ mode: 'light' }))).toBeNull()
  })

  it('rejects a bad mode', () => {
    expect(validateTheme(theme({ mode: 'dim' as never }))).toMatch(/mode/)
    expect(validateTheme(theme({ mode: undefined as never }))).toMatch(/mode/)
  })

  it('rejects missing or non-object tokens', () => {
    expect(validateTheme(theme({ tokens: undefined as never }))).toMatch(/tokens/)
    expect(validateTheme(theme({ tokens: 'nope' as never }))).toMatch(/tokens/)
  })

  it('rejects a missing preview', () => {
    expect(validateTheme(theme({ preview: undefined as never }))).toMatch(/preview/)
  })
})

describe('theme registry (collect + validateTheme)', () => {
  let warn: ReturnType<typeof vi.spyOn>
  beforeEach(() => { warn = vi.spyOn(console, 'warn').mockImplementation(() => {}) })
  afterEach(() => { warn.mockRestore() })

  it('skips invalid, badly named and duplicate themes with a warning, never throwing', () => {
    const out = collect<ThemePreset>('themes', {
      ...mods(
        theme({ id: 'good' }),
        theme({ id: 'Bad_Id' }),
        theme({ id: 'good', name: 'Duplicate' }),
        theme({ id: 'no-tokens', tokens: undefined as never }),
        theme({ id: 'bad-mode', mode: 'sepia' as never }),
        null,
      ),
      './presets/throws.ts': new Proxy({}, { get() { throw new Error('boom') } }),
    }, undefined, validateTheme)
    expect(out.map((t) => t.id)).toEqual(['good'])
    expect(out[0].name).toBe('Test')
    expect(warn).toHaveBeenCalledTimes(6)
  })

  it('sorts by order, then by name', () => {
    const out = collect<ThemePreset>('themes', mods(
      theme({ id: 'c', name: 'Charlie' }),
      theme({ id: 'b', name: 'Bravo', order: 5 }),
      theme({ id: 'a', name: 'Alpha' }),
    ), undefined, validateTheme)
    expect(out.map((t) => t.id)).toEqual(['b', 'a', 'c'])
  })
})

describe('bundled themes', () => {
  it('all pass validation', () => {
    const files = Object.keys(import.meta.glob('./presets/*.ts'))
    expect(themes).toHaveLength(files.length)
    for (const t of themes) expect(validateTheme(t), t.id).toBeNull()
  })

  it('include the defaults and resolve fallbacks by mode', () => {
    expect(getTheme(DEFAULT_DARK)?.mode).toBe('dark')
    expect(getTheme(DEFAULT_LIGHT)?.mode).toBe('light')
    expect(themeOrDefault('does-not-exist', 'light').id).toBe(DEFAULT_LIGHT)
    expect(themeOrDefault(DEFAULT_LIGHT, 'dark').id).toBe(DEFAULT_DARK)
  })
})
