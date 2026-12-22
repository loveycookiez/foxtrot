import { describe, it, expect } from 'vitest'
import { relDate, videoRequest, filterByTitle } from './youtube'
import type { YtVideo } from '../api/types'

const NOW = Date.parse('2026-06-10T12:00:00Z')
const v: YtVideo = { id: 'a', title: 'Raw title', channelId: 'c', channelTitle: 'Chan', publishedAt: null, durationMs: 1000, thumbnail: 't', url: 'https://youtube.com/watch?v=a', artist: 'Art', trackTitle: 'Song' }

describe('relDate', () => {
  it('handles missing and bad input', () => { expect(relDate(null)).toBe(''); expect(relDate('nope')).toBe('') })
  it('formats ranges', () => {
    expect(relDate('2026-06-10T11:30:00Z', NOW)).toBe('just now')
    expect(relDate('2026-06-10T07:00:00Z', NOW)).toBe('5h ago')
    expect(relDate('2026-06-09T11:00:00Z', NOW)).toBe('yesterday')
    expect(relDate('2026-06-05T12:00:00Z', NOW)).toBe('5 days ago')
    expect(relDate('2026-05-20T12:00:00Z', NOW)).toBe('3w ago')
  })
})
describe('videoRequest', () => {
  it('forces the exact url and uses parsed names', () => {
    const r = videoRequest(v)
    expect(r.forceUrl).toBe(v.url)
    expect(r.track.title).toBe('Song')
    expect(r.track.artist).toBe('Art')
  })
  it('falls back to raw title and channel', () => {
    const r = videoRequest({ ...v, artist: '', trackTitle: '' })
    expect(r.track.title).toBe('Raw title')
    expect(r.track.artist).toBe('Chan')
  })
})
describe('filterByTitle', () => {
  it('filters', () => { expect(filterByTitle([{ title: 'Lo-fi Beats' }, { title: 'Rock' }], ' lofi'.trim())).toHaveLength(0); expect(filterByTitle([{ title: 'Lo-fi Beats' }, { title: 'Rock' }], 'ROCK')).toHaveLength(1) })
})
