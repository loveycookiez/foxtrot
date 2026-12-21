//! Google OAuth installed-app flow: PKCE S256, loopback redirect on a random port.
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

use super::api::{client, map_req};
use super::parse::{pkce_challenge, random_token};
use super::token::{self, TokenResponse, TOKEN_URL};
use crate::error::{AppError, AppResult};

pub const SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const WAIT: Duration = Duration::from_secs(300);

static CANCEL: Mutex<Option<Arc<Notify>>> = Mutex::new(None);

/// Cancels a waiting sign-in, if any.
pub fn cancel() {
    if let Some(n) = CANCEL.lock().take() {
        n.notify_one();
    }
}

/// Registers a fresh cancel handle for a new sign-in.
pub fn arm_cancel() -> Arc<Notify> {
    let n = Arc::new(Notify::new());
    *CANCEL.lock() = Some(n.clone());
    n
}

pub fn disarm_cancel() {
    *CANCEL.lock() = None;
}

const PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><title>Foxtrot</title></head>\
<body style=\"font-family:sans-serif;text-align:center;margin-top:20vh\"><h2>{TITLE}</h2><p>{BODY}</p></body></html>";

async fn respond(stream: &mut TcpStream, code: u16, title: &str, body: &str) {
    let html = PAGE.replace("{TITLE}", title).replace("{BODY}", body);
    let reason = if code == 200 { "OK" } else { "Bad Request" };
    let msg = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(msg.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// The parameters of a request to the loopback redirect: (code, error, state).
#[derive(Debug, Default, PartialEq)]
pub struct Redirect {
    pub code: Option<String>,
    pub error: Option<String>,
    pub state: Option<String>,
}

/// Parses the first line of an HTTP request ("GET /?code=..&state=.. HTTP/1.1").
pub fn parse_redirect(request: &str) -> Option<Redirect> {
    let line = request.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let mut r = Redirect::default();
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => r.code = Some(v.into_owned()),
            "error" => r.error = Some(v.into_owned()),
            "state" => r.state = Some(v.into_owned()),
            _ => {}
        }
    }
    Some(r)
}

async fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let read = async {
        while buf.len() < 16 * 1024 {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        Some(())
    };
    tokio::time::timeout(Duration::from_secs(3), read).await.ok()??;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Waits for the redirect carrying our `state`; returns the authorization code.
async fn wait_for_code(listener: TcpListener, state: &str) -> AppResult<String> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let Some(req) = read_request(&mut stream).await else { continue };
        let Some(r) = parse_redirect(&req) else {
            respond(&mut stream, 400, "Foxtrot", "Unexpected request.").await;
            continue;
        };
        if r.state.as_deref() != Some(state) || (r.code.is_none() && r.error.is_none()) {
            respond(&mut stream, 400, "Foxtrot", "This request does not belong to the current sign-in.").await;
            continue;
        }
        if let Some(err) = r.error {
            respond(&mut stream, 200, "Sign-in cancelled", "You can close this tab and return to Foxtrot.").await;
            return Err(AppError::Other(if err == "access_denied" {
                "YouTube access was not granted.".into()
            } else {
                format!("Google sign-in failed ({err}).")
            }));
        }
        respond(&mut stream, 200, "You're signed in", "You can close this tab and return to Foxtrot.").await;
        return Ok(r.code.unwrap_or_default());
    }
}

/// `wait_for_code` bounded by a cancel signal and a time limit.
async fn wait_limited(listener: TcpListener, state: &str, cancel: Arc<Notify>, limit: Duration) -> AppResult<String> {
    tokio::select! {
        r = wait_for_code(listener, state) => r,
        _ = cancel.notified() => Err(AppError::Other("Sign-in cancelled.".into())),
        _ = tokio::time::sleep(limit) => Err(AppError::Other("Sign-in timed out. Try again.".into())),
    }
}

/// Runs the whole flow and stores the refresh token. Returns on success.
pub async fn run(app: &AppHandle, ctx: &super::Ctx, cancel: Arc<Notify>) -> AppResult<()> {
    let (client_id, client_secret) = ctx
        .client()
        .ok_or_else(|| AppError::Other("YouTube sign-in is not set up. Add a Google client ID in Settings.".into()))?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}");
    let verifier = random_token(64);
    let state = random_token(32);

    let auth = url::Url::parse_with_params(
        AUTH_URL,
        &[
            ("client_id", client_id.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("code_challenge", pkce_challenge(&verifier).as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    )
    .map_err(|e| AppError::Other(e.to_string()))?;
    app.opener().open_url(auth.as_str(), None::<&str>).map_err(|e| AppError::Other(format!("Could not open the browser: {e}")))?;

    let code = wait_limited(listener, &state, cancel, WAIT).await?;

    let resp = client()
        .post(TOKEN_URL)
        .form(&[
            ("code", code.as_str()),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .map_err(|e| AppError::from(map_req(e)))?;
    let status = resp.status();
    let body: TokenResponse = resp.json().await.map_err(|e| AppError::Other(format!("Unexpected answer from Google: {e}")))?;
    let (Some(access), true) = (body.access_token.clone(), status.is_success()) else {
        return Err(AppError::Other(format!("Google sign-in failed ({}).", body.error.unwrap_or_else(|| format!("HTTP {}", status.as_u16())))));
    };
    if let Some(scope) = &body.scope {
        if !scope.split_whitespace().any(|s| s == SCOPE) {
            return Err(AppError::Other("Foxtrot needs permission to view your YouTube account. Sign in again and allow it.".into()));
        }
    }
    let Some(refresh) = body.refresh_token else {
        return Err(AppError::Other("Google did not return a long-lived sign-in. Try again.".into()));
    };
    token::set_access(&access, body.expires_in.unwrap_or(3600));
    token::save_refresh_async(&ctx.db, refresh).await;
    Ok(())
}

/// Best-effort revoke at Google.
pub async fn revoke(refresh_token: &str) {
    let r = client().post(REVOKE_URL).form(&[("token", refresh_token)]).send().await;
    if let Err(e) = r {
        log::info!("youtube: revoke request failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_redirect_request() {
        let r = parse_redirect("GET /?code=4%2Fabc&state=xyz&scope=s HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(r, Redirect { code: Some("4/abc".into()), error: None, state: Some("xyz".into()) });
        let d = parse_redirect("GET /?error=access_denied&state=xyz HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(d.error.as_deref(), Some("access_denied"));
        assert!(parse_redirect("POST / HTTP/1.1\r\n\r\n").is_none());
    }

    /// Sends a raw request to the loopback listener and returns the full reply.
    async fn send(port: u16, request: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(request.as_bytes()).await.unwrap();
        let mut out = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut out)).await;
        String::from_utf8_lossy(&out).into_owned()
    }

    async fn listener() -> (TcpListener, u16) {
        let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let p = l.local_addr().unwrap().port();
        (l, p)
    }

    #[tokio::test]
    async fn loopback_returns_code_for_matching_state() {
        let (l, port) = listener().await;
        let wait = tokio::spawn(wait_limited(l, "st4te", Arc::new(Notify::new()), Duration::from_secs(10)));
        let reply = send(port, "GET /?state=st4te&code=4%2F0AbC-d&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").await;
        assert!(reply.starts_with("HTTP/1.1 200 OK"), "{reply}");
        assert!(reply.contains("text/html") && reply.contains("signed in"));
        assert_eq!(wait.await.unwrap().unwrap(), "4/0AbC-d");
    }

    #[tokio::test]
    async fn loopback_ignores_favicon_and_wrong_state() {
        let (l, port) = listener().await;
        let wait = tokio::spawn(wait_limited(l, "good", Arc::new(Notify::new()), Duration::from_secs(10)));
        let fav = send(port, "GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n").await;
        assert!(fav.starts_with("HTTP/1.1 400"), "{fav}");
        let wrong = send(port, "GET /?state=evil&code=stolen HTTP/1.1\r\n\r\n").await;
        assert!(wrong.starts_with("HTTP/1.1 400"), "{wrong}");
        let post = send(port, "POST /?state=good&code=x HTTP/1.1\r\n\r\n").await;
        assert!(post.starts_with("HTTP/1.1 400"));
        assert!(!wait.is_finished());
        let ok = send(port, "GET /?code=right&state=good HTTP/1.1\r\n\r\n").await;
        assert!(ok.starts_with("HTTP/1.1 200"));
        assert_eq!(wait.await.unwrap().unwrap(), "right");
    }

    #[tokio::test]
    async fn loopback_access_denied_is_a_clear_error() {
        let (l, port) = listener().await;
        let wait = tokio::spawn(wait_limited(l, "s", Arc::new(Notify::new()), Duration::from_secs(10)));
        let reply = send(port, "GET /?error=access_denied&state=s HTTP/1.1\r\n\r\n").await;
        assert!(reply.starts_with("HTTP/1.1 200"));
        let err = wait.await.unwrap().unwrap_err().to_string();
        assert!(err.contains("not granted"), "{err}");
    }

    #[tokio::test]
    async fn loopback_error_without_matching_state_is_ignored() {
        let (l, port) = listener().await;
        let wait = tokio::spawn(wait_limited(l, "s", Arc::new(Notify::new()), Duration::from_secs(10)));
        let reply = send(port, "GET /?error=access_denied HTTP/1.1\r\n\r\n").await;
        assert!(reply.starts_with("HTTP/1.1 400"));
        assert!(!wait.is_finished());
        wait.abort();
    }

    #[tokio::test]
    async fn loopback_survives_idle_connection() {
        let (l, port) = listener().await;
        let wait = tokio::spawn(wait_limited(l, "s", Arc::new(Notify::new()), Duration::from_secs(20)));
        // A browser preconnect that never sends anything must not block the real request forever.
        let _idle = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let ok = send(port, "GET /?code=c&state=s HTTP/1.1\r\n\r\n").await;
        assert!(ok.starts_with("HTTP/1.1 200"));
        assert_eq!(wait.await.unwrap().unwrap(), "c");
    }

    #[tokio::test]
    async fn loopback_cancel_and_timeout() {
        let (l, _) = listener().await;
        let cancel = Arc::new(Notify::new());
        let h = tokio::spawn(wait_limited(l, "s", cancel.clone(), Duration::from_secs(30)));
        tokio::time::sleep(Duration::from_millis(50)).await;
        cancel.notify_one();
        assert!(h.await.unwrap().unwrap_err().to_string().contains("cancelled"));

        let (l, _) = listener().await;
        let err = wait_limited(l, "s", Arc::new(Notify::new()), Duration::from_millis(100)).await.unwrap_err();
        assert!(err.to_string().contains("timed out"));
    }

    #[test]
    fn cancel_handle_registry() {
        let n = arm_cancel();
        cancel();
        // notify_one stores a permit, so a waiter that starts later still wakes.
        let woke = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
            tokio::time::timeout(Duration::from_millis(200), n.notified()).await.is_ok()
        });
        assert!(woke);
        disarm_cancel();
    }
}
