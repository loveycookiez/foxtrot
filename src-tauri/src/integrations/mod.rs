//! OS / third-party integrations (OWNER: audio agent): Windows SMTC media controls +
//! media keys (souvlaki) and Discord Rich Presence.
//!
//! One worker thread subscribes to the player's internal event channel
//! (`PlayerHandle::subscribe`), mirrors the state into each sink and reacts to
//! `settings:changed`. Sinks never block the caller: SMTC calls are cheap WinRT calls,
//! Discord IO lives on its own thread.
//!
//! Track-change notifications (`settings.notify_on_track_change`) are intentionally a
//! no-op: there is no notification plugin in the app and the brief forbids adding one.

mod discord;
mod smtc;

use std::sync::mpsc;
use std::time::Duration;

use tauri::{AppHandle, Listener, Manager};

use crate::audio::PlayerEvent;
use crate::models::{PlayerState, Settings};
use crate::state::AppState;

/// Called once from setup() after AppState is managed.
pub fn init(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        log::warn!("integrations: AppState not managed yet; skipping");
        return;
    };
    let rx = state.player.subscribe();
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    app.listen("settings:changed", move |_| {
        let _ = wake_tx.send(());
    });
    let app = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("integrations".into())
        .spawn(move || run(app, rx, wake_rx))
    {
        log::warn!("integrations: cannot start worker: {e}");
    }
}

fn snapshot(app: &AppHandle) -> Option<(PlayerState, Settings)> {
    let st = app.try_state::<AppState>()?;
    Some((st.player.state(), st.settings.read().clone()))
}

fn run(app: AppHandle, rx: mpsc::Receiver<PlayerEvent>, wake: mpsc::Receiver<()>) {
    let Some((mut cur, mut settings)) = snapshot(&app) else { return };
    let mut media = smtc::Media::new(app.clone());
    let mut presence = discord::Presence::new();
    let (cover_tx, cover_rx) = mpsc::channel::<(i64, Option<String>)>();
    let mut requested: Option<i64> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(PlayerEvent::State(s)) => cur = (*s).clone(),
            Ok(PlayerEvent::Position(p)) => {
                cur.position_ms = p.position_ms;
                cur.duration_ms = p.duration_ms;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        let mut changed = false;
        while wake.try_recv().is_ok() {
            changed = true;
        }
        if changed {
            if let Some(st) = app.try_state::<AppState>() {
                settings = st.settings.read().clone();
            }
        }
        while let Ok((id, url)) = cover_rx.try_recv() {
            presence.set_cover(id, url);
        }
        // Resolve a remote cover for Discord in the background (never block this worker).
        match cur.current.as_ref() {
            Some(t) if settings.discord_presence && t.cover_url.is_none() => {
                if requested != Some(t.id) {
                    requested = Some(t.id);
                    if let Some(st) = app.try_state::<AppState>() {
                        let (db, t, tx) = (st.db.clone(), t.clone(), cover_tx.clone());
                        tauri::async_runtime::spawn(async move {
                            let url = crate::library::tracks::ensure_cover_url(&db, &t).await;
                            let _ = tx.send((t.id, url));
                        });
                    }
                }
            }
            Some(_) => {}
            None => requested = None,
        }
        media.sync(&cur, &settings);
        presence.sync(&cur, &settings);
    }
    media.shutdown();
    presence.shutdown();
}
