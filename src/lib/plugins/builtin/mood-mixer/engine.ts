import type { Track } from '../../../api'

export type MoodId = 'chill' | 'energetic' | 'sad' | 'focus'

export interface Mood {
  id: MoodId
  label: string
  blurb: string
  /** Hue used for the chip tint. */
  hue: number
  genres: RegExp
  /** Words in title/album that hint at the mood. */
  words: RegExp
}

export const MOODS: readonly Mood[] = [
  {
    id: 'chill', label: 'Chill', blurb: 'Soft, warm, unhurried', hue: 190,
    genres: /chill|lo-?fi|ambient|downtempo|acoustic|bossa|soul|r&b|rnb|folk|indie|jazz|easy|trip|dream|soft|new age/i,
    words: /chill|calm|easy|slow|sunday|lazy|lullaby|dream|breeze|ocean|rain|coffee|acoustic/i,
  },
  {
    id: 'energetic', label: 'Energetic', blurb: 'Loud, fast, fired up', hue: 18,
    genres: /dance|edm|house|techno|trance|drum|dnb|bass|electro|rock|punk|metal|hip.?hop|rap|trap|pop|disco|funk|hardstyle|reggaeton|latin|k-?pop/i,
    words: /fire|run|power|fast|jump|party|dance|up|go|wild|rage|energy|boom|beat|night out|turn up|remix|club/i,
  },
  {
    id: 'sad', label: 'Sad', blurb: 'Slow, tender, a bit blue', hue: 250,
    genres: /blues|ballad|singer|songwriter|acoustic|folk|piano|emo|sad|slowcore|classical|soul|country|indie|shoegaze/i,
    words: /cry|tears?|sad|lonely|alone|goodbye|broken|rain|miss|blue|hurt|sorrow|grief|heartbreak|without you|last|gone|fade|lost|ghost|slow/i,
  },
  {
    id: 'focus', label: 'Focus', blurb: 'Steady, no distractions', hue: 140,
    genres: /instrumental|ambient|classical|piano|lo-?fi|study|focus|post.?rock|minimal|electronic|idm|downtempo|jazz|soundtrack|score|new age|chillhop|synthwave/i,
    words: /instrumental|study|focus|work|concentration|deep|flow|ambient|theme|score|suite|etude|prelude|nocturne/i,
  },
]

export function getMood(id: string): Mood {
  return MOODS.find((m) => m.id === id) ?? MOODS[0]
}

/** The mood that suits the hour best (a gentle suggestion, not a rule). */
export function suggestMood(date = new Date()): MoodId {
  const h = date.getHours()
  if (h >= 23 || h < 5) return 'chill'
  if (h < 9) return 'chill'
  if (h < 12) return 'focus'
  if (h < 17) return 'focus'
  if (h < 21) return 'energetic'
  return 'chill'
}

function hourBias(mood: MoodId, h: number): number {
  const night = h >= 22 || h < 6
  const morning = h >= 6 && h < 10
  const evening = h >= 17 && h < 22
  switch (mood) {
    case 'chill': return night ? 0.8 : morning ? 0.4 : 0
    case 'sad': return night ? 0.6 : evening ? 0.2 : 0
    case 'focus': return h >= 9 && h < 18 ? 0.5 : night ? -0.3 : 0
    case 'energetic': return evening ? 0.6 : night ? -0.9 : morning ? 0.2 : 0.3
  }
}

/** Scores one track for a mood. Higher = better fit. Purely local heuristics. */
export function scoreTrack(t: Track, mood: Mood, hour: number): number {
  const g = t.genre ?? ''
  const text = `${t.title} ${t.album ?? ''}`
  let s = 0
  if (g && mood.genres.test(g)) s += 3
  if (mood.words.test(text)) s += 1.2

  // "Tempo-ish": loudness and length are the best cheap proxies we have.
  const lufs = t.loudnessLufs
  if (lufs !== null && Number.isFinite(lufs)) {
    const loud = Math.max(-1, Math.min(1, (lufs + 12) / 6)) // -18 LUFS -> -1, -6 -> +1
    if (mood.id === 'energetic') s += loud * 1.6
    else if (mood.id === 'chill' || mood.id === 'sad') s -= loud * 1.1
    else if (mood.id === 'focus') s -= Math.abs(loud) * 0.4
  }
  const min = t.durationMs / 60000
  if (mood.id === 'energetic') s += min < 3.2 ? 0.5 : min > 6 ? -0.8 : 0
  else if (mood.id === 'sad') s += min >= 3.5 && min <= 6 ? 0.4 : 0
  else if (mood.id === 'focus') s += min >= 3 && min <= 9 ? 0.5 : min < 2 ? -0.7 : 0
  else if (mood.id === 'chill') s += min >= 3 ? 0.3 : 0

  // Familiarity helps (you like it), skipping hurts (you don't).
  s += Math.min(1.6, Math.log1p(t.playCount || 0) * 0.5)
  s -= Math.min(2.2, (t.skipCount || 0) * 0.45)
  if (t.favorite) s += 1.1

  // Not just played a moment ago.
  if (t.lastPlayed) {
    const hrs = (Date.now() - t.lastPlayed) / 3600000
    if (hrs < 2) s -= 1.5
    else if (hrs < 12) s -= 0.4
  }
  return s + hourBias(mood.id, hour)
}

/** Picks `count` tracks: score + a dash of randomness, at most `perArtist` per artist. */
export function buildMix(all: readonly Track[], moodId: MoodId, count: number, opts: { perArtist?: number; hour?: number; rand?: () => number } = {}): Track[] {
  const mood = getMood(moodId)
  const hour = opts.hour ?? new Date().getHours()
  const rand = opts.rand ?? Math.random
  const perArtist = opts.perArtist ?? 2
  const scored = all
    .filter((t) => t.durationMs > 20000)
    .map((t) => ({ t, v: scoreTrack(t, mood, hour) + rand() * 1.8 }))
    .sort((a, b) => b.v - a.v)

  const pool = scored.slice(0, Math.max(count * 3, 40))
  const out: Track[] = []
  const per = new Map<string, number>()
  const take = (limit: number) => {
    for (const { t } of pool) {
      if (out.length >= count) break
      if (out.includes(t)) continue
      const k = (t.artist || '').toLowerCase()
      if ((per.get(k) ?? 0) >= limit) continue
      per.set(k, (per.get(k) ?? 0) + 1)
      out.push(t)
    }
  }
  take(perArtist)
  if (out.length < count) take(perArtist + 2)
  if (out.length < count) take(99)

  // Light shuffle inside blocks of 4 so the very best songs do not all come first,
  // while the arc of the mix stays intact.
  for (let i = 0; i < out.length; i += 4) {
    const block = out.slice(i, i + 4)
    for (let j = block.length - 1; j > 0; j--) {
      const k = Math.floor(rand() * (j + 1))
      ;[block[j], block[k]] = [block[k], block[j]]
    }
    out.splice(i, block.length, ...block)
  }
  return out
}
