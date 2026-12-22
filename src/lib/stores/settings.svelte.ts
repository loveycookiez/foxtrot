import { settingsApi, on, errMsg, type Settings } from '../api'
import { debounce } from '../util/format'
import { toasts, guard } from './toasts.svelte'

export const defaultSettings: Settings = {
  musicDir: '', removeMissingTracks: true, downloadFormat: 'opus', mp3Bitrate: 320, filenameTemplate: '{artist} - {title}', concurrentDownloads: 3,
  matchAutoAccept: 0.78, matchMinScore: 0.45, preferYoutubeMusic: true, skipDuplicates: true, embedCover: true, embedLyrics: true,
  spotifyClientId: '', spotifyClientSecret: '', youtubeClientId: '', youtubeClientSecret: '', volume: 0.8, crossfadeMs: 0, gapless: true, normalize: true, normalizeTargetLufs: -14,
  eqEnabled: false, eqBands: Array(10).fill(0), eqPreampDb: 0, eqPreset: 'Flat', outputDevice: null, resumeOnStart: true,
  fadeOnPauseMs: 150, lyricsAutoFetch: true, lyricsProviders: ['lrclib', 'netease', 'kugou', 'youtube'], discordPresence: false, discordClientId: '', mediaControls: true, closeToTray: false,
  notifyOnTrackChange: false, bridgeEnabled: true, bridgePort: 47823, bridgeToken: '', theme: 'dark', accentColor: 'auto', compactMode: false, uiLayout: null,
  libraryFolders: [], scanOnStartup: true, watchLibraryFolders: true, matchOnline: true, groupDuplicates: true, checkUpdates: true, showChangelog: true,
}

class SettingsStore {
  value = $state<Settings>({ ...defaultSettings })
  loaded = $state(false)
  private dirty = false
  onExternalLayout: ((l: unknown) => void) | null = null

  async init() {
    const s = await guard(settingsApi.get(), 'Settings')
    if (s) {
      this.value = { ...defaultSettings, ...s }
      this.onExternalLayout?.(s.uiLayout)
    }
    this.loaded = true
    await on('settings:changed', (n) => {
      if (this.dirty) return
      this.value = { ...defaultSettings, ...n }
      this.onExternalLayout?.(n.uiLayout)
    })
  }

  update(patch: Partial<Settings>) {
    this.value = { ...this.value, ...patch }
    this.dirty = true
    this.flush()
  }

  private flush = debounce(async () => {
    try {
      await settingsApi.update($state.snapshot(this.value) as Settings)
    } catch (e) {
      toasts.error('Could not save settings: ' + errMsg(e))
    } finally {
      this.dirty = false
    }
  }, 350)
}
export const settings = new SettingsStore()
