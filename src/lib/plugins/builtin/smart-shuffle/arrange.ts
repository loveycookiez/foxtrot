/** Pure ordering logic for the smart-shuffle plugin (kept apart so it can be unit-tested). */

export interface ShuffleItem { id: number; artist?: string | null }

export const norm = (a: string | null | undefined) => (a ?? '').trim().toLowerCase()

/**
 * Greedy stable arrangement of `items`: at each step take the first song (in shuffle order)
 * whose artist differs from the previous one and that wasn't played recently; failing that,
 * the first with a different artist; failing that, the next one.
 */
export function arrange<T extends ShuffleItem>(items: T[], prevArtist: string, recentSet: Set<number>): T[] {
  const rest = items.slice()
  const out: T[] = []
  let prev = prevArtist
  while (rest.length) {
    let i = rest.findIndex((t) => norm(t.artist) !== prev && !recentSet.has(t.id))
    if (i < 0) i = rest.findIndex((t) => norm(t.artist) !== prev)
    if (i < 0) i = 0
    const [t] = rest.splice(i, 1)
    out.push(t)
    prev = norm(t.artist)
  }
  return out
}

/**
 * The `queueMove(from, to)` steps (absolute queue indexes, `base` = index of `upcoming[0]`)
 * that turn `upcoming` into `target`, at most `maxMoves` of them.
 */
export function planMoves<T>(upcoming: T[], target: T[], base: number, maxMoves: number): [number, number][] {
  const local = upcoming.slice()
  const moves: [number, number][] = []
  for (let i = 0; i < target.length && moves.length < maxMoves; i++) {
    if (local[i] === target[i]) continue
    const j = local.indexOf(target[i], i)
    if (j < 0) break
    moves.push([base + j, base + i])
    local.splice(i, 0, local.splice(j, 1)[0])
  }
  return moves
}
