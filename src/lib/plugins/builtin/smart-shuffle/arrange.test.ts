import { describe, expect, it } from 'vitest'
import { arrange, planMoves, type ShuffleItem } from './arrange'

const t = (id: number, artist: string | null): ShuffleItem => ({ id, artist })
const ids = (xs: ShuffleItem[]) => xs.map((x) => x.id)

/** Apply `queueMove(from, to)` steps the way the backend does. */
function applyMoves<T>(queue: T[], moves: [number, number][]): T[] {
  const q = queue.slice()
  for (const [from, to] of moves) q.splice(to, 0, q.splice(from, 1)[0])
  return q
}

describe('smart-shuffle arrange', () => {
  it('keeps the order when nothing conflicts', () => {
    const items = [t(1, 'A'), t(2, 'B'), t(3, 'C')]
    expect(ids(arrange(items, 'z', new Set()))).toEqual([1, 2, 3])
  })

  it('never puts the same artist back-to-back when it can be avoided', () => {
    const items = [t(1, 'A'), t(2, 'A'), t(3, 'B'), t(4, 'A'), t(5, 'C')]
    const out = arrange(items, '', new Set())
    expect(ids(out)).toEqual([1, 3, 2, 5, 4])
    for (let i = 1; i < out.length; i++) expect(out[i].artist).not.toBe(out[i - 1].artist)
  })

  it('avoids the artist of the current song for the first slot', () => {
    const items = [t(1, 'Current'), t(2, 'B')]
    expect(ids(arrange(items, 'current', new Set()))).toEqual([2, 1])
  })

  it('compares artists case- and whitespace-insensitively', () => {
    const items = [t(1, ' abba '), t(2, 'Queen')]
    expect(ids(arrange(items, 'abba', new Set()))).toEqual([2, 1])
  })

  it('pushes recently played songs later', () => {
    const items = [t(1, 'A'), t(2, 'B'), t(3, 'C')]
    expect(ids(arrange(items, '', new Set([1])))).toEqual([2, 3, 1])
  })

  it('prefers a different artist over avoiding a recent song', () => {
    // only song 2 has a different artist than the previous one, and it was played recently
    const items = [t(1, 'A'), t(2, 'B')]
    expect(ids(arrange(items, 'a', new Set([2])))).toEqual([2, 1])
  })

  it('falls back to shuffle order when every song is by the same artist', () => {
    const items = [t(1, 'A'), t(2, 'A'), t(3, 'A')]
    expect(ids(arrange(items, 'a', new Set([1])))).toEqual([1, 2, 3])
  })

  it('treats missing artists as one (empty) artist', () => {
    const items = [t(1, null), t(2, null), t(3, 'B')]
    expect(ids(arrange(items, '', new Set()))).toEqual([3, 1, 2])
  })

  it('returns every item exactly once and leaves the input alone', () => {
    const items = Array.from({ length: 20 }, (_, i) => t(i, `artist ${i % 3}`))
    const copy = items.slice()
    const out = arrange(items, 'artist 0', new Set([4, 5, 6]))
    expect(items).toEqual(copy)
    expect(ids(out).sort((a, b) => a - b)).toEqual(ids(items))
  })
})

describe('smart-shuffle planMoves', () => {
  it('produces no moves when the order already matches', () => {
    const q = [t(1, 'A'), t(2, 'B')]
    expect(planMoves(q, q.slice(), 5, 10)).toEqual([])
  })

  it('turns the upcoming songs into the target order at the right queue offset', () => {
    const before = [t(0, 'X'), t(1, 'A'), t(2, 'A'), t(3, 'B'), t(4, 'A'), t(5, 'C')]
    const base = 1
    const upcoming = before.slice(base)
    const target = arrange(upcoming, 'x', new Set())
    const moves = planMoves(upcoming, target, base, 10)
    expect(moves.every(([from, to]) => from >= base && to >= base)).toBe(true)
    expect(ids(applyMoves(before, moves))).toEqual([0, ...ids(target)])
  })

  it('stops after maxMoves steps', () => {
    const upcoming = [t(1, 'A'), t(2, 'B'), t(3, 'C'), t(4, 'D')]
    const target = upcoming.slice().reverse()
    expect(planMoves(upcoming, target, 0, 2)).toHaveLength(2)
    expect(ids(applyMoves(upcoming, planMoves(upcoming, target, 0, 10)))).toEqual([4, 3, 2, 1])
  })
})
