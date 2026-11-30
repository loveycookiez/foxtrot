# Foxtrot: architecture and team contract

Foxtrot is a local music player and downloader. It is a Tauri 2 app with a Rust backend (`src-tauri/`) and a Svelte 5 + TypeScript frontend (`src/`). The target platform is Windows.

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
   - Stop it gracefully with `taskkill /IM foxtrot.exe` (never `/F` or `Stop-Process -Force`), then stop its vite server. Force-killed windows leave ghost entries in Alt+Tab.
   - Browser automation must use an isolated `--user-data-dir`.
   - The user's everyday app is the release build `src-tauri/target/release/foxtrot.exe` (`npm run app:build`).

## Ownership

| Area | Owner | Files |
|---|---|---|
| Bootstrap, tray, windows, config | orchestrator | `lib.rs`, `main.rs`, `state.rs`, `error.rs`, `models.rs`, `commands/mod.rs`, `commands/window.rs`, `tauri.conf.json`, `capabilities/` |
| Audio engine, queue, media keys, Discord | **audio agent** | `src-tauri/src/audio/**`, `src-tauri/src/integrations/**`, `commands/player.rs` |
| Downloader and matching | **download agent** | `src-tauri/src/download/**`, `commands/download.rs` |
| Data layer | **library agent** | `src-tauri/src/db/**` (append migrations only), `src-tauri/src/library/**`, `commands/{library,playlists,stats,lyrics,radio,settings}.rs` |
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
| `library:changed` | `{ trackIds: number[] }` | tracks added, edited or deleted (the download and library agents emit this) |
| `playlists:changed` | `null` | any playlist change |
| `settings:changed` | `Settings` | after `settings_update` |
| `recommend:updated` | `RecommendationFeed` | a background refresh of a stale cached feed finished |
| `library:removed-missing` | `{ count, titles }` (first 3 titles) | the folder watcher or startup check removed tracks whose files were deleted |
| `library:missing` | `{ count, reason }` (`music-dir-unavailable` or `mass-missing`) | missing tracks were NOT removed (safety guard); the UI asks, then calls `library_find_missing` + `library_delete_tracks(ids, false)` |

## Storage

- **Database:** `%APPDATA%/app.foxtrot.player/library.db`. The schema is in `db/mod.rs`, and the `kv` table holds `settings`, `player_session` and `spotify_token`.
- **Covers:** `<app_data>/covers/<sha-or-id>.jpg`, max 1000 px, JPEG quality 90. The frontend shows them with `convertFileSrc(path)` through the asset protocol.
- **Music files:** `settings.music_dir` (default `~/Music/Foxtrot`), named by `filename_template`.
- **Tools:** `<app_data>/tools/yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`. They are downloaded on first use and the user can update them.

## Feature responsibilities

### Audio agent
- **Decoding and output:** decode with symphonia, resample with rubato to the device rate, output through cpal. Device selection comes from `settings.output_device`.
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
  - souvlaki SMTC, for the Windows media flyout and hardware media keys. It needs the main window HWND.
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
| Visualizers | `src/lib/visualizers/presets/*.ts` | `components/Visualizer.svelte` |
| Fullscreen styles | `src/lib/fullscreen/styles/*.svelte` | `components/Fullscreen.svelte` + `fullscreen/kit` |
| Plugins | `src/lib/plugins/<id>/index.ts` | `plugins/host.svelte.ts` + `plugins/slots.svelte.ts` |

Plugin overlay windows use labels `overlay-<pluginId>[--<name>]` (commands `window_open_overlay` / `window_close_overlay` / `window_set_click_through` / `window_list_overlays` / `app_notify`, all async). They are ignored by the main-window close/tray logic and by window-state saving.

## Folder watcher

`library/watcher.rs` watches `settings.music_dir` recursively (`notify` + `notify-debouncer-full`) while `settings.removeMissingTracks` is on, and restarts on `settings:changed`.

- Only removals and renames matter. Create and modify events are ignored (no auto-import), except that a created file may complete a rename.
- A rename (`RenameMode::Both`, file or folder) rewrites the track `path`. If only a remove and a create arrive, a disappeared file is paired with a new one of the same extension and size.
- A removed audio file waits 2 s and is dropped from the library only if it is still missing (sync tools delete and recreate).
- Removal goes through `library::removal::remove_tracks` (shared with `library_delete_tracks`): it takes tracks out of the player queue, deletes the DB rows, emits `library:changed` and `playlists:changed`.
- `removal::guard`: nothing is removed automatically if the music folder is unreachable or more than 50% of a library of 5 or more tracks is missing at once. `library:missing` is emitted instead.
- About 5 s after launch the same check runs for the whole library (`find_missing`).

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
