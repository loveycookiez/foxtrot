import { describe, expect, it } from 'vitest'
import { advance, isReplay, listenThresholdMs, MAX_THRESHOLD_MS, resync, shouldCount, startSession, trackMeta, type PlaySession } from './rules'

const MIN = 60_000

/** Play `ms` of real time in 250 ms position reports. */
function play(s: PlaySession, ms: number, now: number): [PlaySession, number] {
  let pos = s.lastPosMs
  for (let t = 0; t < ms; t += 250) {
    now += 250
    pos += 250
    s = advance(s, pos, s.durationMs, now, true)
  }
  return [s, now]
}

describe('listenThresholdMs', () => {
  it('is half the length for songs up to 8 minutes', () => {
    expect(listenThresholdMs(3 * MIN)).toBe(1.5 * MIN)
    expect(listenThresholdMs(8 * MIN)).toBe(4 * MIN)
  })
  it('is 4 minutes for longer songs', () => {
    expect(listenThresholdMs(10 * MIN)).toBe(MAX_THRESHOLD_MS)
    expect(listenThresholdMs(60 * MIN)).toBe(MAX_THRESHOLD_MS)
  })
  it('is 4 minutes when the length is unknown', () => {
    expect(listenThresholdMs(0)).toBe(MAX_THRESHOLD_MS)
    expect(listenThresholdMs(-1)).toBe(MAX_THRESHOLD_MS)
  })
})

describe('play session', () => {
  it('counts a 3-minute song after 90 s of playback, not before', () => {
    let s = startSession(1, 3 * MIN, 0, 1_000_000)
    let now = 1_000_000
    ;[s, now] = play(s, 89_750, now)
    expect(shouldCount(s)).toBe(false)
    ;[s, now] = play(s, 250, now)
    expect(shouldCount(s)).toBe(true)
  })

  it('counts a 20-minute song after 4 minutes', () => {
    let s = startSession(1, 20 * MIN, 0, 0)
    ;[s] = play(s, 4 * MIN, 0)
    expect(shouldCount(s)).toBe(true)
  })

  it('gives nothing for seeking ahead', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    s = advance(s, 2.5 * MIN, 3 * MIN, 300, true) // seek to 2:30 right away
    expect(s.listenedMs).toBe(0)
    ;[s] = play(s, 10_000, 300)
    expect(s.listenedMs).toBe(10_000)
    expect(shouldCount(s)).toBe(false)
  })

  it('gives nothing for seeking back, but keeps counting from there', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    let now = 0
    ;[s, now] = play(s, 60_000, now)
    s = advance(s, 0, 3 * MIN, now + 250, true)
    expect(s.listenedMs).toBe(60_000)
    ;[s] = play(s, 30_000, now + 250)
    expect(s.listenedMs).toBe(90_000)
    expect(shouldCount(s)).toBe(true)
  })

  it('does not credit a seek made while paused', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    let now = 0
    ;[s, now] = play(s, 10_000, now)
    // paused for 5 minutes, seeked ahead 2 minutes, resumed
    now += 5 * MIN
    s = resync(s, 130_000, now)
    s = advance(s, 130_250, 3 * MIN, now + 250, true)
    expect(s.listenedMs).toBe(10_250)
  })

  it('credits nothing while not playing', () => {
    const s = advance(startSession(1, 3 * MIN, 0, 0), 250, 3 * MIN, 250, false)
    expect(s.listenedMs).toBe(0)
  })

  it('tolerates late position reports', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    s = advance(s, 1000, 3 * MIN, 0, true) // 1 s of position arrives in one burst
    expect(s.listenedMs).toBe(1000)
  })

  it('learns the duration from position reports when the track had none', () => {
    let s = startSession(1, 0, 0, 0)
    s = advance(s, 250, 2 * MIN, 250, true)
    expect(s.durationMs).toBe(2 * MIN)
    ;[s] = play(s, MIN - 250, 250)
    expect(shouldCount(s)).toBe(true)
  })

  it('backdates the start when it begins mid-song', () => {
    expect(startSession(1, 3 * MIN, 30_000, 100_000).startedAt).toBe(70_000)
  })

  it('counts only once', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    ;[s] = play(s, 2 * MIN, 0)
    expect(shouldCount({ ...s, counted: true })).toBe(false)
  })

  it('sees a replay of a counted song (repeat one)', () => {
    let s = startSession(1, 3 * MIN, 0, 0)
    ;[s] = play(s, 3 * MIN, 0)
    s = { ...s, counted: true }
    expect(isReplay(s, 200)).toBe(true)
    expect(isReplay({ ...s, counted: false }, 200)).toBe(false)
    expect(isReplay(s, 60_000)).toBe(false)
  })
})

describe('trackMeta', () => {
  it('keeps what is known and trims it', () => {
    expect(trackMeta({ title: ' Song ', artist: ' Artist ', album: ' LP ', durationMs: 201_500.4, isrc: 'USRC17607839', trackNo: 3 }))
      .toEqual({ title: 'Song', artist: 'Artist', album: 'LP', durationMs: 201_500, isrc: 'USRC17607839', trackNo: 3 })
  })
  it('leaves out empty fields', () => {
    expect(trackMeta({ title: 'Song', artist: 'Artist', album: '', durationMs: 0, isrc: null, trackNo: null }))
      .toEqual({ title: 'Song', artist: 'Artist' })
  })
  it('refuses songs without a title or a real artist', () => {
    expect(trackMeta({ title: '', artist: 'Artist' })).toBeNull()
    expect(trackMeta({ title: 'Song', artist: '  ' })).toBeNull()
    expect(trackMeta({ title: 'Song', artist: 'Unknown Artist' })).toBeNull()
    expect(trackMeta({ title: 'Song', artist: 'Various Artists' })).toBeNull()
  })
})
