/**
 * Offline-safe submission queue. Pure functions, unit-tested in queue.test.ts.
 *
 * Every counted listen goes into `pending` first and leaves it only when the server accepted it
 * (or rejected it for good). Failures back off exponentially; going back online wakes the queue.
 * A bad token pauses the queue without losing anything until the settings change.
 */
import type { ListenMeta } from './rules'

export interface QueuedListen {
  /** Unix seconds. */
  listenedAt: number
  meta: ListenMeta
}

export interface RetryState {
  pending: QueuedListen[]
  /** Failed attempts in a row (network or server errors). */
  attempts: number
  /** Don't try before this time (ms since epoch); 0 = now. */
  nextAttemptAt: number
  /** The token was refused: wait for new settings. */
  blocked: boolean
  /** A batch was rejected: send one listen at a time to find the bad one. */
  split: boolean
  /** Listens given up on: queue overflow or rejected by the server. */
  dropped: number
}

export type Outcome = 'ok' | 'retry' | 'auth' | 'reject'

/**
 * Enough for weeks offline. At up to ~250 bytes a listen a full queue is about 1.2 MB, which is
 * why it has its own localStorage key (store.ts) instead of living in the app settings.
 */
export const MAX_QUEUE = 5000
export const BATCH_SIZE = 50
export const BACKOFF_BASE_MS = 30_000
export const BACKOFF_MAX_MS = 30 * 60_000

export const emptyRetry = (pending: QueuedListen[] = []): RetryState =>
  ({ pending, attempts: 0, nextAttemptAt: 0, blocked: false, split: false, dropped: 0 })

export const listenKey = (l: QueuedListen) => `${l.listenedAt}|${l.meta.artist}|${l.meta.title}`

/** Is this (possibly stored, so untrusted) value a usable queued listen? */
export function isQueuedListen(v: unknown): v is QueuedListen {
  const l = v as QueuedListen
  return !!l && typeof l === 'object' && Number.isFinite(l.listenedAt) && l.listenedAt > 0
    && !!l.meta && typeof l.meta.artist === 'string' && typeof l.meta.title === 'string'
    && l.meta.artist.length > 0 && l.meta.title.length > 0
}

/** Add listens (oldest first), skipping ones already queued. Past `max` the oldest are dropped. */
export function enqueue(s: RetryState, items: QueuedListen[], max = MAX_QUEUE): RetryState {
  const seen = new Set(s.pending.map(listenKey))
  const pending = s.pending.slice()
  for (const l of items) {
    const k = listenKey(l)
    if (seen.has(k)) continue
    seen.add(k)
    pending.push(l)
  }
  const over = Math.max(0, pending.length - max)
  return { ...s, pending: over ? pending.slice(over) : pending, dropped: s.dropped + over }
}

/** Put `older` listens (from an earlier run) in front of the queue, with the same limit. */
export function prepend(s: RetryState, older: QueuedListen[], max = MAX_QUEUE): RetryState {
  return enqueue({ ...s, pending: [] }, [...older, ...s.pending], max)
}

export function backoffMs(attempts: number): number {
  if (attempts <= 0) return 0
  return Math.min(BACKOFF_BASE_MS * 2 ** (attempts - 1), BACKOFF_MAX_MS)
}

/** HTTP status (null = network error or timeout) to what to do with the listens sent. */
export function classify(status: number | null): Outcome {
  if (status === null) return 'retry'
  if (status >= 200 && status < 300) return 'ok'
  if (status === 401 || status === 403) return 'auth'
  if (status === 408 || status === 429 || status >= 500) return 'retry'
  return 'reject'
}

/** The listens to send now (oldest first), or none while waiting, blocked or empty. */
export function nextBatch(s: RetryState, now: number, size = BATCH_SIZE): QueuedListen[] {
  if (s.blocked || now < s.nextAttemptAt) return []
  return s.pending.slice(0, s.split ? 1 : size)
}

/** Record how sending `sent` went. Listens queued meanwhile are kept. */
export function settle(s: RetryState, sent: QueuedListen[], outcome: Outcome, now: number): RetryState {
  const sentKeys = new Set(sent.map(listenKey))
  const without = () => s.pending.filter((l) => !sentKeys.has(listenKey(l)))
  switch (outcome) {
    case 'ok': {
      const pending = without()
      return { ...s, pending, attempts: 0, nextAttemptAt: 0, split: s.split && pending.length > 0 }
    }
    case 'retry': {
      const attempts = s.attempts + 1
      return { ...s, attempts, nextAttemptAt: now + backoffMs(attempts) }
    }
    case 'auth':
      return { ...s, blocked: true }
    case 'reject':
      // One bad listen fails the whole request: retry one at a time and drop only the bad one.
      if (sent.length > 1) return { ...s, split: true, attempts: 0, nextAttemptAt: 0 }
      {
        const pending = without()
        return { ...s, pending, dropped: s.dropped + (s.pending.length - pending.length), attempts: 0, nextAttemptAt: 0, split: s.split && pending.length > 0 }
      }
  }
}

/** Back online (or the user asked): try again right away. */
export function wake(s: RetryState): RetryState {
  return { ...s, nextAttemptAt: 0 }
}
