import { activeAppearance } from './registry'

const STYLE_ID = 'foxtrot-skin'

/** Skin CSS with `{skin}` replaced by the attribute selector that only matches while the skin is active. */
export function skinCss(id: string, css: string | undefined): string {
  return css ? css.split('{skin}').join(`:root[data-skin="${id}"]`) : ''
}

/** Call once from a root component's script (it registers an effect). Sets `data-skin` on <html> and injects the skin CSS. */
export function startSkinManager() {
  const root = document.documentElement
  let style = document.getElementById(STYLE_ID) as HTMLStyleElement | null
  if (!style) {
    style = document.createElement('style')
    style.id = STYLE_ID
    document.head.appendChild(style)
  }
  $effect(() => {
    const a = activeAppearance()
    root.dataset.skin = a?.id ?? 'default'
    style!.textContent = a ? skinCss(a.id, a.css) : ''
  })
}
