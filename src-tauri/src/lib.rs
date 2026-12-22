//! OWNER: orchestrator. App bootstrap: plugins, state, tray, command registration.

pub mod audio;
pub mod bridge;
pub mod commands;
pub mod db;
pub mod download;
pub mod error;
pub mod integrations;
pub mod library;
pub mod models;
pub mod state;
pub mod updater;
pub mod youtube_account;

use std::sync::Arc;

use parking_lot::RwLock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

use crate::state::{AppState, Paths};

/// The asset protocol serves only the covers dir (static scope) plus the current music dir.
/// Tauri scopes can only grow at runtime, so a music dir changed this session stays allowed
/// until restart; after restart only the configured one is.
pub fn allow_asset_dirs(app: &AppHandle, paths: &Paths, music_dir: &str) {
    let scope = app.asset_protocol_scope();
    if let Err(e) = scope.allow_directory(&paths.covers_dir, true) {
        log::warn!("asset scope (covers): {e}");
    }
    if !music_dir.trim().is_empty() {
        if let Err(e) = scope.allow_directory(music_dir, true) {
            log::warn!("asset scope (music dir): {e}");
        }
    }
}

fn build_paths(app: &AppHandle) -> anyhow::Result<Paths> {
    let app_data = app.path().app_data_dir()?;
    let music = app
        .path()
        .audio_dir()
        .or_else(|_| app.path().home_dir().map(|h| h.join("Music")))?;
    let default_music_dir = music.join("Foxtrot");
    let user_music_dir = music.clone();
    let p = Paths {
        db_file: app_data.join("library.db"),
        covers_dir: app_data.join("covers"),
        tools_dir: app_data.join("tools"),
        temp_dir: app_data.join("tmp"),
        default_music_dir,
        user_music_dir,
        app_data,
    };
    for d in [&p.app_data, &p.covers_dir, &p.tools_dir, &p.temp_dir] {
        std::fs::create_dir_all(d)?;
    }
    Ok(p)
}

/// Save the session, stop audio and exit — guaranteed. A watchdog ends the process if the
/// normal exit path stalls (a blocked thread, a plugin, a driver call), so Foxtrot can never
/// linger as an invisible background process after its window is gone.
fn quit_app(app: &AppHandle) {
    let _ = std::thread::Builder::new().name("exit-watchdog".into()).spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(4));
        log::warn!("normal exit stalled for 4 s; forcing process exit");
        std::process::exit(0);
    });
    app.state::<AppState>().player.shutdown();
    app.exit(0);
}

/// Unix: SIGTERM (logout, shutdown, `kill`) and SIGINT (Ctrl+C) quit like the tray's Quit, so
/// the queue and position are saved instead of the process just ending. A second signal while
/// quitting is ignored; the watchdog in `quit_app` still guarantees the exit.
#[cfg(unix)]
fn handle_quit_signals(app: &AppHandle) {
    use tokio::signal::unix::{signal, SignalKind};
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (mut term, mut int) = match (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) {
            (Ok(t), Ok(i)) => (t, i),
            (Err(e), _) | (_, Err(e)) => {
                log::warn!("can't listen for quit signals: {e}");
                return;
            }
        };
        let name = tokio::select! {
            _ = term.recv() => "SIGTERM",
            _ = int.recv() => "SIGINT",
        };
        log::info!("{name} received: saving the session and quitting");
        // quit_app blocks while the audio thread saves the session.
        let _ = tauri::async_runtime::spawn_blocking(move || quit_app(&app)).await;
    });
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?;
    let mini = MenuItem::with_id(app, "mini", "Toggle mini player", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Show Foxtrot", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &prev, &next, &sep, &mini, &show, &sep2, &quit])?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().cloned().expect("icon"))
        .tooltip("Foxtrot")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| {
            let st = app.state::<AppState>();
            match ev.id().as_ref() {
                "toggle" => drop(commands::player::player_toggle(st)),
                "next" => drop(commands::player::player_next(st)),
                "prev" => drop(commands::player::player_prev(st)),
                "mini" => drop(commands::window::toggle_mini(app)),
                "show" => commands::window::show_main(app),
                "quit" => quit_app(app),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                commands::window::show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Linux X11: WebKitGTK's DMA-BUF renderer leaves the window blank on some drivers (seen with
/// NVIDIA's proprietary driver under X11/XWayland: "Failed to create GBM buffer"). Turn it off
/// for X11 sessions unless the user set the variable. Wayland renders fine and keeps it.
#[cfg(target_os = "linux")]
fn webkit_x11_workaround() {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    if std::env::var_os(VAR).is_none() && is_x11_session(get("GDK_BACKEND").as_deref(), get("WAYLAND_DISPLAY").as_deref()) {
        // SAFETY: called first thing in `run`, before any other thread exists.
        unsafe { std::env::set_var(VAR, "1") };
    }
}

/// Will GTK open an X11 window? Its first `GDK_BACKEND` choice wins; without one GTK prefers
/// Wayland when a Wayland display is available.
#[cfg(target_os = "linux")]
fn is_x11_session(gdk_backend: Option<&str>, wayland_display: Option<&str>) -> bool {
    match gdk_backend.and_then(|b| b.split(',').next()).map(str::trim) {
        Some("x11") => true,
        Some("wayland") => false,
        _ => wayland_display.is_none(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    webkit_x11_workaround();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            commands::window::show_main(app);
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&[commands::window::MINI_LABEL])
                // plugin overlay windows manage their own placement
                .with_filter(|label| !label.starts_with(commands::window::OVERLAY_PREFIX))
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) { log::LevelFilter::Debug } else { log::LevelFilter::Info })
                .max_file_size(1_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            let paths = build_paths(&handle)?;
            let db = db::Db::open(&paths.db_file)?;
            // Before settings::load, so a library from a version without version tracking is
            // still recognised as an update (settings are written to kv on first load).
            updater::record_launch(&db);
            let settings = library::settings::load(&db, &paths)?;
            std::fs::create_dir_all(&settings.music_dir).ok();
            allow_asset_dirs(&handle, &paths, &settings.music_dir);
            let settings = Arc::new(RwLock::new(settings));
            let player = audio::PlayerHandle::new(handle.clone(), db.clone(), settings.clone())?;
            let downloads =
                download::DownloadManager::new(handle.clone(), db.clone(), paths.clone(), settings.clone());
            app.manage(AppState { db, paths, settings, player, downloads });
            integrations::init(&handle);
            bridge::start(&handle);
            library::watcher::start(&handle);
            library::scan::init(&handle);
            updater::init(&handle);
            setup_tray(&handle)?;
            #[cfg(unix)]
            handle_quit_signals(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == commands::window::MINI_LABEL {
                // However the mini player goes away (button, Alt+F4, crash), bring main back
                // so the app never ends up with no visible window.
                if let WindowEvent::Destroyed = event {
                    commands::window::show_main(window.app_handle());
                }
                return;
            }
            // Everything except "main" (plugin overlays included) closes on its own and never
            // affects the tray / exit logic below.
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let st = app.state::<AppState>();
                if st.settings.read().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    quit_app(app);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // player
            commands::player::player_get_state,
            commands::player::player_play_tracks,
            commands::player::player_toggle,
            commands::player::player_play,
            commands::player::player_pause,
            commands::player::player_stop,
            commands::player::player_next,
            commands::player::player_prev,
            commands::player::player_seek,
            commands::player::player_set_volume,
            commands::player::player_set_muted,
            commands::player::player_set_shuffle,
            commands::player::player_set_repeat,
            commands::player::player_queue_add,
            commands::player::player_queue_remove,
            commands::player::player_queue_move,
            commands::player::player_queue_jump,
            commands::player::player_queue_clear,
            commands::player::player_set_sleep_timer,
            commands::player::player_list_devices,
            commands::player::player_set_visualizer,
            // library
            commands::library::library_list_tracks,
            commands::library::library_get_track,
            commands::library::library_update_track,
            commands::library::library_delete_tracks,
            commands::library::library_set_favorite,
            commands::library::library_list_artists,
            commands::library::library_list_albums,
            commands::library::library_set_cover,
            commands::library::library_find_missing,
            commands::scan::library_scan,
            commands::scan::library_scan_status,
            commands::scan::library_track_files,
            commands::scan::library_set_primary_file,
            commands::scan::library_split_file,
            commands::scan::library_merge_tracks,
            commands::matching::library_match_candidates,
            commands::matching::library_apply_match,
            commands::matching::library_rematch,
            // playlists
            commands::playlists::playlist_list,
            commands::playlists::playlist_get,
            commands::playlists::playlist_create,
            commands::playlists::playlist_update,
            commands::playlists::playlist_set_cover,
            commands::playlists::playlist_delete,
            commands::playlists::playlist_duplicate,
            commands::playlists::playlist_add_tracks,
            commands::playlists::playlist_remove_tracks,
            commands::playlists::playlist_move_track,
            commands::playlists::playlist_reorder,
            commands::playlists::playlist_preview_smart,
            commands::playlists::playlist_export_m3u,
            commands::playlists::playlist_import_m3u,
            // stats
            commands::stats::stats_overview,
            commands::stats::stats_months,
            commands::stats::stats_compare,
            commands::stats::stats_history,
            commands::stats::stats_clear_history,
            // lyrics
            commands::lyrics::lyrics_get,
            commands::lyrics::lyrics_save,
            commands::lyrics::lyrics_set_offset,
            commands::lyrics::lyrics_search,
            commands::lyrics::lyrics_apply,
            // radio
            commands::radio::radio_from_track,
            commands::radio::radio_suggestions,
            // recommendations
            commands::recommend::recommend_feed,
            commands::recommend::recommend_feedback,
            commands::recommend::recommend_profile,
            commands::recommend::recommend_preview_url,
            // youtube account feed
            commands::youtube::youtube_status,
            commands::youtube::youtube_sign_in,
            commands::youtube::youtube_sign_in_cancel,
            commands::youtube::youtube_sign_out,
            commands::youtube::youtube_feed,
            commands::youtube::youtube_channels,
            commands::youtube::youtube_set_channel_included,
            commands::youtube::youtube_playlist_items,
            // settings
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::settings::app_paths,
            // updates (check + notify; install only on user action)
            commands::updates::updates_status,
            commands::updates::updates_check,
            commands::updates::updates_install,
            commands::updates::updates_skip,
            commands::updates::app_version_info,
            bridge::bridge_status,
            bridge::bridge_regenerate_token,
            // downloads
            commands::download::download_resolve,
            commands::download::download_search,
            commands::download::download_enqueue,
            commands::download::download_list_jobs,
            commands::download::download_cancel,
            commands::download::download_retry,
            commands::download::download_pick_candidate,
            commands::download::download_clear_finished,
            commands::download::tools_status,
            commands::download::tools_install,
            // windows
            commands::window::window_toggle_mini,
            commands::window::window_show_main,
            commands::window::window_open_overlay,
            commands::window::window_close_overlay,
            commands::window::window_set_click_through,
            commands::window::window_list_overlays,
            commands::window::app_notify,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Foxtrot");
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::is_x11_session;

    #[test]
    fn x11_detection() {
        assert!(is_x11_session(Some("x11"), Some("wayland-1")));
        assert!(is_x11_session(Some("x11,wayland"), Some("wayland-1")));
        assert!(!is_x11_session(Some("wayland,x11"), Some("wayland-1")));
        assert!(!is_x11_session(None, Some("wayland-1")));
        assert!(is_x11_session(None, None));
        assert!(!is_x11_session(Some("*"), Some("wayland-1")));
    }
}
