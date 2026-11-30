import type { Track } from '../../../api'
import { fmtDate, plural } from '../../../util/format'

export interface Fact {
  id: string
  /** Short heading, e.g. "Year". */
  kicker: string
  text: string
}

export interface FirstPlay { first: number; count: number }

const ordinal = (n: number) => {
  const s = ['th', 'st', 'nd', 'rd'], v = n % 100
  return n + (s[(v - 20) % 10] || s[v] || s[0])
}

/** Builds the list of fun facts for a track, all computed from local data. */
export function buildFacts(t: Track, all: readonly Track[], first: FirstPlay | null | undefined): Fact[] {
  const out: Fact[] = []
  const now = new Date()

  if (t.year && t.year > 1900 && t.year <= now.getFullYear() + 1) {
    const age = now.getFullYear() - t.year
    const era = Math.floor(t.year / 10) * 10
    out.push({
      id: 'year', kicker: 'Released',
      text: age <= 0 ? `Out in ${t.year}, practically brand new.` : `${t.year}: that is ${plural(age, 'year')} ago, straight from the ${era}s.`,
    })
  }

  if (t.album) {
    const siblings = all.filter((x) => x.album === t.album && (x.albumArtist ?? x.artist) === (t.albumArtist ?? t.artist))
    const mine = t.trackNo ? ` Track ${t.trackNo}` : ''
    out.push({
      id: 'album', kicker: 'From the album',
      text: `${t.album}.${mine}${siblings.length > 1 ? ` You own ${siblings.length} songs from it.` : ' Only this one made it into your library.'}`,
    })
  }

  const byArtist = all.filter((x) => x.artist === t.artist)
  if (byArtist.length > 1) {
    const total = byArtist.reduce((a, x) => a + x.playCount, 0)
    out.push({
      id: 'artist', kicker: t.artist,
      text: `${plural(byArtist.length, 'song')} in your library with ${plural(total, 'play')} between them.`,
    })
  }

  if (t.playCount > 0) {
    const ranked = all.filter((x) => x.playCount > 0).sort((a, b) => b.playCount - a.playCount)
    const rank = ranked.findIndex((x) => x.id === t.id) + 1
    out.push({
      id: 'plays', kicker: 'Play count',
      text: `Played ${plural(t.playCount, 'time')}${rank ? `, your ${ordinal(rank)} most played of ${all.length.toLocaleString()} songs` : ''}.`,
    })
    if (rank > 0 && rank <= 3) out.push({ id: 'podium', kicker: 'On the podium', text: rank === 1 ? 'This is your number one song. Respect.' : `Top ${rank} of everything you own.` })
  } else {
    out.push({ id: 'new', kicker: 'Fresh ears', text: 'You have never finished this one before. Enjoy the first listen.' })
  }

  if (first) {
    out.push({ id: 'first', kicker: 'First played', text: `${fmtDate(first.first)}. Since then it has come up ${plural(first.count, 'time')} in your history.` })
  } else if (t.addedAt) {
    out.push({ id: 'added', kicker: 'Added', text: `Joined your library on ${fmtDate(t.addedAt)}.` })
  }

  if (t.skipCount > 0 && t.playCount > 0) {
    const ratio = t.skipCount / (t.skipCount + t.playCount)
    if (ratio >= 0.35) out.push({ id: 'skips', kicker: 'Plot twist', text: `You have skipped it ${plural(t.skipCount, 'time')}, yet here we are.` })
  }

  if (t.durationMs > 0) {
    const min = t.durationMs / 60000
    const longer = all.filter((x) => x.durationMs > t.durationMs).length
    if (min >= 7) out.push({ id: 'long', kicker: 'Epic', text: `${Math.floor(min)} minutes long. Only ${plural(longer, 'song')} in your library run longer.` })
    else if (min < 2 && min > 0.3) out.push({ id: 'short', kicker: 'Quick one', text: `Over in ${Math.round(t.durationMs / 1000)} seconds. Blink and it is gone.` })
  }

  if (t.favorite) out.push({ id: 'fav', kicker: 'Favorite', text: 'One of the songs you hearted.' })
  if (t.bitrateKbps && t.format) out.push({ id: 'fmt', kicker: 'Under the hood', text: `${t.format.toUpperCase()}${t.bitrateKbps ? ` at ${t.bitrateKbps} kbps` : ''}.` })

  return out
}
