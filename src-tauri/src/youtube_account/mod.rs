//! YouTube account feed: Google OAuth (installed-app flow, PKCE, loopback redirect) and
//! read-only YouTube Data API v3 calls. Official API only, scope youtube.readonly; nothing is
//! ever written to YouTube. See ARCHITECTURE.md "YouTube feed".
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::commands::youtube::{STATUS_EVENT, UPDATED_EVENT};
use crate::db::{kv_get, kv_set, Db};
use crate::error::{AppError, AppResult};
use crate::models::{YtAccountStatus, YtChannel, YtFeed, YtVideo};
use crate::state::{AppState, SharedSettings};

mod api;
mod feed;
mod oauth;
mod parse;
mod token;

/// Built-in Google "Desktop app" OAuth client (id, secret). The secret of an installed-app client is not confidential.
const BUILTIN_CLIENT: Option<(&str, &str)> = None;

const ME_KEY: &str = "yt_me";
const NOT_SIGNED_IN: &str = "Sign in to YouTube first.";

static SIGNING_IN: AtomicBool = AtomicBool::new(false);
static FETCH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What the module needs from `AppState`, cheap to clone into background tasks.
#[derive(Clone)]
pub struct Ctx {
    pub db: Db,
    pub settings: SharedSettings,
}

impl Ctx {
    fn from_state(s: &AppState) -> Ctx {
        Ctx { db: s.db.clone(), settings: s.settings.clone() }
    }

    /// The client in use: settings override the built-in one.
    pub fn client(&self) -> Option<(String, String)> {
        let s = self.settings.read();
        if !s.youtube_client_id.trim().is_empty() {
            return Some((s.youtube_client_id.trim().to_string(), s.youtube_client_secret.trim().to_string()));
        }
        BUILTIN_CLIENT.map(|(i, s)| (i.to_string(), s.to_string()))
    }

    fn using_own(&self) -> bool {
        !self.settings.read().youtube_client_id.trim().is_empty()
    }
}

#[derive(Serialize, Deserialize)]
struct Me {
    title: String,
    thumb: Option<String>,
}

async fn build_status(ctx: &Ctx) -> YtAccountStatus {
    let signed_in = token::has_refresh(&ctx.db).await;
    let me = if signed_in { kv_get::<Me>(&ctx.db, ME_KEY).ok().flatten() } else { None };
    YtAccountStatus {
        signed_in,
        channel_title: me.as_ref().map(|m| m.title.clone()),
        channel_thumb: me.and_then(|m| m.thumb),
        has_client: ctx.client().is_some(),
        using_own_client: ctx.using_own(),
        signing_in: SIGNING_IN.load(Ordering::SeqCst),
    }
}

/// Fetches and caches the signed-in channel's name and avatar (best effort).
async fn refresh_me(ctx: &Ctx) {
    if let Ok(Some((title, thumb))) = api::me(ctx).await {
        let _ = kv_set(&ctx.db, ME_KEY, &Me { title, thumb });
    }
}

pub async fn status(state: &AppState) -> AppResult<YtAccountStatus> {
    let ctx = Ctx::from_state(state);
    let mut st = build_status(&ctx).await;
    if st.signed_in && st.channel_title.is_none() {
        refresh_me(&ctx).await;
        st = build_status(&ctx).await;
    }
    Ok(st)
}

struct SigningInGuard;
impl Drop for SigningInGuard {
    fn drop(&mut self) {
        SIGNING_IN.store(false, Ordering::SeqCst);
        oauth::disarm_cancel();
    }
}

pub async fn sign_in(app: AppHandle, state: &AppState) -> AppResult<YtAccountStatus> {
    let ctx = Ctx::from_state(state);
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err(AppError::Other("A YouTube sign-in is already in progress.".into()));
    }
    let guard = SigningInGuard;
    let cancel = oauth::arm_cancel();
    let _ = app.emit(STATUS_EVENT, build_status(&ctx).await);
    let result = oauth::run(&app, &ctx, cancel).await;
    if result.is_ok() {
        refresh_me(&ctx).await;
    }
    drop(guard);
    let st = build_status(&ctx).await;
    let _ = app.emit(STATUS_EVENT, &st);
    result.map(|()| st)
}

pub fn sign_in_cancel() {
    oauth::cancel();
}

pub async fn sign_out(state: &AppState) -> AppResult<()> {
    let ctx = Ctx::from_state(state);
    if let Some(t) = token::load_refresh_async(&ctx.db).await {
        oauth::revoke(&t).await;
    }
    token::delete_refresh_async(&ctx.db).await;
    ctx.db.with(|c| Ok(c.execute("DELETE FROM kv WHERE key LIKE 'yt\\_%' ESCAPE '\\'", [])?))?;
    Ok(())
}

async fn require_signed_in(ctx: &Ctx) -> AppResult<()> {
    if token::has_refresh(&ctx.db).await {
        Ok(())
    } else {
        Err(AppError::Other(NOT_SIGNED_IN.into()))
    }
}

/// Fetches under the shared lock. If another fetch finished while we waited, its result is returned.
async fn fetch_serialized(ctx: &Ctx) -> AppResult<YtFeed> {
    let started = feed::now_secs();
    let _guard = FETCH_LOCK.lock().await;
    if let Some(f) = feed::cached_feed(ctx).filter(|f| f.fetched_at >= started) {
        return Ok(f);
    }
    Ok(feed::fetch_feed(ctx).await?)
}

pub async fn feed(app: AppHandle, state: &AppState, refresh: bool) -> AppResult<YtFeed> {
    let ctx = Ctx::from_state(state);
    require_signed_in(&ctx).await?;
    if !refresh {
        if let Some(cached) = feed::cached_feed(&ctx) {
            if !feed::is_fresh(cached.fetched_at) {
                let bg = ctx.clone();
                tokio::spawn(async move {
                    // Skip if a refresh is already running.
                    let Ok(_guard) = FETCH_LOCK.try_lock() else { return };
                    match feed::fetch_feed(&bg).await {
                        Ok(f) => {
                            let _ = app.emit(UPDATED_EVENT, &f);
                        }
                        Err(e) => log::warn!("youtube: background refresh failed: {:?}", AppError::from(e).to_string()),
                    }
                });
            }
            return Ok(cached);
        }
    }
    fetch_serialized(&ctx).await
}

pub async fn channels(state: &AppState) -> AppResult<Vec<YtChannel>> {
    let ctx = Ctx::from_state(state);
    require_signed_in(&ctx).await?;
    feed::channels(&ctx).await
}

pub fn set_channel_included(state: &AppState, channel_id: &str, included: bool) -> AppResult<()> {
    feed::set_channel_included(&Ctx::from_state(state), channel_id, included)
}

pub async fn playlist_items(state: &AppState, playlist_id: &str) -> AppResult<Vec<YtVideo>> {
    let ctx = Ctx::from_state(state);
    require_signed_in(&ctx).await?;
    Ok(feed::playlist_items(&ctx, playlist_id).await?)
}
