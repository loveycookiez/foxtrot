<p align="center">
  <img src="docs/media/banner.png" alt="Foxtrot: your music, beautifully played" width="100%">
</p>

<p align="center">
  <a href="https://github.com/loveycookiez/foxtrot/releases/latest"><img src="https://img.shields.io/github/v/release/loveycookiez/foxtrot?style=flat-square&color=f26a28&label=release" alt="Latest release"></a>
  <a href="https://github.com/loveycookiez/foxtrot/releases"><img src="https://img.shields.io/github/downloads/loveycookiez/foxtrot/total?style=flat-square&color=f26a28" alt="Downloads"></a>
  <a href="https://github.com/loveycookiez/foxtrot/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/loveycookiez/foxtrot/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-3a3a3a?style=flat-square" alt="Windows and Linux">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/loveycookiez/foxtrot?style=flat-square&color=3a3a3a" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/loveycookiez/foxtrot/releases/latest"><b>Download for Windows</b></a> ·
  <a href="https://github.com/loveycookiez/foxtrot/releases/latest"><b>Download for Linux</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#getting-started">Build from source</a>
</p>

# Foxtrot

Foxtrot is a local music player and downloader for Windows and Linux. It plays your library with a Rust audio engine, fetches tracks from YouTube, YouTube Music and SoundCloud (and Spotify metadata matched to YouTube), and keeps lyrics, cover art and listening stats together in one place. It is built with Tauri 2, a Rust backend and a Svelte 5 + TypeScript frontend.

<p align="center">
  <img src="docs/media/home.jpg" alt="Foxtrot's home screen: now playing, recommendations and recently played albums" width="100%">
</p>

## Download

Grab the latest Windows installer (`Foxtrot_x.y.z_x64-setup.exe`) from the [Releases page](https://github.com/loveycookiez/foxtrot/releases/latest), run it, and you are done. No admin rights or extra installs are needed; Windows 10/11 already ship the WebView2 runtime.

Windows SmartScreen may warn that the app is from an unknown publisher, because the installer is not code-signed. Click **More info → Run anyway**.

On Linux (x86-64), download `Foxtrot_x.y.z_amd64.AppImage`, make it executable (`chmod +x`) and run it. The AppImage updates itself from inside Foxtrot. A `.deb` package is also available for Debian and Ubuntu; it shows a notice when a new version is out, and you install the new `.deb` yourself. The tray icon needs AppIndicator support (on stock GNOME, the "AppIndicator and KStatusNotifierItem Support" extension). Global hotkeys only work in X11 sessions; Wayland doesn't allow them.

## Features

- **Your existing music:** Scans your Music folder and any others you add, and keeps watching them. Plays MP3, FLAC, M4A (AAC and ALAC), OGG, Opus, WAV, AIFF, AAC, WebM and MKA natively, plus WMA, APE, WavPack, Musepack, TTA, AC3 and DSD through ffmpeg. Copies of the same song become one entry that plays the best-quality copy. Missing album, year, genre and covers are filled in from Deezer and iTunes, but only when the match is certain. Foxtrot never changes, moves or renames your files.
- **Downloads:** YouTube, YouTube Music and SoundCloud, plus Spotify tracks, playlists and albums. Spotify metadata is matched to YouTube with accuracy scoring, and uncertain matches go to a review queue. A [Firefox add-on](browser-extension/firefox/README.md) sends the song you're watching to Foxtrot in one click.
- **Audio engine:** Gapless playback, crossfade, fade on pause and play, a 10-band EQ with preamp, loudness normalization, shuffle and repeat modes, and a sleep timer.
- **Synced lyrics:** From LRCLIB, NetEase, Kugou and YouTube captions, with a manual search picker, edits and timing offsets.
- **Discover:** Recommendations built from your own listening (completion, recency, favourites, skips) and Deezer's related artists, radios and new releases, with 30-second previews and one-click downloads.
- **Library and playlists:** Manual playlists with ordering and custom covers or automatic collages, smart playlists driven by rules, and M3U import and export.
- **Listening stats:** Overview by range, play history and streaks, plus an animated Recap of your week, month or year.
- **Make it yours:** 19 themes, 8 layout presets, 12 fullscreen styles, 14 audio visualizers, drag-to-reorder sidebar and home widgets, resizable panels and configurable columns.
- **Plugins:** About 20 built-in, toggleable plugins: endless radio, ListenBrainz scrobbling, global hotkeys, a desktop lyrics overlay, recap, goals, achievements and more. See [docs/EXTENDING.md](docs/EXTENDING.md) to write your own.
- **Fits your desktop:** Mini player, media keys, the Windows media flyout and MPRIS on Linux, Discord presence, and a system tray icon.

## Screenshots

<p align="center">
  <img src="docs/media/fullscreen-vinyl.gif" alt="The Vinyl fullscreen style: a spinning record with a radial audio visualizer" width="100%">
  <br><sub><b>Vinyl</b>, one of 12 fullscreen styles, with the radial visualizer</sub>
</p>

### Fullscreen styles

<table>
  <tr>
    <td width="50%"><img src="docs/media/fullscreen-karaoke.jpg" alt="Karaoke style with synced lyrics"><br><sub><b>Karaoke</b>: synced lyrics, word by word</sub></td>
    <td width="50%"><img src="docs/media/fullscreen-split.jpg" alt="Split style with lyrics and the queue"><br><sub><b>Split</b>: cover, lyrics and what's next</sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/fullscreen-galaxy.jpg" alt="Galaxy style"><br><sub><b>Galaxy</b></sub></td>
    <td><img src="docs/media/fullscreen-crt.jpg" alt="CRT style, a green terminal screen"><br><sub><b>CRT</b></sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/fullscreen-poster.jpg" alt="Poster style"><br><sub><b>Poster</b></sub></td>
    <td><img src="docs/media/fullscreen-mosaic.jpg" alt="Mosaic style, a wall of album covers"><br><sub><b>Mosaic</b></sub></td>
  </tr>
</table>

### Themes

<p align="center">
  <img src="docs/media/themes.jpg" alt="Six of Foxtrot's 19 themes: Foxfire, Synthwave, Daylight, Paper, Terminal and Sakura" width="100%">
  <br><sub>6 of the 19 built-in themes. The accent colour can also follow the current cover.</sub>
</p>

### Library, stats and Discover

<table>
  <tr>
    <td width="33%"><img src="docs/media/library.jpg" alt="Library track list"><br><sub><b>Library</b></sub></td>
    <td width="33%"><img src="docs/media/stats.jpg" alt="Listening stats with charts"><br><sub><b>Stats</b></sub></td>
    <td width="33%"><img src="docs/media/discover.jpg" alt="Discover recommendations"><br><sub><b>Discover</b></sub></td>
  </tr>
</table>

<sub>Screenshots come from the app's browser preview. Every artist, album and song in them is made up, and the cover art was generated for these pictures.</sub>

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
