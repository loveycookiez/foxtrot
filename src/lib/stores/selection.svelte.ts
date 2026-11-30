/** Multi-select helper for lists keyed by numeric id (shift / ctrl semantics). */
export class Selection {
  ids = $state.raw<Set<number>>(new Set())
  anchor = $state(-1)

  has(id: number) { return this.ids.has(id) }
  get size() { return this.ids.size }
  clear() { this.ids = new Set(); this.anchor = -1 }
  set(ids: number[]) { this.ids = new Set(ids) }

  click(index: number, order: number[], e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) {
    const id = order[index]
    if (e.shiftKey && this.anchor >= 0) {
      const [a, b] = [Math.min(this.anchor, index), Math.max(this.anchor, index)]
      const next = e.ctrlKey || e.metaKey ? new Set(this.ids) : new Set<number>()
      for (let i = a; i <= b; i++) next.add(order[i])
      this.ids = next
    } else if (e.ctrlKey || e.metaKey) {
      const next = new Set(this.ids)
      if (!next.delete(id)) next.add(id)
      this.ids = next
      this.anchor = index
    } else {
      this.ids = new Set([id])
      this.anchor = index
    }
  }

  selectAll(order: number[]) { this.ids = new Set(order) }
}
