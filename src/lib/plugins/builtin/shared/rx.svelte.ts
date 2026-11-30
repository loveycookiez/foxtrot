/** A tiny reactive box so plain `.ts` plugin files can share state with their Svelte components. */
export interface Rx<T> { value: T }

export function rx<T>(init: T): Rx<T> {
  let v = $state.raw(init)
  return {
    get value() { return v },
    set value(n: T) { v = n },
  }
}
