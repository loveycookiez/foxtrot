//! OWNER: orchestrator. Main / mini-player window management.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::error::{AppError, AppResult};

pub const MINI_LABEL: &str = "mini";

/// The frontend decides what to render from `getCurrentWindow().label` ("main" | "mini").
///
/// MUST stay `async`: creating a window from a synchronous command deadlocks the event
/// loop on Windows (window appears white and frozen).
#[tauri::command]
pub async fn window_toggle_mini(app: AppHandle) -> AppResult<()> {
    toggle_mini(&app)
}

/// Safe to call from the main thread (tray/menu handlers) or async contexts.
pub fn toggle_mini(app: &AppHandle) -> AppResult<()> {
    let app = app.clone();
    if let Some(w) = app.get_webview_window(MINI_LABEL) {
        w.close()?;
        show_main(&app);
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, MINI_LABEL, WebviewUrl::App("index.html".into()))
        .title("Foxtrot Mini")
        .inner_size(360.0, 140.0)
        .min_inner_size(300.0, 110.0)
        .resizable(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(false)
        .build()?;
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }
    Ok(())
}

#[tauri::command]
pub async fn window_show_main(app: AppHandle) -> AppResult<()> {
    show_main(&app);
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ---------------------------------------------------------------------------
// Plugin overlay windows ("overlay-<pluginId>[-suffix]").
//
// The frontend renders the plugin's registered overlay component when the
// window label starts with `overlay-`. Overlays never take part in the main
// window close/tray logic (lib.rs ignores every label except "main"/"mini").
// ---------------------------------------------------------------------------

pub const OVERLAY_PREFIX: &str = "overlay-";

/// Validate an overlay label: `overlay-` + 1..=64 chars of `[A-Za-z0-9_-]`.
pub fn valid_overlay_label(label: &str) -> bool {
    match label.strip_prefix(OVERLAY_PREFIX) {
        Some(rest) => {
            !rest.is_empty()
                && rest.len() <= 64
                && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        None => false,
    }
}

fn check_label(label: &str) -> AppResult<()> {
    if valid_overlay_label(label) {
        Ok(())
    } else {
        Err(AppError::Invalid(format!(
            "overlay label must be \"{OVERLAY_PREFIX}\" followed by letters, digits, '-' or '_' (got {label:?})"
        )))
    }
}

/// Open (or re-configure and show) a plugin overlay window.
///
/// MUST stay `async`: creating a window from a synchronous command deadlocks on Windows.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn window_open_overlay(
    app: AppHandle,
    label: String,
    width: f64,
    height: f64,
    always_on_top: bool,
    transparent: bool,
    decorations: bool,
    click_through: bool,
    x: Option<f64>,
    y: Option<f64>,
    skip_taskbar: Option<bool>,
    title: Option<String>,
) -> AppResult<()> {
    check_label(&label)?;
    let width = width.clamp(40.0, 8000.0);
    let height = height.clamp(24.0, 8000.0);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.set_size(tauri::LogicalSize::new(width, height));
        if let (Some(x), Some(y)) = (x, y) {
            let _ = w.set_position(tauri::LogicalPosition::new(x, y));
        }
        let _ = w.set_always_on_top(always_on_top);
        let _ = w.set_decorations(decorations);
        let _ = w.set_ignore_cursor_events(click_through);
        let _ = w.show();
        return Ok(());
    }
    let mut b = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(title.unwrap_or_else(|| "Foxtrot overlay".into()))
        .inner_size(width, height)
        .resizable(decorations)
        .decorations(decorations)
        .always_on_top(always_on_top)
        .skip_taskbar(skip_taskbar.unwrap_or(true))
        .focused(false)
        .shadow(!transparent);
    b = b.transparent(transparent);
    if let (Some(x), Some(y)) = (x, y) {
        b = b.position(x, y);
    } else {
        b = b.center();
    }
    let w = b.build()?;
    if click_through {
        let _ = w.set_ignore_cursor_events(true);
    }
    Ok(())
}

/// Close a plugin overlay window. Closing a window that is not open is not an error.
#[tauri::command]
pub async fn window_close_overlay(app: AppHandle, label: String) -> AppResult<()> {
    check_label(&label)?;
    if let Some(w) = app.get_webview_window(&label) {
        w.close()?;
    }
    Ok(())
}

/// Make an overlay window ignore (or receive again) mouse input.
#[tauri::command]
pub async fn window_set_click_through(app: AppHandle, label: String, enabled: bool) -> AppResult<()> {
    check_label(&label)?;
    let w = app
        .get_webview_window(&label)
        .ok_or_else(|| AppError::NotFound(format!("window {label}")))?;
    w.set_ignore_cursor_events(enabled)?;
    Ok(())
}

/// Labels of the currently open overlay windows.
#[tauri::command]
pub async fn window_list_overlays(app: AppHandle) -> AppResult<Vec<String>> {
    let mut v: Vec<String> =
        app.webview_windows().into_keys().filter(|l| l.starts_with(OVERLAY_PREFIX)).collect();
    v.sort();
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::valid_overlay_label;

    #[test]
    fn overlay_labels() {
        assert!(valid_overlay_label("overlay-lyrics"));
        assert!(valid_overlay_label("overlay-my_plugin-2"));
        assert!(!valid_overlay_label("overlay-"));
        assert!(!valid_overlay_label("main"));
        assert!(!valid_overlay_label("mini"));
        assert!(!valid_overlay_label("overlay-a/b"));
        assert!(!valid_overlay_label("overlay-a b"));
        assert!(!valid_overlay_label(&format!("overlay-{}", "x".repeat(65))));
    }
}

/// Show a native OS notification (used by the frontend plugin API's `notify`).
#[tauri::command]
pub async fn app_notify(app: AppHandle, title: String, body: Option<String>) -> AppResult<()> {
    use tauri_plugin_notification::NotificationExt;
    let mut n = app.notification().builder().title(title);
    if let Some(b) = body.filter(|b| !b.is_empty()) {
        n = n.body(b);
    }
    n.show().map_err(|e| AppError::Other(format!("notification failed: {e}")))?;
    Ok(())
}
