import { getContext, setContext } from 'svelte'

const KEY = Symbol('fs-host')

/** Provided by the fullscreen host to its style and kit components. */
export interface FsHost {
  /** Keep the controls visible while the pointer is over an element (pass true on enter, false on leave). */
  hold(on: boolean): void
}

export function setFsHost(h: FsHost) { setContext(KEY, h) }
export function getFsHost(): FsHost { return getContext<FsHost | undefined>(KEY) ?? { hold: () => {} } }

/**
 * Svelte action that keeps the fullscreen controls from auto-hiding while the element is hovered:
 *   const host = getFsHost()   // in the style script
 *   <div use:holdControls={host}>…</div>
 */
export function holdControls(node: HTMLElement, host: FsHost) {
  const on = () => host.hold(true)
  const off = () => host.hold(false)
  node.addEventListener('mouseenter', on)
  node.addEventListener('mouseleave', off)
  return { destroy() { node.removeEventListener('mouseenter', on); node.removeEventListener('mouseleave', off); host.hold(false) } }
}
