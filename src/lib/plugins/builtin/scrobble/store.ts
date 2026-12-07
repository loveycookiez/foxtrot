/**
 * Where unsent listens are kept: their own localStorage key. Plugin storage (api.storage) is part
 * of the app settings, and a long offline backlog there would make every settings save heavier.
 */
import { isQueuedListen, type QueuedListen } from './queue'

export const QUEUE_KEY = 'foxtrot.scrobble.queue'

/** The usable listens in a stored (so untrusted) value. */
export const readListens = (v: unknown): QueuedListen[] => (Array.isArray(v) ? v.filter(isQueuedListen) : [])

export function loadQueue(): QueuedListen[] {
  try { return readListens(JSON.parse(localStorage.getItem(QUEUE_KEY) ?? '[]')) }
  catch (e) { console.warn('[plugin scrobble] could not read the saved queue', e); return [] }
}

/** False when the queue could not be saved (storage full or unavailable). */
export function saveQueue(pending: QueuedListen[]): boolean {
  try {
    if (pending.length) localStorage.setItem(QUEUE_KEY, JSON.stringify(pending))
    else localStorage.removeItem(QUEUE_KEY)
    return true
  } catch (e) { console.warn('[plugin scrobble] could not save the queue', e); return false }
}
