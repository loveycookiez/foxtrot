//! Opt-out update checker. Only checks and notifies; nothing is downloaded or installed
//! until the user calls [`install`]. State is emitted as `updates:status`.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::db::{kv_get, kv_set, Db};
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{UpdateInfo, UpdateStatus, VersionInfo};
use crate::state::AppState;

const KV_LAST_RUN: &str = "last_run_version";
const KV_SKIPPED: &str = "updates_skipped_version";
const KV_LAST_CHECK: &str = "updates_last_check_at";
const LEGACY_VERSION: &str = "0.1.0";
const CHECK_INTERVAL_MS: i64 = 12 * 60 * 60 * 1000;
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const RELEASES_URL: &str = "https://github.com/loveycookiez/foxtrot/releases";

static VERSION: OnceLock<VersionInfo> = OnceLock::new();

struct Inner {
    status: UpdateStatus,
    last_emit: Option<Instant>,
}

static STATUS: LazyLock<Mutex<Inner>> = LazyLock::new(|| {
    Mutex::new(Inner { status: UpdateStatus { phase: "idle".into(), ..Default::default() }, last_emit: None })
});
static PENDING: Mutex<Option<Update>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;
impl BusyGuard {
    fn acquire() -> Option<Self> {
        (!BUSY.swap(true, Ordering::SeqCst)).then_some(BusyGuard)
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

// ───────────────────────────── version tracking ─────────────────────────────

/// Pure core of [`record_launch`]: returns the version info and persists `current`.
fn record_launch_with(db: &Db, current: &str) -> AppResult<VersionInfo> {
    let stored: Option<String> = kv_get(db, KV_LAST_RUN)?;
    let previous = match stored {
        Some(v) => Some(v),
        None => {
            // An install from 0.1.0 never stored a version but already has other kv rows.
            let has_rows = db.with(|c| {
                Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM kv)", [], |r| r.get::<_, bool>(0))?)
            })?;
            has_rows.then(|| LEGACY_VERSION.to_string())
        }
    };
    kv_set(db, KV_LAST_RUN, &current.to_string())?;
    Ok(VersionInfo { current: current.to_string(), previous })
}

/// Remembers the running version and the one before it. Never fails setup.
pub fn record_launch(db: &Db) {
    let current = env!("CARGO_PKG_VERSION");
    let info = record_launch_with(db, current).unwrap_or_else(|e| {
        log::warn!("record_launch failed: {e}");
        VersionInfo { current: current.to_string(), previous: Some(current.to_string()) }
    });
    let _ = VERSION.set(info);
}

pub fn version_info() -> VersionInfo {
    VERSION.get().cloned().unwrap_or_else(|| {
        let c = env!("CARGO_PKG_VERSION").to_string();
        VersionInfo { current: c.clone(), previous: Some(c) }
    })
}

// ───────────────────────────── status ─────────────────────────────

pub fn status() -> UpdateStatus {
    STATUS.lock().status.clone()
}

/// Mutate the status and emit `updates:status`. Emits are throttled (~150 ms) unless the
/// phase changes or `force` is set.
fn update(app: &AppHandle, force: bool, f: impl FnOnce(&mut UpdateStatus)) {
    let snapshot = {
        let mut g = STATUS.lock();
        let before = g.status.phase.clone();
        f(&mut g.status);
        let due = g.last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(150));
        if !(force || due || before != g.status.phase) {
            return;
        }
        g.last_emit = Some(Instant::now());
        g.status.clone()
    };
    let _ = app.emit("updates:status", &snapshot);
}

fn short_err(prefix: &str, e: &dyn std::fmt::Display) -> String {
    log::warn!("{prefix}: {e}");
    prefix.to_string()
}

// ───────────────────────────── scheduler ─────────────────────────────

pub fn init(app: &AppHandle) {
    let db = app.state::<AppState>().db.clone();
    let skipped: Option<String> = kv_get(&db, KV_SKIPPED).ok().flatten();
    let last: Option<i64> = kv_get(&db, KV_LAST_CHECK).ok().flatten();
    {
        let mut g = STATUS.lock();
        g.status.skipped_version = skipped;
        g.status.last_check_at = last;
    }
    if cfg!(debug_assertions) {
        return; // no automatic checks in dev
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let mut first = true;
        loop {
            if enabled(&app) {
                let due = first || status().last_check_at.is_none_or(|t| now_ms() - t >= CHECK_INTERVAL_MS);
                if due {
                    check(&app, false).await;
                }
            }
            first = false;
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

fn enabled(app: &AppHandle) -> bool {
    app.state::<AppState>().settings.read().check_updates
}

// ───────────────────────────── check / install / skip ─────────────────────────────

async fn run_check(app: &AppHandle) -> Result<Option<Update>, String> {
    let updater = app.updater().map_err(|e| short_err("Update check unavailable", &e))?;
    match tokio::time::timeout(CHECK_TIMEOUT, updater.check()).await {
        Ok(Ok(u)) => Ok(u),
        Ok(Err(e)) => Err(short_err("Couldn't reach the update server", &e)),
        Err(_) => Err(short_err("Couldn't reach the update server", &"timed out")),
    }
}

/// Can this copy install an update itself? Windows: yes (NSIS). Linux: only when running as an
/// AppImage (`APPIMAGE` is set by its runtime); a .deb or other install is updated by the user.
fn can_self_install() -> bool {
    can_self_install_with(std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty()))
}

fn can_self_install_with(_appimage: bool) -> bool {
    #[cfg(target_os = "linux")]
    return _appimage;
    #[cfg(not(target_os = "linux"))]
    true
}

/// Release page for `version`, offered instead of the in-app install when that isn't possible.
fn manual_url(version: &str, self_install: bool) -> Option<String> {
    (!self_install).then(|| format!("{RELEASES_URL}/tag/v{version}"))
}

fn to_info(u: &Update) -> UpdateInfo {
    UpdateInfo {
        manual_download_url: manual_url(&u.version, can_self_install()),
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone(),
        date: u
            .date
            .and_then(|d| chrono::DateTime::from_timestamp(d.unix_timestamp(), 0))
            .map(|d| d.to_rfc3339()),
    }
}

/// Checks for a newer release. Never downloads or installs. If a check/install is already
/// running, returns the current status. Failures only set `last_error` (no notification).
pub async fn check(app: &AppHandle, _manual: bool) -> UpdateStatus {
    let Some(_guard) = BusyGuard::acquire() else { return status() };
    update(app, true, |s| s.phase = "checking".into());
    match run_check(app).await {
        Ok(found) => {
            let info = found.as_ref().map(to_info);
            *PENDING.lock() = found;
            let now = now_ms();
            let db = app.state::<AppState>().db.clone();
            if let Err(e) = kv_set(&db, KV_LAST_CHECK, &now) {
                log::warn!("persist last check failed: {e}");
            }
            update(app, true, |s| {
                s.available = info;
                s.last_check_at = Some(now);
                s.last_error = None;
                s.phase = "idle".into();
            });
        }
        Err(msg) => update(app, true, |s| {
            s.last_error = Some(msg);
            s.phase = "idle".into();
        }),
    }
    status()
}

/// Downloads and installs the pending update. Only on explicit user action.
pub async fn install(app: &AppHandle) -> AppResult<()> {
    let _guard =
        BusyGuard::acquire().ok_or_else(|| AppError::Other("Another update operation is running".into()))?;
    let result = install_inner(app).await;
    if let Err(e) = &result {
        let msg = e.to_string();
        update(app, true, |s| {
            s.phase = "idle".into();
            s.progress = 0.0;
            s.last_error = Some(msg);
        });
    }
    result
}

async fn install_inner(app: &AppHandle) -> AppResult<()> {
    if !can_self_install() {
        // The UI offers the release page instead; never run a package manager (no pkexec).
        return Err(AppError::Other("This copy of Foxtrot can't update itself. Download the update from the release page.".into()));
    }
    let mut pending = PENDING.lock().clone();
    if pending.is_none() {
        update(app, true, |s| s.phase = "checking".into());
        pending = run_check(app).await.map_err(AppError::Other)?;
        *PENDING.lock() = pending.clone();
    }
    let up = pending.ok_or_else(|| AppError::Other("No update available".into()))?;

    update(app, true, |s| {
        s.phase = "downloading".into();
        s.progress = 0.0;
        s.last_error = None;
    });
    let mut done: u64 = 0;
    let app2 = app.clone();
    let bytes = up
        .download(
            move |chunk, total| {
                done += chunk as u64;
                if let Some(t) = total.filter(|t| *t > 0) {
                    let p = (done as f32 / t as f32).clamp(0.0, 1.0);
                    update(&app2, false, |s| s.progress = p);
                }
            },
            || {},
        )
        .await
        .map_err(|e| AppError::Other(short_err("Download failed", &e)))?;

    update(app, true, |s| {
        s.phase = "installing".into();
        s.progress = 1.0;
    });
    // Save the session/queue before the installer takes over and the process exits.
    app.state::<AppState>().player.shutdown();
    up.install(bytes).map_err(|e| AppError::Other(short_err("Install failed", &e)))?;
    #[cfg(not(windows))]
    app.restart();
    #[cfg(windows)]
    Ok(())
}

/// Sets (Some) or clears (None) the skipped version.
pub fn skip(app: &AppHandle, version: Option<String>) -> UpdateStatus {
    let db = app.state::<AppState>().db.clone();
    if let Err(e) = kv_set(&db, KV_SKIPPED, &version) {
        log::warn!("persist skipped version failed: {e}");
    }
    update(app, true, |s| s.skipped_version = version);
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_install_and_release_link() {
        #[cfg(target_os = "linux")]
        {
            assert!(can_self_install_with(true));
            assert!(!can_self_install_with(false));
        }
        #[cfg(not(target_os = "linux"))]
        {
            assert!(can_self_install_with(true));
            assert!(can_self_install_with(false));
        }
        assert_eq!(manual_url("0.2.1", true), None);
        assert_eq!(
            manual_url("0.2.1", false).as_deref(),
            Some("https://github.com/loveycookiez/foxtrot/releases/tag/v0.2.1")
        );
    }

    #[test]
    fn fresh_db_has_no_previous() {
        let db = Db::open_in_memory().unwrap();
        let v = record_launch_with(&db, "0.2.0").unwrap();
        assert_eq!(v.current, "0.2.0");
        assert_eq!(v.previous, None);
        assert_eq!(kv_get::<String>(&db, KV_LAST_RUN).unwrap().as_deref(), Some("0.2.0"));
    }

    #[test]
    fn legacy_install_is_0_1_0() {
        let db = Db::open_in_memory().unwrap();
        kv_set(&db, "something_else", &1).unwrap();
        let v = record_launch_with(&db, "0.2.0").unwrap();
        assert_eq!(v.previous.as_deref(), Some("0.1.0"));
    }

    #[test]
    fn same_version_and_older_version() {
        let db = Db::open_in_memory().unwrap();
        kv_set(&db, KV_LAST_RUN, &"0.2.0".to_string()).unwrap();
        let v = record_launch_with(&db, "0.2.0").unwrap();
        assert_eq!(v.previous.as_deref(), Some("0.2.0"));
        kv_set(&db, KV_LAST_RUN, &"0.1.5".to_string()).unwrap();
        let v = record_launch_with(&db, "0.2.0").unwrap();
        assert_eq!(v.previous.as_deref(), Some("0.1.5"));
        assert_eq!(kv_get::<String>(&db, KV_LAST_RUN).unwrap().as_deref(), Some("0.2.0"));
    }
}
