import { describe, expect, it } from 'vitest'
import {
  BACKOFF_BASE_MS, BACKOFF_MAX_MS, backoffMs, BATCH_SIZE, classify, emptyRetry, enqueue, isQueuedListen,
  MAX_QUEUE, nextBatch, settle, wake, type QueuedListen,
} from './queue'

const L = (n: number): QueuedListen => ({ listenedAt: 1_700_000_000 + n, meta: { artist: `A${n}`, title: `T${n}` } })
const range = (a: number, b: number) => Array.from({ length: b - a }, (_, i) => L(a + i))
const at = (xs: QueuedListen[]) => xs.map((l) => l.listenedAt - 1_700_000_000)

describe('enqueue', () => {
  it('appends in order and skips duplicates', () => {
    let s = enqueue(emptyRetry(), [L(1), L(2)])
    s = enqueue(s, [L(2), L(3)])
    expect(at(s.pending)).toEqual([1, 2, 3])
  })
  it('drops the oldest past the limit and counts them', () => {
    const s = enqueue(enqueue(emptyRetry(), range(0, 4), 5), range(4, 8), 5)
    expect(at(s.pending)).toEqual([3, 4, 5, 6, 7])
    expect(s.dropped).toBe(3)
  })
  it('holds 5000 listens, then drops the oldest to keep the newest', () => {
    expect(MAX_QUEUE).toBe(5000)
    const full = enqueue(emptyRetry(), range(0, MAX_QUEUE))
    expect(full.pending).toHaveLength(MAX_QUEUE)
    expect(full.dropped).toBe(0)
    const s = enqueue(full, [L(MAX_QUEUE)])
    expect(s.pending).toHaveLength(MAX_QUEUE)
    expect(at(s.pending.slice(0, 1))).toEqual([1])
    expect(at(s.pending.slice(-1))).toEqual([MAX_QUEUE])
    expect(s.dropped).toBe(1)
  })
  it('does not change the input state', () => {
    const s = emptyRetry([L(1)])
    enqueue(s, [L(2)])
    expect(at(s.pending)).toEqual([1])
  })
})

describe('classify', () => {
  it.each([
    [200, 'ok'], [204, 'ok'],
    [null, 'retry'], [408, 'retry'], [429, 'retry'], [500, 'retry'], [503, 'retry'],
    [401, 'auth'], [403, 'auth'],
    [400, 'reject'], [413, 'reject'],
  ] as const)('%s -> %s', (status, out) => expect(classify(status)).toBe(out))
})

describe('backoffMs', () => {
  it('doubles from 30 s and stops at 30 min', () => {
    expect(backoffMs(0)).toBe(0)
    expect(backoffMs(1)).toBe(BACKOFF_BASE_MS)
    expect(backoffMs(2)).toBe(2 * BACKOFF_BASE_MS)
    expect(backoffMs(3)).toBe(4 * BACKOFF_BASE_MS)
    expect(backoffMs(20)).toBe(BACKOFF_MAX_MS)
  })
})

describe('offline retry flow', () => {
  it('keeps listens through failures and sends them once back online', () => {
    let s = enqueue(emptyRetry(), [L(1), L(2)])
    let now = 0

    // offline: the attempt fails, the listens stay, and the next try waits
    let batch = nextBatch(s, now)
    expect(at(batch)).toEqual([1, 2])
    s = settle(s, batch, classify(null), now)
    expect(at(s.pending)).toEqual([1, 2])
    expect(nextBatch(s, now + BACKOFF_BASE_MS - 1)).toEqual([])

    // a listen played while offline joins the queue
    s = enqueue(s, [L(3)])
    batch = nextBatch(s, now + BACKOFF_BASE_MS)
    s = settle(s, batch, 'retry', (now += BACKOFF_BASE_MS))
    expect(s.attempts).toBe(2)
    expect(s.nextAttemptAt).toBe(now + 2 * BACKOFF_BASE_MS)

    // the network comes back: no waiting for the backoff
    s = wake(s)
    batch = nextBatch(s, now)
    expect(at(batch)).toEqual([1, 2, 3])
    s = settle(s, batch, 'ok', now)
    expect(s.pending).toEqual([])
    expect(s.attempts).toBe(0)
  })

  it('keeps listens queued while a batch is in flight', () => {
    let s = enqueue(emptyRetry(), [L(1)])
    const batch = nextBatch(s, 0)
    s = enqueue(s, [L(2)])
    s = settle(s, batch, 'ok', 0)
    expect(at(s.pending)).toEqual([2])
  })

  it('sends at most one batch at a time', () => {
    const s = enqueue(emptyRetry(), range(0, BATCH_SIZE + 10))
    expect(nextBatch(s, 0)).toHaveLength(BATCH_SIZE)
  })

  it('pauses on a refused token without losing anything', () => {
    let s = enqueue(emptyRetry(), [L(1)])
    s = settle(s, nextBatch(s, 0), 'auth', 0)
    expect(s.blocked).toBe(true)
    expect(nextBatch(wake(s), 1e12)).toEqual([])
    expect(at(s.pending)).toEqual([1])
  })

  it('finds and drops only the listen the server rejects', () => {
    let s = enqueue(emptyRetry(), [L(1), L(2), L(3)])
    s = settle(s, nextBatch(s, 0), 'reject', 0)
    expect(s.split).toBe(true)
    expect(at(s.pending)).toEqual([1, 2, 3])

    s = settle(s, nextBatch(s, 0), 'ok', 0) // 1 is fine
    const bad = nextBatch(s, 0)
    expect(at(bad)).toEqual([2])
    s = settle(s, bad, 'reject', 0) // 2 is the bad one
    expect(s.dropped).toBe(1)
    s = settle(s, nextBatch(s, 0), 'ok', 0) // 3 is fine
    expect(s.pending).toEqual([])
    expect(s.split).toBe(false)
  })
})

describe('isQueuedListen', () => {
  it('accepts stored listens and refuses junk', () => {
    expect(isQueuedListen(L(1))).toBe(true)
    for (const v of [null, 1, 'x', {}, { listenedAt: 0, meta: { artist: 'a', title: 't' } }, { listenedAt: 5, meta: { artist: '', title: 't' } }, { listenedAt: 5 }])
      expect(isQueuedListen(v)).toBe(false)
  })
})
