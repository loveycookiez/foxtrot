//! Local HTTP bridge for the Foxtrot browser extension (see ARCHITECTURE.md, "Browser bridge").
pub mod server;

use std::sync::Arc;

use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::download::sources;
use crate::error::{AppError, AppResult};
use crate::models::DownloadRequest;
use crate::state::AppState;
use server::{AddResult, Backend};

#[derive(Default)]
struct Inner {
    server: Option<Arc<server::Server>>,
    enabled: bool,
    port: u16,
    error: Option<String>,
}

#[derive(Default)]
pub struct BridgeState(Mutex<Inner>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub running: bool,
    pub port: u16,
    pub error: Option<String>,
}

struct AppBackend(AppHandle);

impl Backend for AppBackend {
    fn token(&self) -> String {
        self.0.state::<AppState>().settings.read().bridge_token.clone()
    }

    fn add(&self, url: &str, playlist_id: Option<i64>) -> Result<AddResult, (u16, String)> {
        let state = self.0.state::<AppState>();
        let ctx = state.downloads.ctx();
        // Runs on a request thread, never on the UI thread; no Db lock is held across the await.
        let resolved = tauri::async_runtime::block_on(sources::resolve(&ctx, url)).map_err(|e| match e {
            AppError::Invalid(m) => (400, m),
            e => {
                log::warn!("bridge add failed: {e}");
                (500, "could not resolve that link".to_string())
            }
        })?;
        if resolved.items.is_empty() {
            return Err((400, "nothing found at that URL".into()));
        }
        let duplicates = resolved.items.iter().filter(|t| t.existing_track_id.is_some()).count();
        let count = resolved.items.len();
        let reqs: Vec<DownloadRequest> = resolved
            .items
            .into_iter()
            .map(|track| DownloadRequest { track, add_to_playlist: playlist_id, force_url: None })
            .collect();
        let job_ids = state.downloads.enqueue(reqs).map_err(|_| (500, "could not queue downloads".to_string()))?;
        let res = AddResult { title: resolved.title, count, job_ids, duplicates };
        let _ = self.0.emit("bridge:added", &res);
        Ok(res)
    }

    fn jobs(&self, ids: &[String]) -> Vec<Value> {
        let state = self.0.state::<AppState>();
        state
            .downloads
            .list()
            .into_iter()
            .filter(|j| ids.contains(&j.id))
            .map(|j| {
                json!({
                    "id": j.id,
                    "status": j.status,
                    "progress": j.progress,
                    "title": j.request.track.title,
                    "artist": j.request.track.artist,
                    "error": j.error,
                    "trackId": j.track_id,
                })
            })
            .collect()
    }

    fn playlists(&self) -> Result<Vec<Value>, String> {
        let state = self.0.state::<AppState>();
        let all = crate::library::playlists::list(&state.db).map_err(|e| e.to_string())?;
        Ok(all.into_iter().filter(|p| p.smart_rules.is_none()).map(|p| json!({ "id": p.id, "name": p.name })).collect())
    }
}

fn config(app: &AppHandle) -> (bool, u16) {
    let st = app.state::<AppState>();
    let s = st.settings.read();
    (s.bridge_enabled, s.bridge_port)
}

/// (Re)start the server according to current settings.
fn launch(app: &AppHandle) {
    let (enabled, port) = config(app);
    let bs = app.state::<BridgeState>();
    let mut g = bs.0.lock();
    if let Some(s) = g.server.take() {
        s.unblock();
    }
    g.error = None;
    g.enabled = enabled;
    g.port = port;
    if !enabled {
        return;
    }
    match server::serve(port, Arc::new(AppBackend(app.clone()))) {
        Ok((srv, _)) => {
            log::info!("browser bridge listening on 127.0.0.1:{port}");
            g.server = Some(srv);
        }
        Err(e) => {
            log::warn!("browser bridge could not bind 127.0.0.1:{port}: {e}");
            g.error = Some(format!("Could not listen on port {port}: {e}"));
        }
    }
}

/// Call from setup after `AppState` is managed.
pub fn start(app: &AppHandle) {
    app.manage(BridgeState::default());
    launch(app);
    let h = app.clone();
    // Restart when the enable flag or port changes (new settings are already in AppState).
    app.listen("settings:changed", move |_| {
        let (enabled, port) = config(&h);
        let changed = {
            let bs = h.state::<BridgeState>();
            let g = bs.0.lock();
            g.enabled != enabled || g.port != port
        };
        if changed {
            let h2 = h.clone();
            std::thread::spawn(move || launch(&h2));
        }
    });
}

#[tauri::command]
pub fn bridge_status(app: AppHandle) -> BridgeStatus {
    let bs = app.state::<BridgeState>();
    let g = bs.0.lock();
    BridgeStatus { running: g.server.is_some(), port: g.port, error: g.error.clone() }
}

#[tauri::command]
pub fn bridge_regenerate_token(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<String> {
    let token = uuid::Uuid::new_v4().simple().to_string();
    let snapshot = {
        let mut s = state.settings.write();
        s.bridge_token = token.clone();
        s.clone()
    };
    crate::library::settings::save(&state.db, &snapshot)?;
    let _ = app.emit("settings:changed", &snapshot);
    Ok(token)
}
