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

fn kr_entry(service: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, KEYRING_USER).map_err(|e| e.to_string())
}

/// Reads the refresh token: credential store first, then the kv fallback. Blocking.
pub fn load_refresh(db: &Db) -> Option<String> {
    load_refresh_in(db, SERVICE)
}

fn load_refresh_in(db: &Db, service: &str) -> Option<String> {
    match kr_entry(service).and_then(|e| e.get_password().map_err(|err| match err {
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
    save_refresh_in(db, SERVICE, token)
}

fn save_refresh_in(db: &Db, service: &str, token: &str) {
    match kr_entry(service).and_then(|e| e.set_password(token).map_err(|e| e.to_string())) {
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
    delete_refresh_in(db, SERVICE);
    *ACCESS.lock() = None;
}

fn delete_refresh_in(db: &Db, service: &str) {
    if let Ok(e) = kr_entry(service) {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(err) => log::warn!("youtube: could not delete the stored token: {err}"),
        }
    }
    let _ = db.with(|c| Ok(c.execute("DELETE FROM kv WHERE key = ?1", [FALLBACK_KEY])?));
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
    match interpret_refresh(status.as_u16(), &body) {
        Refresh::Token(t, life) => {
            set_access(&t, life);
            Ok(t)
        }
        Refresh::Revoked => {
            delete_refresh_async(&ctx.db).await;
            Err(ApiErr::Auth)
        }
        Refresh::Failed(msg) => Err(ApiErr::Other(msg)),
    }
}

/// What a refresh-token request came back with.
#[derive(Debug, PartialEq)]
pub enum Refresh {
    /// A new access token and its lifetime in seconds.
    Token(String, u64),
    /// The grant is gone (revoked, expired or the client changed): the user is signed out.
    Revoked,
    Failed(String),
}

pub fn interpret_refresh(status: u16, body: &TokenResponse) -> Refresh {
    // Google answers 400 {"error":"invalid_grant"}; a deleted client is 401 invalid_client.
    if matches!(body.error.as_deref(), Some("invalid_grant" | "unauthorized_client")) {
        return Refresh::Revoked;
    }
    match &body.access_token {
        Some(t) if (200..300).contains(&status) && !t.is_empty() => Refresh::Token(t.clone(), body.expires_in.unwrap_or(3600)),
        _ => Refresh::Failed(match body.error.as_deref() {
            Some(e) => format!("YouTube sign-in refresh failed ({e})."),
            None => format!("YouTube sign-in refresh failed (HTTP {status})."),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> TokenResponse {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn refresh_success_response() {
        let b = parse(r#"{"access_token":"ya29.a0Af","expires_in":3599,"scope":"https://www.googleapis.com/auth/youtube.readonly","token_type":"Bearer"}"#);
        assert_eq!(interpret_refresh(200, &b), Refresh::Token("ya29.a0Af".into(), 3599));
        let no_life = parse(r#"{"access_token":"t"}"#);
        assert_eq!(interpret_refresh(200, &no_life), Refresh::Token("t".into(), 3600));
    }

    #[test]
    fn refresh_invalid_grant_means_signed_out() {
        let b = parse(r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#);
        assert_eq!(interpret_refresh(400, &b), Refresh::Revoked);
    }

    #[test]
    fn refresh_other_failures() {
        let b = parse(r#"{"error":"invalid_client","error_description":"The OAuth client was not found."}"#);
        assert!(matches!(interpret_refresh(401, &b), Refresh::Failed(m) if m.contains("invalid_client")));
        let empty = parse("{}");
        assert!(matches!(interpret_refresh(503, &empty), Refresh::Failed(m) if m.contains("503")));
        // A success status without a token is still a failure.
        assert!(matches!(interpret_refresh(200, &empty), Refresh::Failed(_)));
    }

    #[test]
    fn access_token_cache_expiry() {
        set_access("tok", 3600);
        assert_eq!(cached_access().as_deref(), Some("tok"));
        invalidate_access();
        assert!(cached_access().is_none());
        // Very short lives still last at least 30 s, never underflow.
        set_access("short", 0);
        assert_eq!(cached_access().as_deref(), Some("short"));
        invalidate_access();
    }

    #[test]
    fn refresh_token_roundtrip_in_isolated_service() {
        let db = Db::open_in_memory().unwrap();
        let service = format!("app.foxtrot.player.test.{}", std::process::id());
        assert_eq!(load_refresh_in(&db, &service), None);
        save_refresh_in(&db, &service, "1//refresh");
        assert_eq!(load_refresh_in(&db, &service).as_deref(), Some("1//refresh"));
        delete_refresh_in(&db, &service);
        assert_eq!(load_refresh_in(&db, &service), None);
    }

    #[test]
    fn kv_fallback_is_used_and_cleared() {
        let db = Db::open_in_memory().unwrap();
        kv_set(&db, FALLBACK_KEY, &"fallback-token".to_string()).unwrap();
        let service = format!("app.foxtrot.player.test.fb.{}", std::process::id());
        assert_eq!(load_refresh_in(&db, &service).as_deref(), Some("fallback-token"));
        delete_refresh_in(&db, &service);
        assert_eq!(load_refresh_in(&db, &service), None);
    }
}
