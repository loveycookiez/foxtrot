import type { DownloadRequest, YtVideo } from '../api/types'

/** "3 days ago" style date for an ISO timestamp; empty when unknown. */
export function relDate(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return ''
  const t = Date.parse(iso)
  if (!Number.isFinite(t)) return ''
  const m = Math.max(0, now - t) / 60000
  if (m < 60) return 'just now'
  if (m < 1440) return `${Math.floor(m / 60)}h ago`
  const d = Math.floor(m / 1440)
  if (d < 7) return d === 1 ? 'yesterday' : `${d} days ago`
  if (d < 31) return `${Math.floor(d / 7)}w ago`
  if (d < 365) return `${Math.floor(d / 30)} mo ago`
  return `${Math.floor(d / 365)}y ago`
}

/** Download request that fetches exactly this video, with the parsed names as tags. */
export function videoRequest(v: YtVideo): DownloadRequest {
  return {
    track: {
      title: v.trackTitle || v.title, artist: v.artist || v.channelTitle, album: null, albumArtist: null, year: null, trackNo: null, genre: null,
      durationMs: v.durationMs, isrc: null, coverUrl: v.thumbnail, origin: 'youtube', audioUrl: null, existingTrackId: null,
    },
    addToPlaylist: null,
    forceUrl: v.url,
  }
}

/** Case-insensitive title filter. */
export function filterByTitle<T extends { title: string }>(items: T[], q: string): T[] {
  const s = q.trim().toLowerCase()
  return s ? items.filter((i) => i.title.toLowerCase().includes(s)) : items
}
