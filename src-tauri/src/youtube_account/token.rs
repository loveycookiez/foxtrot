//! Refresh-token storage (OS credential store, kv fallback) and the in-memory access token.
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Deserialize;

use super::api::{client, ApiErr};
use super::Ctx;
use crate::db::{kv_get, kv_set, Db};

pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const SERVICE: &str = "app.foxtrot.player";
const KEYRING_USER: &str = "youtube-refresh-token";
const FALLBACK_KEY: &str = "yt_token_fallback";

static ACCESS: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static REFRESH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn kr_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, KEYRING_USER).map_err(|e| e.to_string())
}

/// Reads the refresh token: credential store first, then the kv fallback. Blocking.
pub fn load_refresh(db: &Db) -> Option<String> {
    match kr_entry().and_then(|e| e.get_password().map_err(|err| match err {
        keyring::Error::NoEntry => String::new(),
        other => other.to_string(),
    })) {
        Ok(t) if !t.is_empty() => return Some(t),
        Ok(_) => {}
        Err(msg) if msg.is_empty() => {}
        Err(msg) => log::warn!("youtube: credential store unavailable ({msg}); using fallback"),
    }
    kv_get::<String>(db, FALLBACK_KEY).ok().flatten().filter(|t| !t.is_empty())
}

/// Stores the refresh token. Blocking.
pub fn save_refresh(db: &Db, token: &str) {
    match kr_entry().and_then(|e| e.set_password(token).map_err(|e| e.to_string())) {
        Ok(()) => {
            let _ = db.with(|c| Ok(c.execute("DELETE FROM kv WHERE key = ?1", [FALLBACK_KEY])?));
        }
        Err(msg) => {
            log::warn!("youtube: credential store unavailable ({msg}); keeping the token in the app database");
            if let Err(e) = kv_set(db, FALLBACK_KEY, &token.to_string()) {
                log::error!("youtube: could not store the sign-in token: {e}");
            }
        }
    }
}

/// Deletes the refresh token everywhere and drops the access token. Blocking.
pub fn delete_refresh(db: &Db) {
    if let Ok(e) = kr_entry() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(err) => log::warn!("youtube: could not delete the stored token: {err}"),
        }
    }
    let _ = db.with(|c| Ok(c.execute("DELETE FROM kv WHERE key = ?1", [FALLBACK_KEY])?));
    *ACCESS.lock() = None;
}

pub async fn has_refresh(db: &Db) -> bool {
    let db = db.clone();
    tokio::task::spawn_blocking(move || load_refresh(&db).is_some()).await.unwrap_or(false)
}

pub async fn load_refresh_async(db: &Db) -> Option<String> {
    let db = db.clone();
    tokio::task::spawn_blocking(move || load_refresh(&db)).await.ok().flatten()
}

pub async fn save_refresh_async(db: &Db, token: String) {
    let db = db.clone();
    let _ = tokio::task::spawn_blocking(move || save_refresh(&db, &token)).await;
}

pub async fn delete_refresh_async(db: &Db) {
    let db = db.clone();
    let _ = tokio::task::spawn_blocking(move || delete_refresh(&db)).await;
}

pub fn set_access(token: &str, expires_in_secs: u64) {
    let life = Duration::from_secs(expires_in_secs.saturating_sub(60).max(30));
    *ACCESS.lock() = Some((token.to_string(), Instant::now() + life));
}

fn cached_access() -> Option<String> {
    ACCESS.lock().as_ref().filter(|(_, exp)| Instant::now() < *exp).map(|(t, _)| t.clone())
}

/// Forgets the access token (after a 401) so the next call refreshes it.
pub fn invalidate_access() {
    *ACCESS.lock() = None;
}

#[derive(Deserialize)]
pub struct TokenResponse {
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
    pub scope: Option<String>,
    pub error: Option<String>,
}

/// A valid access token, refreshing it with the stored refresh token when needed.
pub async fn access_token(ctx: &Ctx) -> Result<String, ApiErr> {
    if let Some(t) = cached_access() {
        return Ok(t);
    }
    let _guard = REFRESH_LOCK.lock().await;
    if let Some(t) = cached_access() {
        return Ok(t);
    }
    let (id, secret) = ctx.client().ok_or(ApiErr::Auth)?;
    let refresh = load_refresh_async(&ctx.db).await.ok_or(ApiErr::Auth)?;
    let resp = client()
        .post(TOKEN_URL)
        .form(&[
            ("client_id", id.as_str()),
            ("client_secret", secret.as_str()),
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(super::api::map_req)?;
    let status = resp.status();
    let body: TokenResponse = resp.json().await.unwrap_or(TokenResponse {
        access_token: None,
        refresh_token: None,
        expires_in: None,
        scope: None,
        error: None,
    });
    if body.error.as_deref() == Some("invalid_grant") {
        delete_refresh_async(&ctx.db).await;
        return Err(ApiErr::Auth);
    }
    match body.access_token {
        Some(t) if status.is_success() => {
            set_access(&t, body.expires_in.unwrap_or(3600));
            Ok(t)
        }
        _ => Err(ApiErr::Other(format!("YouTube sign-in refresh failed (HTTP {}).", status.as_u16()))),
    }
}
