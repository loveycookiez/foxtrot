/**
 * Shared helper for the auto-discovered registries (themes, layouts, visualizers, fullscreen
 * styles, plugins). Each registry calls `import.meta.glob(..., { eager: true })` and passes the
 * modules here. Invalid or duplicate entries are skipped with a console warning, never thrown,
 * so one broken preset file cannot take the app down.
 */
export interface Identified { id: string; name: string; order?: number }

const ID_RE = /^[a-z0-9][a-z0-9-]*$/

export function collect<T extends Identified>(
  kind: string,
  modules: Record<string, unknown>,
  pick: (mod: Record<string, unknown>, path: string) => T | undefined = (m) => m.default as T | undefined,
  validate?: (item: T, path: string) => string | null,
): T[] {
  const out: T[] = []
  const seen = new Set<string>()
  for (const [path, mod] of Object.entries(modules)) {
    let item: T | undefined
    try { item = pick(mod as Record<string, unknown>, path) } catch (e) { console.warn(`[${kind}] ${path}: failed to load`, e); continue }
    if (!item || typeof item !== 'object') { console.warn(`[${kind}] ${path}: no default export, skipped`); continue }
    if (typeof item.id !== 'string' || !ID_RE.test(item.id)) { console.warn(`[${kind}] ${path}: invalid id ${JSON.stringify(item.id)} (use kebab-case), skipped`); continue }
    if (seen.has(item.id)) { console.warn(`[${kind}] ${path}: duplicate id "${item.id}", skipped`); continue }
    const err = validate?.(item, path)
    if (err) { console.warn(`[${kind}] ${path}: ${err}, skipped`); continue }
    seen.add(item.id)
    out.push(item)
  }
  return out.sort((a, b) => (a.order ?? 100) - (b.order ?? 100) || a.name.localeCompare(b.name))
}
