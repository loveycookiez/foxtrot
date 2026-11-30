import type { Playlist } from '../../api'
import { hash } from '../../util/format'

export type SleeveKind = 'most' | 'recent' | 'fav' | 'never' | 'rules'

/** Which designed sleeve a smart playlist gets (rule-based, so a renamed "Favorites" still looks right). */
export function smartKind(p: Pick<Playlist, 'smartRules' | 'name'>): SleeveKind | null {
  const r = p.smartRules
  if (!r) return null
  const f = r.rules.map((x) => x.field)
  if (r.rules.length === 1) {
    const x = r.rules[0]
    if (x.field === 'favorite' && x.value === true) return 'fav'
    if (x.field === 'playCount' && x.op === 'is' && Number(x.value) === 0) return 'never'
    if (x.field === 'addedDaysAgo') return 'recent'
    if (x.field === 'playCount' && r.sort === 'playCount') return 'most'
  }
  if (r.sort === 'playCount' && f.includes('playCount') && r.rules.length === 1) return 'most'
  const n = p.name.toLowerCase()
  if (r.rules.length <= 1) {
    if (/most played|top played/.test(n)) return 'most'
    if (/recent.*add|new/.test(n)) return 'recent'
    if (/favou?rite|loved/.test(n)) return 'fav'
    if (/never played|unplayed/.test(n)) return 'never'
  }
  return 'rules'
}

export const TONES = ['tc', 'te', 'td', 'tb'] as const
export const NEUTRALS = ['n1', 'n2', 'n3'] as const

export function toneFor(seed: string): (typeof TONES)[number] {
  return TONES[hash(seed || '?') % TONES.length]
}

export interface FitLine { t: string; size: number; len: number }

/** Greedy word wrap into at most `maxLines` lines, each sized to fill `width` (viewBox units). */
export function fitLines(name: string, width: number, maxLines: number, maxSize: number, minSize = 6): FitLine[] {
  const words = (name || '').trim().toUpperCase().split(/\s+/).filter(Boolean)
  if (!words.length) return []
  const total = words.join(' ').length
  const per = Math.max(4, Math.ceil(total / maxLines))
  const lines: string[] = []
  let cur = ''
  for (const w of words) {
    if (cur && (cur + ' ' + w).length > per && lines.length < maxLines - 1) { lines.push(cur); cur = w } else cur = cur ? cur + ' ' + w : w
  }
  if (cur) lines.push(cur)
  return lines.map((t) => {
    const size = Math.max(minSize, Math.min(maxSize, width / (Math.max(t.length, 2) * 0.62)))
    return { t, size, len: Math.min(width, t.length * size * 0.62) }
  })
}

export function initial(name: string): string {
  const m = (name || '').trim().match(/[\p{L}\p{N}]/u)
  return (m ? m[0] : '·').toUpperCase()
}
