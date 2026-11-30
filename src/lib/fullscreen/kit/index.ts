/**
 * Building blocks for fullscreen styles. Import from '../kit' inside src/lib/fullscreen/styles.
 *
 *   FsControls  transport + seek (+ up next, volume, favorite); auto-hides with the chrome
 *   FsProgress  seek bar with times
 *   FsLyrics    centred synced lyrics with fades (fills its parent)
 *   FsArt       cover art, optionally with a 'ring' visualizer around it
 *   Visualizer  the visualizer host: <Visualizer style={fs.vizStyle} />
 *   Cover       plain cover image / gradient placeholder
 *   use:holdControls={getFsHost()}  keep the chrome visible while hovering custom controls
 *
 * Do not import from '../index' (the toggles module) in a style: it imports the style registry
 * and would create a circular import.
 */
export { default as FsControls } from './FsControls.svelte'
export { default as FsProgress } from './FsProgress.svelte'
export { default as FsLyrics } from './FsLyrics.svelte'
export { default as FsArt } from './FsArt.svelte'
export { default as Visualizer } from '../../components/Visualizer.svelte'
export { default as Cover } from '../../components/Cover.svelte'
export { getFsHost, holdControls, type FsHost } from './context'
export { coverSrc, gradientFor } from '../../util/cover'
