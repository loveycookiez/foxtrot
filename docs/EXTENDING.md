# Extending Foxtrot

Foxtrot has six registries that load files automatically: **themes**, **layouts**, **appearances**, **visualizers**, **fullscreen styles** and **plugins**. Each one uses Vite `import.meta.glob(..., { eager: true })`, so adding a file registers it. You never edit a list or an index.

| Registry | Add exactly this | Identity helper | Picked up by |
|---|---|---|---|
| Theme | `src/lib/themes/presets/<id>.ts` | `defineTheme` | `src/lib/themes/registry.ts` |
| Layout | `src/lib/layouts/presets/<id>.ts` | `defineLayout` | `src/lib/layouts/registry.ts` |
| Appearance | `src/lib/appearances/presets/<id>.ts` (+ `skins/<id>/` for its components) | `defineAppearance` | `src/lib/appearances/registry.ts` |
| Visualizer | `src/lib/visualizers/presets/<id>.ts` | `defineVisualizer` | `src/lib/visualizers/registry.ts` |
| Fullscreen style | `src/lib/fullscreen/styles/<id>.svelte` | `meta` export in `<script module>` | `src/lib/fullscreen/registry.ts` |
| Plugin | `src/lib/plugins/<id>/index.ts` (+ any files in that folder), or the single file `src/lib/plugins/builtin/<id>.ts` for bundled ones | `definePlugin` | `src/lib/plugins/registry.ts` |

## Rules for every contributor

1. **Stay in your folder.** Only add files under the folder of the registry you work on. Never edit shared files: `app.css`, `App.svelte`, stores, other presets, the registries, the host components, `api/*` or anything in `src-tauri/`. If you need a change there, describe it in your report.
2. **One file per preset** (a plugin is one folder). The file name is the id: `presets/neon-night.ts` has `id: 'neon-night'`.
3. **Helpers** for a theme, layout, visualizer or fullscreen style go in a sibling folder with the same name, for example `visualizers/presets/neon-night/shader.ts`. The globs only match files at the top level (`presets/*.ts`, `styles/*.svelte`), so helper files are never registered as presets. Plugins keep helpers inside their own folder.
4. **Ids** are kebab-case (`^[a-z0-9][a-z0-9-]*$`) and unique within their registry. Plugin ids must not contain `--`. An invalid or duplicate entry is skipped with a console warning (`[themes] ./presets/x.ts: ...`) and never crashes the app, so check the console.
5. **Style:** TypeScript, Svelte 5 runes (`$state`, `$derived`, `$props`, `$effect`), scoped `<style>`, icons from `@lucide/svelte`. Use the design tokens (`var(--surface)`, `var(--radius)`, ...) instead of literal colours, so your component follows every theme.
6. **No new dependencies.** Don't run `npm i` or `cargo add`. The available fonts are listed under Themes > Fonts.
7. **Both runtimes:** the code must work in the real Tauri app and in the browser mock (`npm run dev`, backed by `src/lib/api/mock.ts`). Check `isTauri` from `src/lib/api` when you have to tell them apart.
8. **Verify:** `npm run check` must report 0 errors and 0 warnings.

---

## Testing in the browser mock (QA URL params)

Run `npm run dev` and open `http://localhost:5173/` with any combination of these params:

| Param | Effect |
|---|---|
| `?theme=<id>` | Show this theme (it overrides the dark/light setting and is not saved). |
| `?layout=<id>` | Apply this layout preset (silently, without the Undo toast). |
| `?appearance=<id>` | Apply this appearance (theme + layout + skin components), silently. Applied before `layout` and `theme`. |
| `?fs` / `?fs=<styleId>` | Open the fullscreen player, optionally in a given style. |
| `?viz=<vizId>` / `?viz=off` | Select a visualizer and turn it on (also in the current fullscreen style), or turn it off. |
| `?lyrics=1` / `?lyrics=0` | Turn the fullscreen lyrics column on or off. |
| `?play` | The mock starts in the *playing* state, so the spectrum moves and the visualizers animate. |
| `?ytnoclient` | YouTube starts signed out with no Google client, as in a fresh install. Entering a client ID in Settings unlocks sign-in. |
| `?yterror` | YouTube feed and channel requests fail, to check the error states. |
| `?plugins=a,b` | Enable exactly these plugins. `?plugins=` with an empty value disables all of them. |
| `?fresh` | Ignore the stored layout and start from the defaults. |
| `?recapDate=YYYY-MM-DD` | Pretend it is that day for the Home page's year-end recap card (it shows in December and the first week of January). |
| `?mini` | Render the mini-player window. |
| `?overlay=<pluginId>[--<name>]` | Render a plugin's overlay window, as `api.openWindow()` would. |

When any of `theme`, `layout`, `appearance`, `fs`, `viz`, `plugins` or `fresh` is present, the layout starts from the defaults rather than localStorage, so screenshots are reproducible. Examples:

```
/?theme=daylight&layout=classic
/?fs=simple&viz=radial&play
/?fs=immersive&viz=wave&lyrics=1&play&theme=foxfire
/?plugins=now-playing-toast&play
```

The mock emits fake `player:spectrum` frames only while playing and the visualizer is on, and it has no cover art. Cover-based colours therefore fall back to the accent, and the palette is accent hue shifts.

---

## Themes

**File:** `src/lib/themes/presets/<id>.ts`

```ts
import { defineTheme } from '../types'

export default defineTheme({
  id: 'neon-night',
  name: 'Neon Night',
  description: 'Synthwave purples with hot pink glass.',
  mode: 'dark',                       // 'dark' | 'light'
  tags: ['retro', 'vivid'],           // optional, shown on the card
  order: 40,                          // optional gallery order (foxfire = 0, daylight = 1)
  accent: 'user',                     // 'user' (default): Settings accent / auto-from-cover applies
                                      // 'fixed': always use this theme's --accent-rgb
  preview: { bg: '#120822', surface: '#1f1036', text: '#f5e9ff', accent: '#ff3ea5' },
  fonts: { ui: 'outfit', display: 'space-grotesk', mono: 'jetbrains-mono' },
  tokens: {
    '--accent-rgb': '255 62 165',     // r g b triplet, no commas
    '--bg': '#120822',
    '--bg-2': '#180b2c',
    '--bg-3': '#211037',
    '--panel': 'rgb(30 14 52 / 0.72)',
    '--text': '#f5e9ff',
    '--text-2': '#c3a8e0',
    '--text-3': '#8a6fa8',
    '--radius-scale': '1.3',
  },
  extraCss: `
    {root} .page-title { text-shadow: 0 0 24px rgb(var(--accent-rgb) / 0.6); }
  `,
})
```

### How it is applied

- `src/lib/themes/manager.svelte.ts` writes one `<style id="foxtrot-theme">` containing `:root[data-theme="<id>"] { ...tokens, font stacks, color-scheme }` plus `extraCss`, and sets `data-theme` and `data-mode` on `<html>`. A theme switch cross-fades colours for about 400 ms (skipped with reduced motion).
- It runs in every window: main, mini player and plugin overlays.
- Any token you don't set falls back to the base value in `src/app.css`, which is the Foxfire dark look. **A light theme must set every colour token** (copy `daylight.ts` as a template). A dark theme can set only what differs (copy `foxfire.ts`).
- `extraCss`: every rule must start with `{root}`, which is replaced with `:root[data-theme="<id>"]`, so the CSS only applies while your theme is active. It already beats component styles (`:root[data-theme=x] .foo` is more specific than Svelte's `.foo.svelte-hash`). Use it for things tokens can't express, such as textures, text shadows, uppercase headings or a different scrollbar. Keep it short, and never target `*` with expensive filters.
- **Accent:** by default the user's Settings choice applies on top of your theme ("Auto" extracts it from the cover art and falls back to your `--accent-rgb`). Set `accent: 'fixed'` when the theme only works with its own accent (monochrome, high contrast, retro palettes).
- **Persistence:** the selected preset ids live in `settings.uiLayout.themeDark` and `.themeLight`. `settings.theme` is still `'dark' | 'light' | 'system'`, and System follows Windows, switching between the dark and light picks.

### Token reference

All of these are CSS custom properties on `:root`. Values are plain CSS.

| Group | Tokens | Notes |
|---|---|---|
| Accent | `--accent-rgb`, `--accent-2`, `--on-accent` | `--accent`, `--accent-soft` (16%), `--accent-glow` (35%) are derived from `--accent-rgb`: don't set those. `--on-accent` is the text colour on accent buttons. |
| Background | `--bg`, `--bg-2`, `--bg-3`, `--app-bg`, `--app-glow` | `--bg` is the window, `--bg-2` raised (menus, selects), `--bg-3` higher. `--app-bg` is the main window background (default: an accent glow over `--bg`). Set it to a gradient or an image for a bigger overhaul. |
| Surfaces | `--panel`, `--surface`, `--surface-2`, `--surface-3`, `--hover`, `--menu-bg`, `--scrim`, `--tooltip-bg`, `--border`, `--border-strong` | `--panel` is the translucent glass for the bars and panels. `--surface*` are subtle fills (cards, inputs, buttons) in increasing strength. `--scrim` is behind modals. |
| Chrome regions | `--titlebar-bg`, `--titlebar-border`, `--sidebar-bg`, `--sidebar-border`, `--sidebar-active-bg`, `--sidebar-active-fg`, `--rightpanel-bg`, `--playerbar-bg`, `--playerbar-border`, `--card-bg`, `--card-border`, `--input-bg`, `--play-bg`, `--play-fg`, `--close-hover` | Default to the generic tokens above. Set them to give regions distinct looks (for example a solid sidebar with a glass player bar). `--play-*` is the big round play button. |
| Text | `--text`, `--text-2`, `--text-3` | Primary, secondary, tertiary/dim. |
| Status | `--danger`, `--success`, `--warn`, `--on-danger` | |
| Shape | `--radius-scale`, `--radius-xs`, `--radius-sm`, `--radius-md`, `--radius`, `--radius-lg`, `--radius-xl`, `--radius-pill`, `--radius-btn`, `--radius-cover`, `--border-w` | `--radius-scale` rounds everything at once: `0` = square, `1` = default, `1.5` = extra round. Default sizes are 6, 8, 10, 12, 18 and 24 px. `--radius-btn` defaults to pill. `--border-w` is the width of card and input borders (try `2px` for a brutalist look). |
| Depth | `--shadow`, `--shadow-sm`, `--shadow-lg`, `--shadow-cover`, `--cover-shadow`, `--blur`, `--blur-strong`, `--saturate` | `--blur` (24px) and `--blur-strong` (30px) are the backdrop blurs of the glass panels. Set them to `0px` for flat, solid themes. `--saturate` is the backdrop saturation. |
| Type | `--font-ui`, `--font-display`, `--font-mono`, `--font-size`, `--line-height`, `--heading-weight`, `--display-weight`, `--heading-tracking`, `--display-tracking`, `--label-transform`, `--label-tracking`, `--font-features` | Prefer `fonts: {...}` over setting the families by hand. `--font-size` is the base (14px). `--display-*` styles page titles and big fullscreen titles. `--label-*` styles small section labels (uppercase by default). |
| Spacing | `--sp-1` to `--sp-6` (4/8/12/16/24/32), `--page-pad-y`, `--page-pad-x`, `--titlebar-h` | Layout density overrides these, so themes should rarely touch them. |
| Controls | `--focus-ring`, `--scrollbar-size`, `--scrollbar-thumb`, `--scrollbar-thumb-hover`, `--slider-track`, `--slider-thumb`, `--switch-off`, `--switch-knob` | `--focus-ring` is a full `outline` value (`2px solid var(--accent)`). |
| Motion | `--ease`, `--t` | The default easing and transition time (180ms). |

Read-only tokens (set by layouts, don't set them in a theme): `--row-h`, `--player-h`, `--cover-scale`, `--card-min`, `--page-max`, `--page-ml`, `--font-scale`, `--toast-bottom`.

**Fullscreen tokens.** The fullscreen player is always a dark stage. Its local tokens are declared on `.fs`: `--fs-bg`, `--fs-fg`, `--fs-fg-2`, `--fs-fg-3`, `--fs-hover`, `--fs-chip`, `--fs-track`, `--fs-play-bg`, `--fs-play-fg`. A theme can restyle them with `extraCss: '{root} .fs { --fs-bg: #000; }'`.

### Fonts

Reference fonts by key in `fonts: { ui, display, mono }`. The manager imports a font's CSS lazily, only when a theme that uses it is applied. Keys are defined in `src/lib/themes/fonts.ts`:

| Key | Font | Good for |
|---|---|---|
| `inter` | Inter Variable (default, always loaded) | UI |
| `system` | Segoe UI Variable / system-ui (no download) | native-feeling UI |
| `outfit` | Outfit Variable | round geometric UI or display |
| `space-grotesk` | Space Grotesk Variable | techy display |
| `fraunces` | Fraunces Variable (serif) | editorial / warm display |
| `jetbrains-mono` | JetBrains Mono Variable | terminal / hacker themes, mono |
| `press-start-2p` | Press Start 2P (8-bit pixel) | retro display only; use small sizes and short text |
| `noto-sans-jp` | Noto Sans JP Variable | Japanese and Latin, anime / city-pop themes |
| `serif` | Georgia / Cambria (system) | classic serif |
| `mono` | Cascadia Code / Consolas (system) | mono |

`press-start-2p` is very wide. Use it for `display` only, and consider `extraCss` to reduce the size of `.page-title`.

### Gallery card

The gallery in Settings > Appearance draws each card from `preview` (four colours) plus a live mini mock of the app rendered with your tokens (`.theme-scope` with inline tokens). Your fonts load when the gallery opens. Keep `preview` consistent with your tokens.

---

## Layouts

**File:** `src/lib/layouts/presets/<id>.ts`

```ts
import { PanelRight } from '@lucide/svelte'
import { defineLayout } from '../types'

export default defineLayout({
  id: 'studio',
  name: 'Studio',
  description: 'Sidebar on the right, queue always open, compact rows.',
  icon: PanelRight,
  order: 20,
  layout: {
    sidebarSide: 'right',
    rightOpen: true,
    rightTab: 'queue',
    density: 'compact',
    playerBarVariant: 'compact',
  },
})
```

`layout` is a `Partial<LayoutData>` without the personal fields (`themeDark`, `themeLight`, `plugins`, `pluginSettings`, `v`, `preset`). Applying a preset resets every **structural** key you leave out to the Classic default, so presets never inherit each other's quirks. **List** keys you leave out (`homeWidgets`, `columns`, `navOrder`, `sidebarSections`) keep the user's arrangement. Applying shows a toast with **Undo**, and every preset also gets a "Layout: <name>" command-palette entry.

| Key | Type / values | Default (Classic) |
|---|---|---|
| `navStyle` | `'sidebar'` \| `'tabs'` (a tab strip under the titlebar) | `'sidebar'` |
| `sidebarVisible` | boolean (hide it completely, useful with `tabs`) | `true` |
| `sidebarSide` | `'left'` \| `'right'` | `'left'` |
| `sidebarWidth` | 200 to 420 px | 248 |
| `sidebarCollapsed` | boolean (icon rail) | `false` |
| `sidebarSections` | order of `'nav'`, `'playlists'` | `['nav','playlists']` |
| `navOrder` | order of `home, search, library, downloads, stats, settings` | that order |
| `rightOpen` / `rightWidth` / `rightTab` | boolean / 260 to 620 px / `'queue'` \| `'lyrics'` \| `'info'` | `false` / 340 / `'queue'` |
| `playerBarPos` | `'bottom'` \| `'top'` | `'bottom'` |
| `playerBarVariant` | `'full'` (3 columns) \| `'compact'` (slim, 64px) \| `'floating'` (rounded dock over the content) | `'full'` |
| `playerBar` | transport alignment: `'center'` \| `'left'` | `'center'` |
| `contentMaxWidth` | px, 0 = unlimited | 1500 |
| `contentAlign` | `'center'` \| `'start'` | `'center'` |
| `density` | `'auto'` (follows the Settings switch) \| `'comfortable'` \| `'compact'` | `'auto'` |
| `coverScale` | 0.7 to 1.6 (cover card size) | 1 |
| `homeWidgets` | `{ id, visible }[]`, ids `continue, recent, added, top, playlists, suggestions` (+ `plugin:<pluginId>:<widgetId>`) | all visible |
| `columns` | `{ id, visible, width }[]`, ids `index, title, artist, album, genre, year, plays, added, format, duration` | see `defaultLayout()` |
| `fsStyle`, `fsLyrics`, `fsViz`, `vizStyle`, `vizEnabled`, `miniViz` | fullscreen and visualizer choices | `'immersive'`, `false`, `{immersive:true}`, `'bars'`, `true`, `false` |

Out-of-range values are clamped and unknown ids are dropped (`normalize()` in `src/lib/stores/layout.svelte.ts`). The Settings > Layout card draws a schematic straight from the resolved preset, so you don't need a preview image. Write a `description` that names what changes.

---

## Appearances (skins)

**File:** `src/lib/appearances/presets/<id>.ts` (+ a sibling folder `src/lib/appearances/skins/<id>/` for its components and CSS)

A theme only changes colours and fonts, and a layout preset only moves the same panels. An **appearance** goes further: it picks a theme for each mode and a layout preset, and may **replace the markup** of a few key surfaces and reword some texts. The stores, actions, router and keyboard shortcuts are shared, so a skin only changes markup and style. Anything a skin does not replace falls back to the default component.

```ts
import { defineAppearance } from '../types'
import MyBar from '../skins/my-skin/MyBar.svelte'
import css from '../skins/my-skin/my-skin.css?raw'

export default defineAppearance({
  id: 'my-skin',
  name: 'My skin',
  description: 'Say what physically changes.',
  order: 30,
  preview: { bg: '#fff', surface: '#eee', text: '#111', accent: '#f00', sketch: 'capsule' },  // gallery card
  themes: { dark: 'studio-dark', light: 'studio-light' },   // theme ids per mode (missing = keep the user's)
  layout: 'classic',                                          // layout preset id
  overrides: { sidebarWidth: 232, miniViz: false },          // LayoutData keys applied after the preset
  components: { PlayerBar: MyBar, TrackRow: MyRow, NavItem: MyNavItem },   // all optional
  rowHeight: { comfortable: 56, compact: 38 },                // track list rows, px
  words: { 'section.nav': 'Browse', 'bar.nothing': 'Not playing' },
  navIcons: { home: SomeLucideIcon },
  css,                                                        // every rule starts with {skin}
})
```

| Field | What it does |
|---|---|
| `themes` | Applied to `layout.themeDark` / `themeLight` (the mode must match). Put the skin's colours, fonts and bevels in themes, so the user can still switch themes inside a skin. |
| `layout`, `overrides` | Applied like a layout preset (structural keys reset to the preset, list keys kept), then `overrides`. |
| `components.PlayerBar` | Replaces the whole player bar. Build it from `components/playerbar/`: `BarModel` (width tiers, plugin slots, the user's button order), `fitSlot` (plugin chip fitting) and `BarRight.svelte` (the right-hand buttons, optionally with captions). Put `m.tier` on the bar element and bind its width to `m.width`; the narrow-window rules for the shared parts hang off those classes. Seek, volume and transport use the stores (`playerStore`). |
| `components.TrackRow` | Renders the cells of one row (`TrackRowProps`: track, index, visible `cols`, `current`, `playing`, `dense`, `artistInTitle`). One root element per column, in the order of `cols`; the row's grid already has one track per column. Selection, drag and drop, double click, the context menu, keyboard navigation and virtual scrolling stay in `TrackTable`. |
| `components.NavItem` | Renders the inside of each sidebar button (`NavItemProps`: id, label, icon, active, collapsed, badge, index). Routing, drag to reorder and the collapsed rail stay in `Sidebar`. Show the `badge` for `downloads`. |
| `components.Sidebar` | Replaces the whole sidebar. Rarely needed. |
| `rowHeight` | Track list row height (default 48 / 34). Rows are virtualised, so every row has exactly this height. |
| `words` | Reworded texts (`WordKey` in `types.ts`: nav labels, section titles, "nothing playing", queue/lyrics captions). Read them with `word(key, fallback)` from `appearances/registry`. |
| `navIcons` | Icon per nav id. |
| `css` | Global CSS for what components cannot express (the seek bar, the table header, the sidebar frame). Every rule must start with `{skin}`, replaced by `:root[data-skin="<id>"]`. It is injected only while the skin is active and beats scoped component styles. Import it from a sibling file with `?raw`. |

Rules for skin components: use design tokens, never hard-coded colours; keep every control reachable (the same `aria-label`s as the default, so shortcuts hints, plugin buttons and tests keep working); never navigate or play on your own, call the stores and actions; keep the default's width behaviour (no horizontal scrolling at 760 px and below). Persistence: the id lives in `layout.appearance` (`normalize` keeps old data loading: missing means `default`, and an id of a removed skin renders as the default). Apply with `applyAppearance(id)` (it shows a toast with **Undo**); every appearance also gets an "Appearance: <name>" command-palette entry and a card in Settings > Appearance. QA: `/?appearance=<id>`.

The reference material and rules for the shipped skins (Deck, Studio) are in `APPEARANCES.local.md` (local, not committed): real designs by people (Winamp 2, Technics, Sony Discman, iPod, Apple HIG, iTunes, Braun), what to take from them and what to avoid.

---

## Visualizers

**File:** `src/lib/visualizers/presets/<id>.ts`

```ts
import { defineVisualizer } from '../types'
import { sample, alphaCache } from '../util'

export default defineVisualizer({
  id: 'pulse-dots',
  name: 'Pulse dots',
  description: 'A grid of dots that swell with the bass.',
  placement: 'strip',          // 'strip' (band along the bottom, default) | 'ring' (around the cover) | 'backdrop' (full background)
  order: 30,
  create(ctx) {
    // allocate everything ONCE here
    const col = alphaCache()
    const N = 32
    return {
      render(f, g, w, h) {
        const r0 = Math.min(w / N, h) * 0.3
        for (let i = 0; i < N; i++) {
          const v = sample(f.bands, i, N)
          g.fillStyle = col(f.colors.accentRgb, 0.3 + v * 0.7)
          g.beginPath()
          g.arc((i + 0.5) * (w / N), h / 2, r0 * (0.4 + v + f.beatPulse * 0.3), 0, Math.PI * 2)
          g.fill()
        }
      },
      resize(w, h, dpr) { /* rebuild size-dependent caches */ },
      destroy() { /* free GL objects, offscreen canvases */ },
    }
  },
})
```

The host is `src/lib/components/Visualizer.svelte`. It owns the canvas and DPR scaling, the rAF loop (paused when off-screen, when the window is hidden, or when idle), the refcounted `player_set_visualizer` subscription, smoothing, adaptive gain, falling peaks, beat detection and colour lookup. If a preset throws, the host falls back to `bars` and logs the error. Your preset only draws.

### `VizFrame` (one object, reused every frame)

| Field | Meaning |
|---|---|
| `bands: Float32Array(64)` | Log-spaced bands, bass first, smoothed (fast attack, slow release) and auto-gained, 0..1. |
| `peaks: Float32Array(64)` | Falling peak per band, always >= `bands[i]`. |
| `bass`, `mid`, `treble` | Averages of bands 0-5, 6-29 and 30-63. |
| `energy` | Mean of all bands. |
| `beat` | `true` on the single frame of a bass onset (at most about 5 per second). |
| `beatPulse` | 1 right after a beat, decaying to 0 over 300 ms. |
| `time`, `dt` | Seconds since creation; ms since the last frame (clamped to 64). |
| `playing` | Audio is playing and frames are arriving (bands decay to 0 otherwise). |
| `colors` | `accent`, `accent2`, `bg`, `text`, `palette[]` (CSS strings), `accentRgb`, `accent2Rgb`, `paletteRgb[]` (0..255 tuples), `version` (increments when any colour changes). The palette comes from the cover art, or from accent hue shifts when there is no cover. |
| `mini`, `reducedMotion`, `dpr` | Tiny slot (player bar)? User prefers reduced motion? Backing-store scale. |

`render(frame, g, w, h)`: `g` is a 2D context already transformed by DPR, so draw in CSS pixels `0..w × 0..h`. The canvas is cleared before each call unless the preset sets `autoClear: false` (for trails: paint a translucent `colors.bg` rectangle yourself).

### Performance rules (strict)

- **No allocations per frame.** Don't create arrays, objects, closures, `new Path2D` or template-string colours inside `render`. Preallocate typed arrays in `create`, and use `alphaCache()` for `rgba()` strings.
- **Cache gradients** and rebuild them only when `f.colors.version` or the size changes (see `bars.ts`).
- **Never** call `getComputedStyle`, read the DOM, `await`, or subscribe to anything. Everything you need is in the frame.
- Keep the draw cost about 1-2 ms at 1080p. Use at most a few hundred path operations, and batch fills of the same style into one path when you can.
- Respect `f.reducedMotion`: no spinning, strobing or flashing on `beat`.
- When the bands are flat (`!f.playing`), draw a calm idle state rather than nothing.
- Helpers in `src/lib/visualizers/util.ts`: `sample(arr, j, n, span?)`, `bandAt(arr, x)`, `roundRect(g, x, y, w, h, r)`, `alphaCache()`, `parseRgb(s)`, `shiftHue(rgb, deg)`.

### WebGL

To render with WebGL, create your own canvas in `create` and return it as `canvas`:

```ts
create() {
  const c = document.createElement('canvas')
  const gl = c.getContext('webgl2', { premultipliedAlpha: true, alpha: true })!
  // compile shaders, create buffers once ...
  return {
    canvas: c,                                  // the host swaps it in and sizes it (w*dpr × h*dpr)
    resize(w, h, dpr) { gl.viewport(0, 0, c.width, c.height) },
    render(f) { /* upload f.bands with gl.uniform1fv(loc, f.bands); draw */ },
    destroy() { gl.getExtension('WEBGL_lose_context')?.loseContext() },
  }
}
```

The host still passes its (hidden) 2D context to `render`, which you can ignore. Fall back gracefully if `getContext` returns null: throw from `create` and the host falls back to `bars`.

### Where it shows

The visualizer appears in Now Playing, in fullscreen (V cycles off → each preset → off), in the Settings > Appearance picker, and in the player bar (the hidden `mini` preset). Set `hidden: true` to keep a preset out of pickers and the V cycle.

---

## Fullscreen styles

**File:** `src/lib/fullscreen/styles/<id>.svelte`

```svelte
<script module lang="ts">
  import type { FsStyleMeta } from '../types'
  export const meta: FsStyleMeta = {
    id: 'vinyl',
    name: 'Vinyl',
    description: 'A spinning record with the cover as its label.',
    supportsLyrics: false,       // shows the lyrics toggle + L key
    supportsVisualizer: true,    // shows the visualizer toggle + V key
    defaultVisualizer: false,    // visualizer on the first time this style is used
    order: 30,
  }
</script>

<script lang="ts">
  import type { FsProps } from '../types'
  import { FsControls, FsLyrics, FsArt, FsProgress, Visualizer, Cover, getFsHost, holdControls, coverSrc, gradientFor } from '../kit'

  let { fs }: { fs: FsProps } = $props()
</script>

<div class="root">
  {#if fs.vizOn}<div class="viz"><Visualizer style={fs.vizStyle} /></div>{/if}
  {#if fs.track}
    <h1>{fs.track.title}</h1>
  {/if}
  <footer><FsControls /></footer>
</div>

<style>
  .root { position: absolute; inset: 0; padding-top: var(--fs-top); display: flex; flex-direction: column; }
  footer { margin-top: auto; padding: 0 var(--gut) 32px; }
</style>
```

**The host** (`src/lib/components/Fullscreen.svelte`) provides:

- the top bar: style switcher menu, visualizer and lyrics toggles, exit
- idle auto-hide after 3 s of anything with class `fs-ctl`, plus a hidden cursor
- a thin progress line while idle, and a HUD label after key toggles
- enter/exit (real OS fullscreen under Tauri)
- keys: `F` / `F11` toggle, `Esc` exit, `L` lyrics, `V` cycles visualizers, `T` next style

Your style renders the backdrop and the stage inside `position: absolute; inset: 0`. Leave `var(--fs-top)` (66px) free at the top for the bar, and use `var(--gut)` for side padding.

**`FsProps`** (read-only and reactive, so read it in markup or `$derived`): `track`, `next`, `coverUrl` (null without art: use `gradientFor(title)`), `colors { accent, accentRgb, palette }`, `position`, `duration` (ms), `progress` (0..1), `playing`, `lyricsOn`, `vizOn`, `vizStyle`, `vizPlacement` (`'strip' | 'ring' | 'backdrop'`), `controlsVisible`, `reducedMotion`, `styleId`.

**Kit** (`import { ... } from '../kit'`):

| Component | Props |
|---|---|
| `<FsControls />` | `variant?: 'full' \| 'minimal'`, `seek?`, `showNext?`, `showVolume?`, `showFavorite?`, `seekMaxWidth?`. Transport, seek, up next, volume. Auto-hides. |
| `<FsProgress />` | `maxWidth?`, `times?`, `always?` (don't auto-hide) |
| `<FsLyrics />` | `fade?`. Synced, centred lyrics that fill the parent. |
| `<FsArt track={fs.track} />` | `size?` (CSS length, default `var(--cs, 40vh)`), `radius?`, `ring?: string \| null` (a visualizer id drawn around a round cover), `pulse?`, `playing?` |
| `<Visualizer style={fs.vizStyle} />` | fills its parent. Honour `fs.vizPlacement`: put `ring` presets in `FsArt ring=...`, `strip` along the bottom, `backdrop` full-size behind everything. |
| `<Cover path title fill radius round />` | plain cover or gradient placeholder |
| `use:holdControls={getFsHost()}` | keeps the chrome visible while hovering your own controls |

Rules: use the `--fs-*` tokens (`--fs-fg`, `--fs-fg-2`, `--fs-fg-3`, `--fs-chip`, `--fs-hover`, `--fs-track`) and the accent. Respect `fs.reducedMotion`, and keep animations on `transform` and `opacity`. Don't import `src/lib/fullscreen/index.ts` from a style (circular import). The style is remounted when switching, so local state resets.

---

## Plugins

**Folder:** `src/lib/plugins/<id>/index.ts`, plus any components and helpers in the same folder. The folder name must equal `id`. See `src/lib/plugins/now-playing-toast/index.ts` for a complete small example.

```ts
import { Timer } from '@lucide/svelte'
import { definePlugin } from '../types'
import Badge from './Badge.svelte'

export default definePlugin({
  id: 'session-timer',
  name: 'Session timer',
  description: 'Shows how long you have been listening in the player bar.',
  category: 'stats',                 // 'qol' | 'fun' | 'integration' | 'stats'
  icon: Timer,
  defaultEnabled: false,
  version: '1.0.0',
  settings: [
    { key: 'reset', label: 'Reset after (minutes idle)', type: 'number', min: 1, max: 120, step: 1, unit: 'min', default: 10 },
    { key: 'format', label: 'Format', type: 'select', default: 'short', options: [{ value: 'short', label: '1h 4m' }, { value: 'clock', label: '01:04:00' }] },
    { key: 'key', label: 'Show total', type: 'hotkey', default: 'Ctrl+Shift+T' },
  ],
  setup(api, settings) {
    let ms = api.storage.get('ms', 0)
    api.every(1000, () => { if (api.player.playing) { ms += 1000; api.storage.set('ms', ms) } })
    api.registerPlayerBarItem(Badge, { getMs: () => ms }, { side: 'right' })
    if (settings.key) api.registerShortcut({ keys: settings.key, label: 'Show total', run: () => api.toast.info(`${Math.round(ms / 60000)} min`) })
    // return a teardown only for things you created outside `api` (DOM nodes, raw listeners)
  },
})
```

Components registered by a plugin receive `{ api, settings, ...yourProps }` (type `PluginComponentProps`).

### Settings

Settings are declared in `settings: PluginSetting[]` and the Settings > Plugins card renders the form automatically. Values are typed from the declaration (`settings.reset` is a `number`), reactive, and read-only.

| `type` | Extra fields | Value |
|---|---|---|
| `boolean` | | `boolean` |
| `number` | `min`, `max`, `step?`, `unit?` | `number` (clamped) |
| `select` | `options: {value,label}[]` | `string` |
| `string` | `placeholder?`, `multiline?`, `secret?` (masked, with a show/hide button; for tokens and passwords) | `string` |
| `hotkey` | | `string` like `"Ctrl+Shift+K"` (`''` = unassigned) |
| `color` | | `string` (`#rrggbb`) |

When a setting changes, the plugin is torn down and set up again, unless you implement `onSettingsChange(settings, api)`.

### `PluginApi`

| Member | Description |
|---|---|
| `id`, `signal`, `context` | Your id; an `AbortSignal` aborted on teardown (pass it to `fetch`); `'main'` or `'window'`. |
| `player` | Reactive `state`, `current`, `playing`, `position`, `duration`, `volume`, `queue`, plus actions `play pause toggle next prev seek(ms) seekBy(ms) setVolume(0..1) toggleMute toggleShuffle cycleRepeat queueAdd(tracks, playNext?) playTracks(tracks, start?, context?) toggleFavorite(track)`. |
| `library` | Reactive `tracks`, plus `list(query?)`, `get(id)`, `artists()`, `albums(artist?)`. |
| `invoke` | Typed backend wrappers: `player`, `library`, `playlists`, `stats`, `lyrics`, `radio`, `downloads`, `settings`, `window` (see `src/lib/api/index.ts`). |
| `on(event, cb)` | Backend events: `player:state`, `player:position`, `player:spectrum` (only while a visualizer is on), `library:changed`, `playlists:changed`, `download:job`, `bridge:added`, `settings:changed`, ... (`EventMap` in `src/lib/api/types.ts`). |
| `watch(read, cb)` | Reactive watcher, because `$effect` is unavailable in `setup`. `api.watch(() => api.player.current?.id, id => ...)`. It fires once immediately. |
| `every(ms, fn)`, `after(ms, fn)` | Timers, cleared on teardown and error-isolated. |
| `toast.info/success/error(msg)`, `toast.show(msg, {kind, ms, action})` | In-app toasts. |
| `notify(title, body?)` | Native OS notification (`app_notify`). It rejects and falls back to a toast if unavailable. |
| `storage.get(key, fallback)`, `set`, `delete`, `all` | Persisted per-plugin JSON in `settings.uiLayout.pluginData[id]`. Keep it small (under ~50 KB). It is written with the debounced settings save. |
| `registerCommand({id,label,group?,icon?,keywords?,run})` | Command palette entry (Ctrl+K). |
| `registerShortcut({keys,run,label?,allowInInputs?})` | In-app shortcut (`"Ctrl+Shift+K"`, `"Alt+ArrowUp"`, `"F8"`). It is checked before the built-in keys, so avoid the bare keys the app uses (Space, M, S, R, F, L, V, T, ?). |
| `registerGlobalShortcut(keys, run)` | OS-wide shortcut via `tauri-plugin-global-shortcut`. **Async**: `await` it. In the browser mock it is an in-app shortcut. It fails if another app owns the combination, so catch the error and tell the user. |
| `registerTrackMenuItem({label, icon?, danger?, when?, action})` | Track context-menu item. `label`, `when` and `action` receive the selected `Track[]`. |
| `registerPlayerBarItem(Component, props?, {side?: 'left' \| 'right', order?})` | Small component in the player bar. Keep it about 32px tall, and use `.icon-btn` for buttons. Users can hide all of a plugin's player bar items, and move its right-hand items, in Settings > Layout > Player bar buttons (id `plugin:<pluginId>`, see `src/lib/layouts/playerBar.ts`). |
| `registerHomeWidget({id, title, component, props?})` | Home section. The user can reorder or hide it (layout id `plugin:<pluginId>:<id>`). |
| `registerOverlay(Component, props?)` | Rendered at the app root (above the views, below modals). Position it with `position: fixed` and `pointer-events` carefully. |
| `registerSettingsSection(Component, props?)` | Extra UI under your card in Settings > Plugins. |
| `openWindow({name?, width, height, alwaysOnTop?, transparent?, decorations?, clickThrough?, x?, y?, skipTaskbar?, title?})` | Separate OS window showing `windows[name]` (default `'default'`). It returns `{ label, close(), setClickThrough(on) }`, and windows close automatically when the plugin is disabled. |
| `window` | Inside an overlay window: `{ label, close(), setClickThrough(on) }`. |
| `broadcast(channel, payload)`, `onBroadcast(channel, cb)` | Message between your main-window code and your overlay windows. |
| `clipboard.readText()`, `writeText(text)` | |
| `app` | `themes`, `activeTheme`, `applyTheme(id)`, `layouts`, `applyLayout(id)`, `layout` (read-only), `visualizers`, `setVisualizer(id)`, `fullscreen`, `setFullscreen(on)`, `nav` (router: `nav.home()`, `nav.artist(name)`, `nav.settings('plugins')`, ...). |
| `log(...)` | `console.log` with a `[plugin id]` prefix. |

Every `register*`, `on`, `watch`, `every` and `after` returns a `Disposer`, and **everything is removed automatically on teardown**. You only need to return a teardown from `setup` for things you created outside `api`.

### Overlay windows

```ts
import Widget from './Widget.svelte'
definePlugin({
  /* ... */
  windows: { default: Widget },
  setup(api) {
    api.registerCommand({ id: 'open', label: 'Open floating lyrics', run: async () => {
      await api.openWindow({ width: 420, height: 160, transparent: true, alwaysOnTop: true, clickThrough: false })
    } })
  },
})
```

- The window label is `overlay-<pluginId>` (or `overlay-<pluginId>--<name>`). `App.svelte` sees the `overlay-` prefix and renders `windows[name]` with `{ api, settings }` on a transparent page. `setup()` does **not** run in that window, and `register*` calls are ignored there.
- The overlay window loads the full app bundle, so `api.player` state and events work in it. Use `broadcast`/`onBroadcast` for anything else, and `storage` writes are forwarded to the main window.
- Overlays never affect the main window's close-to-tray or exit logic, and they are excluded from window-state saving. Use `data-tauri-drag-region` on an element to make the window draggable, and give the user a way to turn click-through off again (a global shortcut or command).
- Browser mock: `openWindow` opens a popup at `?overlay=<pluginId>`, and you can open that URL directly to develop the component.

### Error isolation

Every callback is wrapped. Errors are logged, a toast offers "Details", the plugin's card shows a badge with the last error, and after 8 errors in 10 s the plugin is stopped until the user re-enables it. Components render inside `<svelte:boundary>`, so a crashing component becomes a small retry badge. Even so: never block the main thread, debounce network calls, and honour `api.signal`.

### Persistence

The enabled set lives in `settings.uiLayout.plugins` (`{ [id]: boolean }`; an absent entry means `defaultEnabled`), the settings values in `uiLayout.pluginSettings[id]`, and storage in `uiLayout.pluginData[id]`.

---

## Backend surface used by extensions

These Rust commands are in `src-tauri/src/commands/window.rs`. All of them are `async`, because creating windows synchronously deadlocks on Windows.

| Command | Args |
|---|---|
| `window_open_overlay` | `label` (must match `overlay-[A-Za-z0-9_-]{1,64}`), `width`, `height`, `alwaysOnTop`, `transparent`, `decorations`, `clickThrough`, `x?`, `y?`, `skipTaskbar?`, `title?`. If the window already exists, it is re-configured and shown. |
| `window_close_overlay` | `label` (closing a missing window is a no-op) |
| `window_set_click_through` | `label`, `enabled` |
| `window_list_overlays` | → `string[]` |
| `app_notify` | `title`, `body?` (native notification) |

The Tauri plugins `global-shortcut`, `notification` and `clipboard-manager` are initialised in `lib.rs`. Their permissions, and the `overlay-*` window pattern, are in `src-tauri/capabilities/default.json`.

## App-level helpers (themes, settings, onboarding)

- **Pairings** (`src/lib/themes/pairings.ts`): optional per-theme suggestion of a visualizer and a fullscreen style. The Appearance popover (titlebar palette button, `Ctrl+Shift+A`) shows "Pairs well with ..." with an Apply button. Add a line for a new theme; unknown ids are ignored.
- **Settings search** (`src/lib/settingsIndex.ts`): every setting row is listed there (section, label, keywords). The Settings search box and the command palette use it and jump to and flash the row. Add an entry when you add a setting.
- **What's new** (`src/lib/components/WhatsNew.svelte`): shown once per `WHATS_NEW` value in `App.svelte` (localStorage `foxtrot.whatsnew`). Bump the constant to show the tour again after a notable release. It is skipped when QA params are present.
- The command palette lists every theme, layout, visualizer, fullscreen style and an Enable/Disable entry per plugin. Plugin shortcuts that pass a `label` appear in the `?` cheat sheet.
- Rarely used views and dialogs (Settings, Stats, Downloads, Now Playing, tag/smart/review/lyrics editors, shortcuts, What's new) are loaded with dynamic `import()` from `App.svelte`.
