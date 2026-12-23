# Changelog

Shown inside Foxtrot once after an update (Settings → About shows it any time).
Format: `## <version> - <YYYY-MM-DD>`, optional `### <group>` headings, and `- ` bullets.
The release script uses the newest section as the update's release notes.

## 0.2.3 - 2026-12-23

### New
- A year-end recap. In December, and the first week of January, the Home page shows a "Your 2026 in music" card that opens your year as a story: top songs, artists and genres, your busiest month and time of day, how it compares with the year before, the songs you discovered, and a one-sentence summary. You can dismiss it for the year. The recap also has a period picker now, so you can watch any past month or year, this month so far, or all time.
- Choose which buttons the player bar shows. In Settings → Layout → Player bar buttons, turn the sleep timer, lyrics, queue, mini player, fullscreen, volume and plugin buttons on or off, and drag them into any order. Your choice stays when you switch layout presets.
- New music from your YouTube account. Sign in with Google in Settings → Integrations, and Discover shows new uploads from the music channels you follow, your liked music and your playlists, ready to download. Foxtrot only reads your account through YouTube's official API and never changes anything on it. You choose which channels count. For now this needs your own free Google client ID; the YouTube settings explain how to create one.
- Appearances that change the whole design, not just the colors. In Settings → Appearance, pick Deck (a retro hi-fi look with an LCD readout and a dense track list) or Studio (a clean look with a frosted sidebar and a centered now-playing display). You can undo or switch back at any time.

## 0.2.2 - 2026-12-08

### New
- Scrobbling to ListenBrainz. Turn on the Scrobbling plugin in Settings → Plugins and paste your user token. A song counts once you have played half of it or 4 minutes, whichever comes first; skipping ahead doesn't count. Your profile can also show what's playing now.
- Songs played while offline are kept and sent when you're back online, even after a restart.

## 0.2.1 - 2026-12-01

### New
- Foxtrot runs on Linux. Get the AppImage, which updates itself from inside Foxtrot, or the .deb package for Debian and Ubuntu from the Releases page. Your music, downloads, lyrics, playlists and stats work the same way as on Windows.
- On Linux, media keys and your desktop's "now playing" controls work through MPRIS, and Foxtrot sits in the system tray.
- On Linux, Foxtrot uses ffmpeg from your system when it's installed, and yt-dlp from your system until it has downloaded its own copy. Anything missing is downloaded and checksum-verified, like on Windows.

### Linux
- With the .deb package, the update notice links to the download page instead of updating in place.
- Logging out, shutting down or pressing Ctrl+C keeps your queue and position, like a normal quit.
- Stopping a download also stops its conversion step.
- Hidden files (names starting with a dot) are skipped when scanning.
- Short audio hiccups no longer restart the audio output, so playback doesn't stutter.

## 0.2.0 - 2026-12-01

### New
- Your existing music shows up. Foxtrot scans your Music folder and all its subfolders, and keeps watching for new songs.
- Add more music folders in Settings → Library, such as a second drive or a NAS folder.
- Copies of the same song are shown as one song. The best-quality copy plays, and the song's info panel lets you pick another copy or split one out.
- Scanned songs are matched online (Deezer, iTunes) to fill in a missing album, year, genre, track number or cover. Songs without a confident match are left as they are, and "Find match…" lets you choose one yourself.
- More formats: MP3, FLAC, M4A (AAC and ALAC), OGG, Opus, WAV, AIFF, WebM and more play straight away. WMA, APE, WavPack, Musepack and others play when ffmpeg is installed.
- Update checks. Foxtrot quietly checks for a new version when it starts and every 12 hours, and shows a small notice when one is out. Nothing is installed until you click Update. You can turn checks off in Settings → About.
- This changelog, shown once after each update.

### Good to know
- Your music files are never changed. Editing the tags or cover of a scanned song only changes Foxtrot's library.
- OneDrive files that are only stored online are skipped, so scanning doesn't download them.
- A disconnected drive never causes songs to be removed from your library.
- Moving or renaming songs in File Explorer, even while Foxtrot is closed, keeps their likes, play counts and history.

## 0.1.0 - 2026-11-30

- First release: local music player and downloader for Windows.
