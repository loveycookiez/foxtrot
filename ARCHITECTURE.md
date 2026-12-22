# Foxtrot: architecture and team contract

Foxtrot is a local music player and downloader. It is a Tauri 2 app with a Rust backend (`src-tauri/`) and a Svelte 5 + TypeScript frontend (`src/`). The target platforms are Windows and Linux (x86-64; AppImage and .deb). Platform-specific code is behind `#[cfg(windows)]` / `#[cfg(target_os = "linux")]`, and CI type-checks, builds and runs the backend tests on both.

## Golden rules for every contributor (agent)

1. **Only edit files you own** (see the ownership table). To change a shared file, write the proposed change in your final report instead of making it.
2. **The contract is frozen:**
   - `src-tauri/src/models.rs` (types)
   - the command names and signatures in `src-tauri/src/commands/*.rs`
   - the event names below

   You may add fields marked `#[serde(default)]` only if you are told to. Otherwise keep it as it is.
3. **Dependencies:** to add one, run `cargo add <crate>` (or `npm i <pkg>`). Never rewrite `Cargo.toml` or `package.json` by hand. Most crates are already present: tokio, rusqlite (bundled), reqwest (rustls, json, stream), symphonia (all), cpal, rubato, lofty, image, souvlaki, discord-rich-presence, regex, strsim, unicode-normalization, url, zip, chrono, uuid, parking_lot and futures-util.
4. **Compile check:** run `cargo check --message-format short` inside `src-tauri/`. Other agents work in parallel, so errors may appear in files you don't own. Ignore those, and filter for your own paths (`2>&1 | grep "src[\\/]audio"`).
   - The target dir is shared, so a "Blocking waiting for file lock" message is normal.
   - **Never** run `cargo clean`.
5. **Errors:** return `AppResult<T>` (`crate::error`). Never `unwrap()` on IO, network or DB results.
6. **Blocking work:** use `tokio::task::spawn_blocking` or a dedicated thread. Never hold the `Db` mutex across `.await`.
7. **Serialization:** the JS side uses camelCase args (`trackIds`) and Tauri maps them to snake_case params. All models serialize camelCase.
8. **Running the app (agents):**
   - Use `npm run app:dev` (`tauri dev --no-watch`) and run at most one instance.
   - Stop it gracefully, then stop its vite server. On Windows use `taskkill /IM foxtrot.exe` (never `/F` or `Stop-Process -Force`): force-killed windows leave ghost entries in Alt+Tab. On Linux use `pkill -TERM foxtrot` (not `-KILL`).
   - Browser automation must use an isolated `--user-data-dir`.
   - The user's everyday app is the installed copy (`%LOCALAPPDATA%\Foxtrot\foxtrot.exe` on Windows). `npm run app:build` builds `src-tauri/target/release/foxtrot(.exe)`.

## Ownership

| Area | Owner | Files |
|---|---|---|
| Bootstrap, tray, windows, config | orchestrator | `lib.rs`, `main.rs`, `state.rs`, `error.rs`, `models.rs`, `commands/mod.rs`, `commands/window.rs`, `tauri.conf.json`, `capabilities/`, `CHANGELOG.md` |
| Update checker | **updates agent** | `src-tauri/src/updater.rs`, `commands/updates.rs`, `scripts/release.mjs` |
| Audio engine, queue, media keys, Discord | **audio agent** | `src-tauri/src/audio/**`, `src-tauri/src/integrations/**`, `commands/player.rs` |
| Downloader and matching | **download agent** | `src-tauri/src/download/**`, `commands/download.rs` |
| Data layer | **library agent** | `src-tauri/src/db/**` (append migrations only), `src-tauri/src/library/**`, `commands/{library,playlists,stats,lyrics,radio,settings,scan,matching}.rs` (`library/scan/{formats,status}.rs` are orchestrator-owned contract files) |
| Frontend | **frontend agent** | `src/**`, `index.html`, `vite.config.ts`, `public/**` |

## Runtime structure

```
AppState (tauri managed)
 ├─ db: Db                 (Arc<Mutex<rusqlite::Connection>>, .with(|c| ...), .tx(|tx| ...))
 ├─ paths: Paths           (app_data, db_file, covers_dir, tools_dir, temp_dir, default_music_dir)
 ├─ settings: Arc<RwLock<Settings>>
 ├─ player: audio::PlayerHandle         (owns audio thread + queue)
 └─ downloads: download::DownloadManager (job queue, yt-dlp/ffmpeg)
```

### Shared Rust functions (cross-module API, signatures are frozen)

| Function | Owner | Used by |
|---|---|---|
| `library::tracks::insert(&Db, &NewTrack) -> AppResult<TrackId>` | library | download |
| `library::tracks::get(&Db, id)`, `get_many(&Db, &[id])` | library | audio, all |
| `library::tracks::find_duplicate(&Db, title, artist, isrc)` | library | download |
| `library::stats::record_play(&Db, &PlayRecord)` | library | audio |
| `library::playlists::add_tracks(&Db, pid, &[id])` | library | download |
| `library::lyrics::get_or_fetch(&Db, &Track, force).await` | library | download (embedding), commands |
| `library::settings::load/save` | library | bootstrap, settings cmd |
| `PlayerHandle::new / apply_settings / state / shutdown` | audio | bootstrap, settings cmd, tray |
| `DownloadManager::new` | download | bootstrap |
| `integrations::init(&AppHandle)` | audio | bootstrap |

The tray calls `commands::player::player_toggle/next/prev(state)` directly.

## Events (backend → frontend, `app.emit`)

| Event | Payload | When |
|---|---|---|
| `player:state` | `PlayerState` | any change except position (track, status, queue, volume, shuffle, repeat, sleep timer) |
| `player:position` | `PositionUpdate` | about every 250 ms while playing, and after a seek |
| `player:error` | `string` | decode or output failure (the player then auto-skips) |
| `player:spectrum` | `number[]` (64 log-spaced bands, 0..1) | ~30 fps while playing, only after `player_set_visualizer(true)` |
| `download:job` | `DownloadJob` | any change to a job |
| `tools:progress` | `ToolsProgress` | yt-dlp/ffmpeg install progress |
| `library:scan` | `ScanStatus` | folder scan / online matching progress (phase `idle`/`scanning`/`matching`), throttled ~8/s |
| `updates:status` | `UpdateStatus` | update check / download progress (phase `idle`/`checking`/`downloading`/`installing`) |
| `library:changed` | `{ trackIds: number[] }` | tracks added, edited or deleted (the download and library agents emit this) |
| `playlists:changed` | `null` | any playlist change |
| `settings:changed` | `Settings` | after `settings_update` |
| `recommend:updated` | `RecommendationFeed` | a background refresh of a stale cached feed finished |
| `library:removed-missing` | `{ count, titles }` (first 3 titles) | the folder watcher or startup check removed tracks whose files were deleted |
| `library:missing` | `{ count, reason }` (`music-dir-unavailable` or `mass-missing`) | missing tracks were NOT removed (safety guard); the UI asks, then calls `library_find_missing` + `library_delete_tracks(ids, false)` |

## Storage

- **Database:** `<app_data>/library.db`, where `<app_data>` is Tauri's `app_data_dir()`: `%APPDATA%/app.foxtrot.player` on Windows, `~/.local/share/app.foxtrot.player` (`$XDG_DATA_HOME`) on Linux. The schema is in `db/mod.rs`, and the `kv` table holds `settings`, `player_session`, `spotify_token`, `last_run_version`, `updates_skipped_version` and `updates_last_check_at`.
- **Data across versions:** every version reads the same `%APPDATA%/app.foxtrot.player` (DB) and `%LOCALAPPDATA%/app.foxtrot.player` (WebView localStorage) on Windows, and `~/.local/share/app.foxtrot.player` (both) on Linux, keyed by the bundle identifier. **Never change `identifier` in `tauri.conf.json`**, or users lose their library. Migrations are append-only and forward-only.
- **Covers:** `<app_data>/covers/<sha-or-id>.jpg`, max 1000 px, JPEG quality 90. The frontend shows them with `convertFileSrc(path)` through the asset protocol.
- **Music files:** downloads go to `settings.music_dir` (default `<Music>/Foxtrot`, where `<Music>` is the OS music folder: `~/Music` on Windows, `$XDG_MUSIC_DIR` on Linux, falling back to `~/Music`), named by `filename_template`. Existing music is read in place from `settings.library_folders` (default `<Music>`) and never modified; see "Library folders and scanning".
- **Tools:** `<app_data>/tools/yt-dlp`, `ffmpeg`, `ffprobe` (with `.exe` on Windows). They are downloaded on first use and the user can update them. On Linux, `ffmpeg`/`ffprobe` on `PATH` are preferred, and a system `yt-dlp` is used until Foxtrot has its own. Inside an AppImage, child processes get the environment without `$APPDIR` entries (`download::tools::host_env`).

## Feature responsibilities

### Audio agent
- **Decoding and output:** decode with symphonia, resample with rubato to the device rate, output through cpal. Device selection comes from `settings.output_device`.
- **ffmpeg fallback** (`audio/ffdec.rs`): for the `FFMPEG` formats and any file symphonia can't open or decode, `ffmpeg -f f32le -ac 2 -ar <out_rate>` is piped through a bounded reader thread behind the same `TrackDecoder` interface (so gapless, crossfade, EQ and seek work). Seek restarts ffmpeg with `-ss`, and drop kills the child. Without ffmpeg, `player:error` says "Playing .<ext> files needs ffmpeg. Install it from the Downloads page." and the player skips.
- **DSP chain:** normalization gain (`normalize_target_lufs - track.loudness_lufs`, clamped to ±12 dB), then a 10-band peaking-biquad EQ with preamp, then volume, then a soft limiter.
- **Playback features:**
  - gapless playback: pre-decode the next track
  - crossfade (`crossfade_ms`)
  - fade on pause and play (`fade_on_pause_ms`)
  - sleep timer
  - shuffle that keeps the current track and un-shuffles back to the original order
  - repeat off, all and one
- **Session:** emit `PlayRecord`s through `library::stats::record_play`. Persist the queue and position to kv `player_session` and resume on start if `resume_on_start` is set (start paused).
- **Integrations:**
  - souvlaki: SMTC on Windows (media flyout and hardware media keys; it needs the main window HWND), MPRIS over D-Bus on Linux (`dbus_name` `app.foxtrot.player`).
  - Discord RPC via `discord_client_id`. It is a no-op when the ID is empty or the setting is disabled.
  - An optional track-change notification.

### Download agent
- **Resolve:**
  - URLs from YouTube, YT Music, SoundCloud and Spotify (tracks, playlists and albums), plus plain-text queries.
  - Spotify metadata comes from the Web API (client credentials from settings). If no keys are set, it falls back to scraping the public embed pages.
  - YouTube/SoundCloud metadata is cleaned: strip "(Official Video)", "[Lyrics]", "ft." and similar, and split "Artist - Title".
  - Metadata is enriched through the Deezer public API (ISRC, album, cover XL, year), with iTunes as a fallback.
- **Accurate matching**, which is the most important part:
  - Prefer a YT Music search by ISRC, then YT Music "songs" search, then a regular YouTube search.
  - Score candidates on:
    - normalized title similarity
    - artist presence in the channel or title (and the "- Topic" channel)
    - duration difference, with a hard reject above about 20 s and a strong penalty above 7 s
    - unwanted variant keywords (live, cover, remix, sped up, slowed, nightcore, 8D, karaoke, instrumental, acoustic, reverb, extended, mashup, reaction and similar), unless the source title also contains them
    - official channel signals
  - A score of at least `match_auto_accept` downloads automatically. A score of at least `match_min_score` goes to `NeedsReview` with the top candidates. Anything lower fails, with the candidates attached.
- **Download:**
  - Use yt-dlp with `-f bestaudio`.
  - For Opus or M4A, remux without re-encoding when possible. MP3 and FLAC go through ffmpeg.
  - Measure loudness with ffmpeg's `ebur128` filter.
  - Embed tags, cover and lyrics with lofty, then insert into the library and emit `library:changed`.
- **Jobs:** use a bounded-concurrency job queue (`concurrent_downloads`) persisted to the `download_jobs` table, with cancel, retry and duplicate skip.

### Library agent
- **Tracks:** track CRUD, search and sort, artists and albums, favorites, tag editing written back to files (lofty), and cover replacement.
- **Playlist covers:** `playlist_set_cover(id, source|null)` takes a path, URL or `data:image/..;base64` URL, stores a square JPEG as `playlist-<id>-<hash>.jpg` in the covers dir, and `null` returns to automatic art.
- **Playlists:** manual playlists with ordering, smart playlists that evaluate `SmartRules`, and M3U import and export.
- **Seeded defaults** (smart playlists created on the first run):
  - Most Played
  - Recently Added (last 30 days)
  - Favorites
  - Never Played
- **Stats:** overview per range, history, and streaks. All times are in local time.
- **Lyrics:** fetch from LRCLIB (`/api/get?track_name&artist_name&album_name&duration`, then `/api/search`) and cache the result. Parse LRC, save manual edits, and store an offset.
- **Radio:**
  - Local radio from a scored similarity mix.
  - Online suggestions from Deezer (`/search`, `/artist/{id}/related`, `/artist/{id}/top`).

### Frontend agent

See the frontend section in the agent brief. In short:
- **Stack:** Svelte 5 runes, no heavy UI framework, `@lucide/svelte` icons.
- **Look:** a frameless window with a custom titlebar, and dark and light themes. The accent color can come automatically from the cover art.
- **Rearrangeable UI:**
  - drag-to-reorder sidebar and home widgets
  - resizable and collapsible side panels (queue, lyrics, now playing)
  - column chooser and reorder in track lists
  - the layout is persisted in `settings.uiLayout`
- **Mini-player:** render it when `getCurrentWindow().label === 'mini'`.

### Extension registries

Themes, layout presets, visualizers, fullscreen styles and plugins are auto-discovered: adding one file (or, for a plugin, one folder) registers it. The contract, the token and font reference, perf rules and the browser-mock QA URL params (`?theme=&layout=&fs=&viz=&lyrics=1&play&plugins=`) are in [`docs/EXTENDING.md`](docs/EXTENDING.md).

| Registry | Folder | Host |
|---|---|---|
| Themes | `src/lib/themes/presets/*.ts` | `themes/manager.svelte.ts` (`data-theme`, tokens, lazy fonts, accent) |
| Layouts | `src/lib/layouts/presets/*.ts` | `stores/layout.svelte.ts` + `layouts/registry.ts` (`applyLayout`, undo) |
| Appearances | `src/lib/appearances/presets/*.ts` (+ `skins/<id>/`) | `appearances/registry.ts` (`applyAppearance`, undo, `skinComponent`, `word`) + `appearances/manager.svelte.ts` (`data-skin`, skin CSS); hosts: `App.svelte` (player bar, sidebar), `Sidebar.svelte` (nav items), `TrackTable.svelte` (rows) |
| Visualizers | `src/lib/visualizers/presets/*.ts` | `components/Visualizer.svelte` |
| Fullscreen styles | `src/lib/fullscreen/styles/*.svelte` | `components/Fullscreen.svelte` + `fullscreen/kit` |
| Plugins | `src/lib/plugins/<id>/index.ts` | `plugins/host.svelte.ts` + `plugins/slots.svelte.ts` |

Plugin overlay windows use labels `overlay-<pluginId>[--<name>]` (commands `window_open_overlay` / `window_close_overlay` / `window_set_click_through` / `window_list_overlays` / `app_notify`, all async). They are ignored by the main-window close/tray logic and by window-state saving.

## Downloader isolation

Checked in December 2026 (Phase 0). The player, library and scanner never use the download job queue: playing, scanning, watching folders, online matching, stats and lyrics all work with no download ever enqueued, and `DownloadManager` is only reached through `state.downloads` from `commands/download.rs` and the browser bridge. At startup `DownloadManager::build` restores and resumes the jobs in `download_jobs`, which is a no-op when the table is empty.

`download/` can't be deleted as it stands, because other modules use some of its helpers. To remove it (or build without it), this would have to change:

| Used from `download/` | By | Move it to |
|---|---|---|
| `tools::{tool_in, FFMPEG_EXE, host_env}` | `audio/mod.rs` (ffmpeg path for the fallback decoder), `audio/ffdec.rs` (AppImage-clean env for ffmpeg) | a shared `tools` module (paths, `host_env`, `command`), keeping the install/update code with the downloader or there |
| `tools::{ytdlp_in, command}`, `is_http_url` | `library/lyrics/providers.rs` (YouTube captions via yt-dlp) | the same `tools` module; without yt-dlp that provider just returns nothing |
| `tagging::process_cover` | `library/scan/covers.rs`, `library/online/mod.rs` | a shared image helper (e.g. `library/covers.rs`) |
| `is_public_http_url`, `read_limited`, `MAX_IMAGE_BYTES` | `library/tracks.rs` (cover from URL) | a shared `net` helper |
| `sources::resolve`, `state.downloads` | `bridge/` (`POST /api/add`, `/api/jobs`) | the bridge would lose those endpoints, or the whole bridge goes with the downloader |
| `DownloadManager` | `state.rs` (`AppState.downloads`), `lib.rs` (construction and the `download_*` / `tools_*` commands) | remove the field and the command registrations |

On the frontend: the Downloads view and `stores/downloads.svelte.ts`, Discover's "get" buttons (`stores/discover.svelte.ts`), the review modal, the clipboard-catcher plugin and the navigation entries (`Sidebar`, `TopNav`). `tools_status` / `tools_install` are also used by Settings > Library folders to install ffmpeg for the less common formats, so that button needs a home outside the downloader. The `download_jobs` table and the `concurrent_downloads` / `music_dir` settings stay (migrations are append-only); `music_dir` is also a library root.

## Library folders and scanning

Code: `library/scan/` (`walk`, `tags`, `asf`, `filename`, `covers`, `group`, plus the orchestrator-owned contract files `formats` and `status`), `library/files.rs`, commands in `commands/scan.rs`.

- **Roots:** `settings.library_folders` (default: the OS Music folder, `Paths.user_music_dir`, filled on first load) plus `music_dir`. Walked recursively without following symlinks or junctions. `.`-prefixed folders, hidden and system folders (Windows attributes), `.`-prefixed files on Linux, `$RECYCLE.BIN`, `System Volume Information` and the app data folder are skipped. A root that can't be opened goes into `ScanStatus.unavailableFolders`, and its tracks are never treated as missing.
- **Files are never modified.** Tags are read with lofty (read-only), WMA/ASF with the parser in `asf.rs`, other containers with a symphonia probe, and as a last resort from the path (`Artist - Title`, `01 Title`, `Artist/Album/NN Title`). Covers (embedded art, or a `cover`/`folder`/`front`/`albumart*` image in the folder) are copied into `covers_dir` as `local-<sha>.jpg`. For tracks with `source = 'local'`, tag edits and cover changes are DB-only (`user_edited = 1` keeps them across rescans). Downloads still get tags written into their files. Deleting with `deleteFiles = true` is an explicit user action and removes every file of the track.
- **Formats:** `scan/formats.rs`. `NATIVE` formats are decoded by symphonia. `FFMPEG` formats (wma, ape, wv, mpc, tta, ac3, dsf, …) are added to the library but need ffmpeg to play (`ScanStatus.needsFfmpeg` counts them while ffmpeg is missing).
- **OneDrive (Windows only):** cloud-only placeholders (`RECALL_ON_DATA_ACCESS` / `RECALL_ON_OPEN` / `OFFLINE` attributes) are never opened, so a scan doesn't download them. They are counted in `skippedCloud` and never treated as missing.
- **Incremental:** unchanged files (same path, size and mtime in `track_files`) are skipped unless `library_scan(full = true)`. Files are read by 2–6 threads and written in batches. New tracks get `source = 'local'`, `added_at` = file mtime (so a first scan doesn't flood Recently Added) and `match_status = 'pending'`.
- **Several files per track:** `track_files` holds every file of every track, the primary one included. `tracks.path/format/bitrate_kbps/file_size/duration_ms` mirror the primary. With `group_duplicates`, a new file joins an existing track when the ISRCs are equal, or when the normalized title and primary artist match (variants such as live and remix stay apart) and the durations are within 3 s. A pair is never grouped when the artist is unknown, or when both files carry album + track number and they differ. Primary = lossless first, then bitrate, sample rate and size, unless the user pinned one (`primary_pinned`). `library_split_file`, `library_merge_tracks` and `library_set_primary_file` undo or adjust grouping.
- **Pruning:** a vanished file loses its `track_files` row (only when its root is reachable) and the best remaining file is promoted. A track with no files left goes through `removal::remove_or_ask`. Local tracks whose files all lie outside every root (a folder was removed in Settings) are removed from the library, never from disk. Downloads are never pruned for being outside the roots.
- **Lifecycle:** `scan::init` scans about 3 s after launch when `scan_on_startup` is set. A changed set of roots in `settings:changed` triggers a rescan. One scan runs at a time, and a request during a scan queues one more. When a scan finishes it calls `online::spawn_worker`.
- **Progress:** `ScanStatus` through `scan::status::update`, emitted as `library:scan` (about 8/s). `library:changed` is emitted every ~2.5 s during a scan, in chunks of up to 5000 ids.

## Online matching

Code: `library/online/` (`mod`, `score`, `net`, `apply`, fixtures in `online/fixtures/`), commands in `commands/matching.rs` (`library_match_candidates`, `library_apply_match`, `library_rematch`).

- **Goal:** tracks from the folder scan (`match_status = 'pending'`) are looked up on Deezer, with iTunes as a fallback. Only a confident match fills in info the file lacks. Files are never changed, and title and artist are never overwritten. If there is no confident match, the status becomes `'none'` and nothing is applied.
- **Worker:** `online::spawn_worker(app)` is a no-op if a worker is running or `match_online` is off. It handles pending tracks oldest first, 3 at a time, within Deezer's limit (40 requests / 5 s). It backs off on quota errors and stops quietly when offline; tracks stay pending in the DB.
- **Lookup:** the file's ISRC (`/track/isrc:`), else a Deezer fielded search and then a plain search, else iTunes. Details come from `/track/{id}` and `/album/{id}` (cached in memory).
- **Auto-accept rule** (`score::decide`), all of these:
  - title similarity ≥ 0.90
  - artist similarity ≥ 0.85 (lead artists)
  - the same variant words on both sides (live, remix, acoustic, instrumental, sped up, …)
  - duration within 3 s when both are known (more than 5 s apart is rejected)
  - overall score ≥ 0.85
  - a margin of ≥ 0.05 over the next different recording

  An equal ISRC is always confident. A track with no real artist or a generic title ("Track 01") is never auto-matched.
- **Applying:** only empty `album, album_artist, genre, year, track_no, isrc, cover_url` and `cover_path` (`covers/match-<hash>.jpg`) are filled. The filled columns are recorded in `track_matches.filled` and the candidate in `data`.
- **Clearing:** `library_apply_match(id, null)` nulls exactly the recorded columns (unless the user edited them since), deletes the match cover and sets status `'manual'`. Choosing another candidate clears first, then applies.
- **Statuses:** `''` (downloads), `pending`, `matched`, `none`, `manual`. `Track.matchProvider` (`deezer`/`itunes`) comes from `track_matches.provider_id`.

## Folder watcher

`library/watcher.rs` watches every library folder plus `music_dir` recursively (nested roots merged; `notify` + `notify-debouncer-full`) and restarts on `settings:changed`. It works on `track_files` rows.

- **New and changed files:** when `watch_library_folders` is on, an audio file is imported with `scan::import_paths` after 4 s without changes. `.part` and temp files are skipped. A download's finished file isn't imported twice, because `tracks::insert` claims the path.
- **Renames:** a rename (`RenameMode::Both`, file or folder) rewrites the `track_files.path`, and `tracks.path` too when it was the primary. If only a remove and a create arrive, a disappeared file is paired with a new one of the same extension and size.
- **Removals** (when `removeMissingTracks` is on):
  - A removed audio file waits 2 s and is dropped only if it is still missing (sync tools delete and recreate). Its file row goes and the best remaining file is promoted.
  - A track with no files left is removed through `library::removal::remove_tracks` (shared with `library_delete_tracks`). That takes tracks out of the player queue, deletes the DB rows, and emits `library:changed` and `playlists:changed`.
  - `removal::guard` checks reachability per root. Nothing is removed automatically if the file's root is unreachable (an unplugged drive), or if more than 50% of a library of 5 or more tracks is missing at once. `library:missing` is emitted instead.
- **Moved files (relocation):** a new file is matched to an orphan `track_files` row (file gone under a reachable root) by size + mtime, or by size + duration (±1 s) + normalized title/artist, only on a unique match both ways. The row is moved to the new path, so the track id and its likes, plays and playlists stay. Runs in the scan before `prune` and in `import_paths`. The watcher postpones a pending removal while created files are still settling.
- **Startup:** with `scan_on_startup` on, the watcher skips its own missing check (the scan prunes after relocating). With it off, missing tracks at startup trigger a scan instead of a direct removal. The mass-missing guard uses the library size from before the scan (`CoreResult.tracks_before`).
- A root that is unreachable when the watcher starts is watched only after the next settings change or restart.

## Updates

`updater.rs` + `commands/updates.rs`, using `tauri-plugin-updater`. **Check and notify only; nothing installs without a click.**

- **Checks:** about 20 s after startup and then every 12 h while `settings.check_updates` is on (default on; automatic checks are skipped in debug builds). Failures are silent (`UpdateStatus.lastError`, log). The endpoint is `releases/latest/download/latest.json` on GitHub.
- **Notice:** a quiet row at the bottom of the sidebar (hidden for a skipped version or after "Later" for the session). The update dialog opens only on click: Update and restart / Later / Skip this version.
- **Install:** `updates_install` downloads (progress in `updates:status`), saves the player session, then installs. Windows: the NSIS installer in passive mode, which closes and reopens Foxtrot. Linux: only an AppImage (`$APPIMAGE` set) replaces itself; a .deb or other install gets a link to the release page instead (`updater::can_self_install`).
- **Changelog once:** `updater::record_launch` (setup, before settings load) stores `last_run_version` and exposes `VersionInfo { current, previous }` via `app_version_info`. A library that predates version tracking counts as `previous = 0.1.0`. The frontend shows `CHANGELOG.md` sections newer than `previous` once when `settings.show_changelog` is on.
- **Signing:** the private key is `%USERPROFILE%/.tauri/foxtrot-updater.key` on the release machine (empty password, never in the repo); the public key is in `tauri.conf.json`. Losing the key means existing installs cannot verify new updates.
- **Releasing:** bump the version in `tauri.conf.json`, `Cargo.toml` and `package.json`, add a `CHANGELOG.md` section, run `npm run release:build`, then attach the installer, its `.sig` and `latest.json` from `release/` to a GitHub release `v<version>`.

## Browser bridge

`src-tauri/src/bridge/` runs a small `tiny_http` server on `127.0.0.1:<settings.bridge_port>` (default 47823, switch `bridge_enabled`). It restarts when either setting changes. If the port is busy it logs a warning and `bridge_status` reports the error (shown in Settings > Integrations).

- **Auth:** every `/api/*` request except `GET /api/ping` needs `X-Foxtrot-Token: <settings.bridge_token>` (32 hex chars, generated on first run, regenerate with `bridge_regenerate_token`). A wrong or missing token gives 401 `{error}`.
- **Origin:** a request with an `Origin` header that is not `moz-extension://` or `chrome-extension://` gets 403. CORS headers are only sent for extension origins; `OPTIONS` preflights are answered for them.
- **Body:** limited to 64 KB.

| Endpoint | Result |
|---|---|
| `GET /api/ping` | `{app:"foxtrot", version, authed}` |
| `POST /api/add` `{url, playlistId?, wholePlaylist?}` | `{title, count, jobIds[], duplicates}`. Resolves via `download::sources::resolve` and enqueues like `download_enqueue`. YouTube watch URLs with `&list=` add only that video unless `wholePlaylist` is true. Emits `bridge:added` (same payload). |
| `GET /api/jobs?ids=a,b` | `[{id, status, progress, title, artist, error, trackId}]` (`status` = `DownloadStatus` camelCase) |
| `GET /api/playlists` | `[{id, name}]`, manual playlists only |

Commands: `bridge_status() -> {running, port, error}`, `bridge_regenerate_token() -> string`. Event: `bridge:added`.

## YouTube feed

Code: `src-tauri/src/youtube_account/` (`parse`, `token`, `oauth`, `api`, `feed`, `mod`), commands in `commands/youtube.rs`.

**Official only:** the app talks to Google's OAuth endpoints and the YouTube Data API v3 (`https://www.googleapis.com/youtube/v3`) with the single scope `youtube.readonly`. No cookies, no scraping, no unofficial endpoints, and nothing is ever written to YouTube.

**Contract** (models in `models.rs`): `YtAccountStatus`, `YtVideo`, `YtChannel`, `YtPlaylist`, `YtFeed`; settings `youtube_client_id` / `youtube_client_secret`. Commands: `youtube_status`, `youtube_sign_in`, `youtube_sign_in_cancel`, `youtube_sign_out`, `youtube_feed(refresh)`, `youtube_channels`, `youtube_set_channel_included(channelId, included)`, `youtube_playlist_items(playlistId)`. Events: `youtube:status` (`YtAccountStatus`: sign-in started, finished, failed or cancelled) and `youtube:updated` (`YtFeed`: a background refresh finished).

**Sign-in (installed-app flow):** PKCE S256, a random `state` that must match on return, and a loopback redirect `http://127.0.0.1:<random port>` served by a one-shot tokio listener. The URL (with `access_type=offline&prompt=consent`) opens in the system browser through the opener plugin. The wait is at most 5 minutes and `youtube_sign_in_cancel` ends it. Only one sign-in runs at a time. The client is `BUILTIN_CLIENT` (a placeholder in `youtube_account/mod.rs`) unless `settings.youtube_client_id` is set. Google "Desktop app" clients need the client secret at the token endpoint even with PKCE; that secret is not confidential.

**Tokens:** the refresh token is in the OS credential store (`keyring`: Windows Credential Manager, Secret Service on Linux; service `app.foxtrot.player`, user `youtube-refresh-token`). If the store is unavailable it falls back to kv `yt_token_fallback` (logged). The access token lives in memory only, refreshed when expired or on a 401. `invalid_grant` on refresh means signed out and the token is deleted. Tokens are never in `settings.json` or logs. Sign-out revokes the token at Google (best effort), deletes it, and removes every `yt_*` kv key.

**Feed:**

- *Music filter:* `categoryId == "10"`, or a channel title ending in " - Topic" or containing "VEVO".
- *Channels:* `music_guess` = Topic/VEVO channel, or at least half of its 10 latest uploads are music (stored per channel in kv `yt_channel_guess` after each fetch). `included` = the user's choice (kv `yt_channel_prefs`, id to bool), else `music_guess`. Explicitly excluded channels are not fetched.
- *Uploads:* up to 150 channels (explicit includes first, then likely music, then unknown), the uploads playlist is the channel id with `UC` replaced by `UU` (latest 10, a 404 means empty), then `videos` for category and duration. Music videos from included channels, plus every upload of explicitly included channels; newest first, at most 60 days old, at most 200.
- *Liked:* `videos?myRating=like`, 2 pages, music only, in like order. *Playlists:* `playlists?mine=true`. `youtube_playlist_items` returns up to 200 items of a playlist without the music filter.
- *Titles:* "Artist - Title" (also en/em dash and " | ") with noise such as "(Official Video)" stripped; Topic channels give artist = channel name; otherwise artist = channel title without a VEVO/Official affix.
- *Caching:* kv `yt_feed` (with `fetchedAt`) is fresh for 1 hour; kv `yt_subs` (subscriptions) and `yt_me` (channel name and avatar) are also cached. A stale feed is returned at once and refreshed in the background (`youtube:updated`); `refresh = true` or no cache fetches first. Two refreshes never run at once. Changing a channel's included flag marks the cached feed stale.

**Quota:** the API allows 10,000 units a day per project and every call here costs 1 unit. A full refresh is about 150 (uploads) + up to 10 (subscription pages) + about 30 (video details) + a few more, so roughly 200 units. A 403 `quotaExceeded` becomes "YouTube's daily limit for this app is used up. Try again tomorrow." and network failures become "Can't reach YouTube. Check your internet connection."

*Tests:* `cargo test --lib youtube` (parsing, durations, music filter, UC to UU, the RFC 7636 PKCE vector, included/guess logic, JSON fixtures; no network).

## Recommendations

Code: `src-tauri/src/library/recommend/` (`taste`, `names`, `deezer`, `fetch`, `assemble`, `feedback`, `mod`), commands in `commands/recommend.rs`.

**Contract** (models in `models.rs`, camelCase, mirrored in `src/lib/api/types.ts`):

- `TasteProfile { topArtists: WeightedName[], topGenres: WeightedName[], playsConsidered, favoritesConsidered }`, `WeightedName { name, weight }` (weight normalised 0..1).
- `Recommendation { id /* "deezer:<id>" */, title, artist, album?, durationMs?, coverUrl?, isrc?, previewUrl? /* 30 s https mp3 */, reason, seedTrackId?, seedArtist?, score, libraryTrackId? }`
- `RecSection { id, title, subtitle?, kind: "becauseTrack"|"similarArtists"|"moreFrom"|"genre"|"deepCuts"|"fresh", items }`
- `RecommendationFeed { generatedAt, profile, sections, coldStart }`
- Commands: `recommend_feed(refresh) -> RecommendationFeed`, `recommend_feedback(id, artist, action) -> ()` (`action`: `notInterested` | `dislikeArtist` | `got` | `undo`), `recommend_profile() -> TasteProfile`.
- Event: `recommend:updated` (`RecommendationFeed`), emitted after a background refresh finishes.
- Getting a song: `download_enqueue([{ track: ResolvedTrack{title, artist, album, durationMs, isrc, coverUrl, origin:"deezer", audioUrl:null, ...}, addToPlaylist:null, forceUrl:null }])`, then `recommend_feedback(id, artist, "got")`.

**How it works**

- *Taste:* per play, completed = 1, partial = listened/duration, skipped = -0.6, times a 30-day half-life decay. Artists also get +3 per favorite track and +0.3 per library track (capped at 3). Genres work the same way (tags are normalised: "jpop", "J Pop" and "J-Pop" are one genre). Seed tracks = plays x recency + favorite. Artist strings are reduced to the primary artist ("A / B", "A feat. B", "A, B", "A x B", "- Topic").
- *Candidates* (public Deezer API, no key; concurrency 4, 8 s timeout, hard budget of 58 requests, about 40 in practice): the top 6 seed artists are resolved by search (ids cached in kv `deezer_artist_ids`); then `/artist/{id}/related` + `/top` (similar artists), `/artist/{id}/radio` of the top seed tracks' artists ("because you liked"), `/artist/{id}/albums` + `/album/{id}/tracks` (fresh = release in the last 12 months, deep cuts = least popular album tracks outside the artist's top list) and `/chart/{genre}/tracks` for the top genres.
- *Scoring:* `affinity x source weight / (1 + 0.06 x position)` (x0.9 for chart megahits) plus a small novelty / freshness bonus. Deterministic: ties break by id.
- *Filtering:* tracks already in the library (ISRC or normalised title + primary artist), feedback-excluded ids, disliked artists, karaoke / tribute artists, and live / remix / instrumental / sped-up variants (unless 10% or more of the library is such) are dropped. Duplicates across sections keep the best score. At most 2 per artist per section and 10 items per section; a section needs 4 items; at most 6 sections, one per kind first.
- *Cold start:* fewer than 15 qualifying plays means seeds come from favorites and library artists (`coldStart: true`). An empty library gets a single "fresh" section from `/chart`.
- *Caching:* the feed is stored in kv `rec_feed` for 12 h. A stale feed is returned at once and refreshed in the background (`recommend:updated`); `refresh = true` or no cache builds synchronously. Cached feeds are re-filtered on every read against current feedback and library, so a song that was just downloaded disappears. Feedback is in kv `rec_feedback`.
- *Tests:* `cargo test --lib recommend` (fixtures in `recommend/fixtures/` are trimmed real Deezer responses); the live test runs with `-- --ignored --nocapture`.
