import { collect } from '../util/registry'
import type { PluginDefinition } from './types'

export * from './types'

const CATS = ['qol', 'fun', 'integration', 'stats']

/** Every plugin folder (`src/lib/plugins/<id>/index.ts`). */
export const pluginDefs: PluginDefinition[] = collect<PluginDefinition>(
  'plugins',
  { ...import.meta.glob('./*/index.ts', { eager: true }), ...import.meta.glob('./builtin/*.ts', { eager: true }) },
  undefined,
  (p, path) => {
    const parts = path.split('/')
    // Single-file builtins live in builtin/<id>.ts; everything else is <id>/index.ts.
    const folder = parts[1] === 'builtin' ? parts[2].replace(/.ts$/, '') : parts[1]
    if (folder !== p.id) return `id "${p.id}" must equal its folder name "${folder}"`
    if (typeof p.setup !== 'function') return 'missing setup()'
    if (!CATS.includes(p.category)) return `category must be one of ${CATS.join(', ')}`
    if (p.id.includes('--')) return 'id must not contain "--"'
    return null
  },
)

export function getPluginDef(id: string): PluginDefinition | undefined {
  return pluginDefs.find((p) => p.id === id)
}
