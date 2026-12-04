# Foxtrot

Foxtrot is a local music player and downloader for Windows and Linux. It plays your library with a Rust audio engine, fetches tracks from YouTube, YouTube Music and SoundCloud (and Spotify metadata matched to YouTube), and keeps lyrics, cover art and listening stats together in one place. It is built with Tauri 2, a Rust backend and a Svelte 5 + TypeScript frontend.

## Download

Grab the latest Windows installer (`Foxtrot_x.y.z_x64-setup.exe`) from the [Releases page](https://github.com/loveycookiez/foxtrot/releases/latest), run it, and you are done. No admin rights or extra installs are needed; Windows 10/11 already ship the WebView2 runtime.

Windows SmartScreen may warn that the app is from an unknown publisher, because the installer is not code-signed. Click **More info → Run anyway**.

On Linux (x86-64), download `Foxtrot_x.y.z_amd64.AppImage`, make it executable (`chmod +x`) and run it. The AppImage updates itself from inside Foxtrot. A `.deb` package is also available for Debian and Ubuntu; it shows a notice when a new version is out, and you install the new `.deb` yourself. The tray icon needs AppIndicator support (on stock GNOME, the "AppIndicator and KStatusNotifierItem Support" extension). Global hotkeys only work in X11 sessions; Wayland doesn't allow them.

## Features

- **Your existing music:** Foxtrot scans your Music folder (and any other folders you add), including all subfolders, and keeps watching them for new songs. It reads MP3, FLAC, M4A (AAC and ALAC), OGG, Opus, WAV, AIFF, AAC, WebM and MKA itself, and WMA, APE, WavPack, Musepack, TTA, AC3 and DSD through ffmpeg. Copies of the same song are grouped into one entry, playing the best-quality copy. Songs are matched online (Deezer, iTunes) only when the match is certain, which fills in missing album, year, genre and cover art. Foxtrot never changes, moves or renames these files.
- **Library and playlists:** manual playlists with ordering and custom cover images (or automatic collages), smart playlists driven by rules (seeded defaults include Most Played, Recently Added, Favorites and Never Played), and M3U import and export.
- **Discover:** recommendations built from your own listening (completion, recency, favourites, skips) and Deezer's related artists, radios and new releases, with 30-second previews and one-click downloads.
- **Synced lyrics** from LRCLIB, NetEase, Kugou and YouTube captions, with a manual search picker, edits and timing offsets.
- **Themes, layouts and fullscreen:** 19 themes, 8 layout presets, 12 fullscreen styles (vinyl, karaoke, galaxy, CRT and more) and 14 audio visualizers.
- **Plugins:** around 20 built-in, toggleable plugins (endless radio, global hotkeys, desktop lyrics overlay, recap, goals, achievements, sleep timer, and more). See [docs/EXTENDING.md](docs/EXTENDING.md) to write your own.
- **Audio engine:** gapless playback, crossfade, fade on pause and play, a 10-band EQ with preamp, loudness normalization, shuffle and repeat modes, and a sleep timer.
- **Downloads** from YouTube, YouTube Music and SoundCloud, plus Spotify tracks, playlists and albums. Spotify metadata is matched to YouTube with accuracy scoring, and uncertain matches go to a review queue.
- **Cover art** embedded in files and cached in the library.
- **Listening stats:** overview by range, play history and streaks.
- **Radio and suggestions:** local radio from a similarity mix, and online suggestions.
- **Rearrangeable UI:** drag-to-reorder sidebar and home widgets, resizable side panels, and configurable track list columns.
- **Mini-player**, **media keys** and now-playing integration (the Windows media flyout, MPRIS on Linux), **Discord presence**, and a system tray icon.

## Prerequisites

- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) 20 or newer
- Windows: the [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) runtime (preinstalled on most up-to-date Windows 10 and 11 machines) and Microsoft C++ Build Tools with the MSVC toolchain (installed through Visual Studio Build Tools, workload "Desktop development with C++")
- Linux: the [Tauri system packages](https://v2.tauri.app/start/prerequisites/#linux) plus the ALSA and D-Bus headers. On Debian/Ubuntu: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libdbus-1-dev pkg-config`

## Getting started

```bash
npm install
npm run app:dev       # run the app in development mode (no auto-restart)
npm run app:build     # build src-tauri/target/release/foxtrot.exe for everyday use
npm run tauri build   # produce a release build and installers (Linux: AppImage and .deb)
```

`yt-dlp` and `ffmpeg` are not bundled. Foxtrot downloads them automatically on first use into the app data folder, and you can update them from Settings. On Linux, `ffmpeg` and `ffprobe` from your system (`PATH`) are used when installed, and so is a system `yt-dlp` until Foxtrot has downloaded its own copy. Your existing music shows up without them; ffmpeg is only needed to download songs and to play the less common formats listed above (WMA, APE and so on).

## Optional setup

### Spotify API keys

Spotify metadata works without any setup by falling back to the public embed pages. For full Web API metadata:

1. Create an app at <https://developer.spotify.com/dashboard>.
2. Copy its Client ID and Client Secret.
3. Paste them into Foxtrot under Settings.

### Discord presence

1. Create an application at <https://discord.com/developers/applications>.
2. Copy its Application ID.
3. Paste it into Foxtrot under Settings. Leave it empty to disable Discord presence.

## Data locations

| | Windows | Linux |
|---|---|---|
| **Library database** | `%APPDATA%\app.foxtrot.player\library.db` | `~/.local/share/app.foxtrot.player/library.db` |
| **Cover cache, tools and temporary files** | `%APPDATA%\app.foxtrot.player\` | `~/.local/share/app.foxtrot.player/` |
| **WebView storage** | `%LOCALAPPDATA%\app.foxtrot.player\` | `~/.local/share/app.foxtrot.player/` |
| **Window size and position** | `%APPDATA%\app.foxtrot.player\.window-state.json` | `~/.config/app.foxtrot.player/.window-state.json` |
| **Music files** (the folder set in Settings) | default `~\Music\Foxtrot` | default `~/Music/Foxtrot` (your XDG Music folder) |

On Linux, `~/.local/share` is `$XDG_DATA_HOME` when that is set.

## Project structure

See [ARCHITECTURE.md](ARCHITECTURE.md) for the internals: the Rust modules, the shared events and commands, and how the audio, download, library and frontend parts fit together.

## Legal

Only download content you have the right to download. Foxtrot is a tool. You are responsible for complying with the copyright laws in your country and with the terms of service of the sites you use.

## Firefox add-on

A Firefox add-on in `browser-extension/firefox/` adds the current YouTube or YouTube Music song to Foxtrot in one click (page button, toolbar button and context menu). See [browser-extension/firefox/README.md](browser-extension/firefox/README.md).
