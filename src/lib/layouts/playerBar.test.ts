import { describe, expect, it } from 'vitest'
import { arrangeBar, defaultPlayerBarButtons, mergeBarEdit, moveBarButton, pluginBarVisible, type PlayerBarButton } from './playerBar'

const ids = (l: PlayerBarButton[]) => l.map((b) => b.id)

describe('arrangeBar', () => {
  it('puts plugins that are not in the list yet first, where plugin chips used to be', () => {
    expect(ids(arrangeBar(defaultPlayerBarButtons(), ['goals']))).toEqual(['plugin:goals', 'sleep', 'lyrics', 'queue', 'mini', 'fullscreen', 'volume'])
  })
  it('keeps a stored plugin in its place and drops plugins that are off', () => {
    const stored = [{ id: 'lyrics', visible: true }, { id: 'plugin:goals', visible: true }, { id: 'plugin:party', visible: false }, { id: 'volume', visible: true }]
    expect(ids(arrangeBar(stored, ['goals']))).toEqual(['lyrics', 'plugin:goals', 'volume'])
  })
})

describe('moveBarButton', () => {
  it('moves lyrics to the front', () => {
    expect(ids(moveBarButton(defaultPlayerBarButtons(), 'lyrics', 'sleep'))).toEqual(['lyrics', 'sleep', 'queue', 'mini', 'fullscreen', 'volume'])
  })
  it('ignores unknown ids', () => {
    const l = defaultPlayerBarButtons()
    expect(moveBarButton(l, 'nope', 'sleep')).toBe(l)
  })
})

describe('mergeBarEdit', () => {
  it('keeps entries of plugins that are off right now', () => {
    const stored = [{ id: 'sleep', visible: true }, { id: 'plugin:party', visible: false }, { id: 'lyrics', visible: true }]
    const edited = [{ id: 'lyrics', visible: true }, { id: 'sleep', visible: true }]
    expect(mergeBarEdit(stored, edited)).toEqual([{ id: 'lyrics', visible: true }, { id: 'sleep', visible: true }, { id: 'plugin:party', visible: false }])
  })
})

describe('pluginBarVisible', () => {
  it('is true unless the user hid the plugin', () => {
    expect(pluginBarVisible([], 'goals')).toBe(true)
    expect(pluginBarVisible([{ id: 'plugin:goals', visible: false }], 'goals')).toBe(false)
  })
})
