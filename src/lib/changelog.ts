import raw from '../../CHANGELOG.md?raw'

export interface ChangelogGroup { title: string; items: string[] }
export interface ChangelogEntry { version: string; date: string; groups: ChangelogGroup[] }

/** Parses `## <version> - <date>` sections with optional `### <group>` headings and `- ` bullets. */
export function parseChangelog(src: string): ChangelogEntry[] {
  const out: ChangelogEntry[] = []
  let entry: ChangelogEntry | null = null
  let group: ChangelogGroup | null = null
  for (const line of src.split(/\r?\n/)) {
    const h2 = /^##\s+(\S+)(?:\s+-\s+(.+))?\s*$/.exec(line)
    if (h2 && !line.startsWith('###')) { entry = { version: h2[1], date: (h2[2] ?? '').trim(), groups: [] }; group = null; out.push(entry); continue }
    if (!entry) continue
    const h3 = /^###\s+(.+?)\s*$/.exec(line)
    if (h3) { group = { title: h3[1], items: [] }; entry.groups.push(group); continue }
    const li = /^\s*[-*]\s+(.+?)\s*$/.exec(line)
    if (li) {
      if (!group) { group = { title: '', items: [] }; entry.groups.push(group) }
      group.items.push(li[1])
    }
  }
  return out
}

/** Numeric semver compare (ignores pre-release tags): <0 if a<b, 0 equal, >0 if a>b. */
export function cmpVersion(a: string, b: string): number {
  const p = (v: string) => v.replace(/^v/i, '').split(/[-+]/)[0].split('.').map((n) => parseInt(n, 10) || 0)
  const x = p(a), y = p(b)
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0)
    if (d) return d
  }
  return 0
}

export const changelog: ChangelogEntry[] = parseChangelog(raw).sort((a, b) => cmpVersion(b.version, a.version))

/** Entries newer than `previous` and not newer than `current`. */
export function changelogBetween(previous: string, current: string): ChangelogEntry[] {
  return changelog.filter((e) => cmpVersion(e.version, previous) > 0 && cmpVersion(e.version, current) <= 0)
}
