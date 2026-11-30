//! Local HTTP API for the browser extension. Pure routing (`handle`) is separated from the
//! socket loop (`serve`) and from the app (`Backend`) so it can be unit tested.
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::sync::Arc;

use serde::Serialize;
use serde_json::{json, Value};

pub const MAX_BODY: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddResult {
    pub title: String,
    pub count: usize,
    pub job_ids: Vec<String>,
    pub duplicates: usize,
}

/// Everything the routes need from the app.
pub trait Backend: Send + Sync + 'static {
    fn token(&self) -> String;
    fn add(&self, url: &str, playlist_id: Option<i64>) -> Result<AddResult, (u16, String)>;
    fn jobs(&self, ids: &[String]) -> Vec<Value>;
    fn playlists(&self) -> Result<Vec<Value>, String>;
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub body: String,
    /// Extension origin to echo in `Access-Control-Allow-Origin`.
    pub cors_origin: Option<String>,
    pub preflight: bool,
}

pub fn is_extension_origin(origin: &str) -> bool {
    origin.starts_with("moz-extension://") || origin.starts_with("chrome-extension://")
}

/// An absent Origin (curl, extension background fetch without one) is fine; a present
/// one must come from an extension.
pub fn origin_allowed(origin: Option<&str>) -> bool {
    origin.is_none_or(is_extension_origin)
}

pub fn token_ok(expected: &str, given: Option<&str>) -> bool {
    let Some(g) = given else { return false };
    let (a, b) = (expected.as_bytes(), g.trim().as_bytes());
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// For YouTube watch URLs, drop playlist context unless the whole playlist is wanted
/// (then rewrite to the playlist URL).
pub fn normalize_url(input: &str, whole_playlist: bool) -> String {
    let input = input.trim();
    let Ok(mut u) = url::Url::parse(input) else { return input.to_string() };
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    let is_yt = host == "youtube.com" || host.ends_with(".youtube.com");
    if !is_yt || u.path() != "/watch" {
        return input.to_string();
    }
    let pairs: Vec<(String, String)> = u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    let list = pairs.iter().find(|(k, _)| k == "list").map(|(_, v)| v.clone());
    let Some(list) = list else { return input.to_string() };
    if whole_playlist {
        u.set_path("/playlist");
        u.query_pairs_mut().clear().append_pair("list", &list);
        return u.to_string();
    }
    let kept: Vec<(String, String)> =
        pairs.into_iter().filter(|(k, _)| !matches!(k.as_str(), "list" | "index" | "start_radio" | "pp")).collect();
    u.query_pairs_mut().clear().extend_pairs(kept);
    u.to_string()
}

fn reply(status: u16, v: Value, origin: Option<&str>) -> Reply {
    Reply { status, body: v.to_string(), cors_origin: origin.filter(|o| is_extension_origin(o)).map(String::from), preflight: false }
}

fn err(status: u16, msg: &str, origin: Option<&str>) -> Reply {
    reply(status, json!({ "error": msg }), origin)
}

pub fn handle(be: &dyn Backend, method: &str, path_and_query: &str, origin: Option<&str>, token: Option<&str>, body: &[u8]) -> Reply {
    if !origin_allowed(origin) {
        return err(403, "origin not allowed", None);
    }
    let (path, query) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));
    if method == "OPTIONS" {
        let mut r = reply(204, Value::Null, origin);
        r.body = String::new();
        r.preflight = true;
        return r;
    }
    if method == "GET" && path == "/api/ping" {
        let authed = token_ok(&be.token(), token);
        return reply(200, json!({ "app": "foxtrot", "version": env!("CARGO_PKG_VERSION"), "authed": authed }), origin);
    }
    if !path.starts_with("/api/") {
        return err(404, "not found", origin);
    }
    if !token_ok(&be.token(), token) {
        return err(401, "invalid or missing token", origin);
    }
    match (method, path) {
        ("POST", "/api/add") => {
            if body.len() > MAX_BODY {
                return err(413, "body too large", origin);
            }
            let v: Value = match serde_json::from_slice(body) {
                Ok(v) => v,
                Err(e) => return err(400, &format!("invalid JSON: {e}"), origin),
            };
            let Some(url) = v.get("url").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
                return err(400, "missing url", origin);
            };
            if !add_url_allowed(url) {
                return err(400, "unsupported link", origin);
            }
            let pid = v.get("playlistId").and_then(Value::as_i64);
            let whole = v.get("wholePlaylist").and_then(Value::as_bool).unwrap_or(false);
            match be.add(&normalize_url(url, whole), pid) {
                Ok(r) => reply(200, serde_json::to_value(r).unwrap_or(Value::Null), origin),
                Err((code, msg)) => err(code, &msg, origin),
            }
        }
        ("GET", "/api/jobs") => {
            let ids: Vec<String> = query
                .split('&')
                .filter_map(|kv| kv.strip_prefix("ids="))
                .flat_map(|v| v.split(','))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            reply(200, Value::Array(be.jobs(&ids)), origin)
        }
        ("GET", "/api/playlists") => match be.playlists() {
            Ok(v) => reply(200, Value::Array(v), origin),
            Err(_) => err(500, "internal error", origin),
        },
        _ => err(404, "not found", origin),
    }
}

/// DNS-rebinding guard: the Host header must name loopback and our own port. A rebound
/// attacker domain (`evil.com:47823`) is rejected even though it resolves to 127.0.0.1.
pub fn host_allowed(host: Option<&str>, port: u16) -> bool {
    let Some(h) = host else { return false };
    let Some((name, p)) = h.trim().rsplit_once(':') else { return false };
    p.parse::<u16>() == Ok(port) && matches!(name.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost")
}

/// Only links the downloader understands may be queued from the browser: http(s) URLs on
/// known music hosts or plain search text. Anything that looks like another kind of URL
/// (file://, internal hosts, other schemes) is refused.
pub fn add_url_allowed(input: &str) -> bool {
    let s = input.trim();
    if s.is_empty() || s.len() > 2048 || s.starts_with('-') || s.chars().any(|c| c.is_control()) {
        return false;
    }
    if let Ok(u) = url::Url::parse(s) {
        if matches!(u.scheme(), "http" | "https") {
            let host = u.host_str().unwrap_or("").to_ascii_lowercase();
            const HOSTS: &[&str] = &["youtube.com", "youtu.be", "soundcloud.com", "spotify.com", "deezer.com"];
            return HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")));
        }
        if matches!(u.scheme(), "file" | "javascript" | "data" | "ftp" | "ws" | "wss" | "blob" | "about" | "ssh") {
            return false;
        }
    }
    true
}

// ---- minimal hardened HTTP/1.1 server (std only): bounded connections, strict timeouts ----

const MAX_HEADER: usize = 16 * 1024;
const MAX_CONNS: usize = 16;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_DEADLINE: Duration = Duration::from_secs(10);

/// Handle to a running server.
pub struct Server {
    stop: AtomicBool,
    addr: SocketAddr,
}

impl Server {
    /// Stop accepting connections (wakes the accept loop).
    pub fn unblock(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
    }
}

struct Parsed {
    method: String,
    target: String,
    host: Option<String>,
    origin: Option<String>,
    token: Option<String>,
    body: Vec<u8>,
}

enum ReadErr {
    Status(u16),
    Drop,
}

fn read_request(s: &mut TcpStream) -> Result<Parsed, ReadErr> {
    let deadline = Instant::now() + REQUEST_DEADLINE;
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEADER {
            return Err(ReadErr::Status(431));
        }
        if Instant::now() > deadline {
            return Err(ReadErr::Status(408));
        }
        match s.read(&mut chunk) {
            Ok(0) => return Err(ReadErr::Drop),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => return Err(ReadErr::Status(408)),
        }
    };
    let head = std::str::from_utf8(&buf[..head_end]).map_err(|_| ReadErr::Status(400))?.to_string();
    let mut lines = head.split("\r\n");
    let mut rl = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(ver), None) = (rl.next(), rl.next(), rl.next(), rl.next()) else {
        return Err(ReadErr::Status(400));
    };
    if !ver.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(ReadErr::Status(400));
    }
    let (mut host, mut origin, mut token, mut clen) = (None, None, None, 0usize);
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { return Err(ReadErr::Status(400)) };
        let v = v.trim().to_string();
        match k.trim().to_ascii_lowercase().as_str() {
            "host" => host = Some(v),
            "origin" => origin = Some(v),
            "x-foxtrot-token" => token = Some(v),
            "content-length" => clen = v.parse().map_err(|_| ReadErr::Status(400))?,
            "transfer-encoding" => return Err(ReadErr::Status(501)),
            _ => {}
        }
    }
    if clen > MAX_BODY {
        return Err(ReadErr::Status(413));
    }
    let mut body: Vec<u8> = buf[head_end + 4..].to_vec();
    body.truncate(clen);
    while body.len() < clen {
        if Instant::now() > deadline {
            return Err(ReadErr::Status(408));
        }
        match s.read(&mut chunk) {
            Ok(0) => return Err(ReadErr::Status(400)),
            Ok(n) => {
                let take = n.min(clen - body.len());
                body.extend_from_slice(&chunk[..take]);
            }
            Err(_) => return Err(ReadErr::Status(408)),
        }
    }
    Ok(Parsed { method: method.to_ascii_uppercase(), target: target.to_string(), host, origin, token, body })
}

fn status_text(c: u16) -> &'static str {
    match c {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn write_reply(s: &mut TcpStream, r: &Reply) {
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\nContent-Length: {}\r\n",
        r.status,
        status_text(r.status),
        r.body.len()
    );
    if let Some(o) = &r.cors_origin {
        // Never reflect an origin that could inject header lines.
        if !o.chars().any(|c| c.is_control() || c == ' ') {
            out.push_str(&format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\n"));
            if r.preflight {
                out.push_str("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: X-Foxtrot-Token, Content-Type\r\nAccess-Control-Max-Age: 600\r\n");
            }
        }
    }
    out.push_str("\r\n");
    out.push_str(&r.body);
    let _ = s.write_all(out.as_bytes());
    let _ = s.flush();
}

fn handle_conn(be: &dyn Backend, mut s: TcpStream, port: u16) {
    let _ = s.set_read_timeout(Some(IO_TIMEOUT));
    let _ = s.set_write_timeout(Some(IO_TIMEOUT));
    let reply = match read_request(&mut s) {
        Ok(p) => {
            if !host_allowed(p.host.as_deref(), port) {
                err(403, "host not allowed", None)
            } else {
                handle(be, &p.method, &p.target, p.origin.as_deref(), p.token.as_deref(), &p.body)
            }
        }
        Err(ReadErr::Status(c)) => err(c, "bad request", None),
        Err(ReadErr::Drop) => return,
    };
    write_reply(&mut s, &reply);
    let _ = s.shutdown(Shutdown::Both);
}

struct ConnGuard(Arc<AtomicUsize>);
impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Bind to loopback and serve on a background thread. Returns the server handle (call
/// `unblock()` to stop) and the bound port.
pub fn serve(port: u16, be: Arc<dyn Backend>) -> std::io::Result<(Arc<Server>, u16)> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let addr = listener.local_addr()?;
    let bound = addr.port();
    let server = Arc::new(Server { stop: AtomicBool::new(false), addr });
    let s2 = server.clone();
    let active = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new().name("bridge-accept".into()).spawn(move || {
        for conn in listener.incoming() {
            if s2.stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut stream) = conn else { continue };
            if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNS {
                active.fetch_sub(1, Ordering::SeqCst);
                let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                write_reply(&mut stream, &err(503, "busy", None));
                continue;
            }
            let guard = ConnGuard(active.clone());
            let be = be.clone();
            let _ = std::thread::Builder::new().name("bridge-req".into()).spawn(move || {
                let _g = guard;
                handle_conn(be.as_ref(), stream, bound);
            });
        }
    })?;
    Ok((server, bound))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::net::TcpStream;

    struct Stub;
    impl Backend for Stub {
        fn token(&self) -> String {
            "secret".into()
        }
        fn add(&self, url: &str, _: Option<i64>) -> Result<AddResult, (u16, String)> {
            Ok(AddResult { title: url.into(), count: 1, job_ids: vec!["j1".into()], duplicates: 0 })
        }
        fn jobs(&self, ids: &[String]) -> Vec<Value> {
            ids.iter().map(|i| json!({ "id": i })).collect()
        }
        fn playlists(&self) -> Result<Vec<Value>, String> {
            Ok(vec![json!({ "id": 1, "name": "Mix" })])
        }
    }

    #[test]
    fn origins() {
        assert!(origin_allowed(None));
        assert!(origin_allowed(Some("moz-extension://abc")));
        assert!(origin_allowed(Some("chrome-extension://abc")));
        assert!(!origin_allowed(Some("https://evil.com")));
        assert!(!origin_allowed(Some("null")));
    }

    #[test]
    fn tokens() {
        assert!(token_ok("abc", Some("abc")));
        assert!(!token_ok("abc", Some("abd")));
        assert!(!token_ok("abc", Some("ab")));
        assert!(!token_ok("abc", None));
        assert!(!token_ok("", Some("")));
    }

    #[test]
    fn list_stripping() {
        let u = "https://www.youtube.com/watch?v=abc&list=PL1&index=3&t=10";
        let n = normalize_url(u, false);
        assert!(n.contains("v=abc") && n.contains("t=10"));
        assert!(!n.contains("list") && !n.contains("index"));
        assert_eq!(normalize_url(u, true), "https://www.youtube.com/playlist?list=PL1");
        let plain = "https://www.youtube.com/watch?v=abc";
        assert_eq!(normalize_url(plain, false), plain);
        let pl = "https://www.youtube.com/playlist?list=PL1";
        assert_eq!(normalize_url(pl, false), pl);
        assert_eq!(normalize_url("https://soundcloud.com/a/b?list=1", false), "https://soundcloud.com/a/b?list=1");
        assert_eq!(normalize_url("daft punk", false), "daft punk");
    }

    #[test]
    fn routing() {
        let r = handle(&Stub, "GET", "/api/ping", None, None, b"");
        assert_eq!(r.status, 200);
        assert!(r.body.contains("\"authed\":false"));
        assert!(handle(&Stub, "GET", "/api/ping", None, Some("secret"), b"").body.contains("\"authed\":true"));
        assert_eq!(handle(&Stub, "GET", "/api/playlists", None, None, b"").status, 401);
        assert_eq!(handle(&Stub, "GET", "/api/playlists", Some("https://x.com"), Some("secret"), b"").status, 403);
        assert_eq!(handle(&Stub, "GET", "/api/jobs?ids=a,b", None, Some("secret"), b"").body, r#"[{"id":"a"},{"id":"b"}]"#);
        assert_eq!(handle(&Stub, "POST", "/api/add", None, Some("secret"), b"{}").status, 400);
        let ok = handle(&Stub, "POST", "/api/add", None, Some("secret"), br#"{"url":"https://www.youtube.com/watch?v=a&list=b"}"#);
        assert_eq!(ok.status, 200);
        assert!(ok.body.contains("jobIds") && !ok.body.contains("list="));
        let pre = handle(&Stub, "OPTIONS", "/api/add", Some("moz-extension://x"), None, b"");
        assert!(pre.preflight && pre.cors_origin.is_some());
        assert_eq!(handle(&Stub, "OPTIONS", "/api/add", Some("https://x.com"), None, b"").status, 403);
    }

    fn http(port: u16, req: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(req.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn live_server() {
        let (srv, port) = serve(0, Arc::new(Stub)).unwrap();
        let h = format!("Host: 127.0.0.1:{port}\r\n");
        let ping = http(port, &format!("GET /api/ping HTTP/1.1\r\n{h}Connection: close\r\n\r\n"));
        assert!(ping.starts_with("HTTP/1.1 200") && ping.contains("\"app\":\"foxtrot\""));
        let bad = http(port, &format!("GET /api/playlists HTTP/1.1\r\n{h}Connection: close\r\n\r\n"));
        assert!(bad.starts_with("HTTP/1.1 401"));
        let good = http(port, &format!("GET /api/playlists HTTP/1.1\r\n{h}X-Foxtrot-Token: secret\r\nConnection: close\r\n\r\n"));
        assert!(good.starts_with("HTTP/1.1 200") && good.contains("Mix"));
        let evil = http(port, &format!("GET /api/ping HTTP/1.1\r\n{h}Origin: https://evil.com\r\nConnection: close\r\n\r\n"));
        assert!(evil.starts_with("HTTP/1.1 403"));
        assert!(!evil.to_ascii_lowercase().contains("access-control-allow-origin"));
        // DNS rebinding: attacker domain in Host
        let rebind = http(port, &format!("GET /api/ping HTTP/1.1\r\nHost: evil.com:{port}\r\nConnection: close\r\n\r\n"));
        assert!(rebind.starts_with("HTTP/1.1 403"));
        let nohost = http(port, "GET /api/ping HTTP/1.0\r\n\r\n");
        assert!(nohost.starts_with("HTTP/1.1 403"));
        // oversize body is refused without being read
        let big = http(port, &format!("POST /api/add HTTP/1.1\r\n{h}X-Foxtrot-Token: secret\r\nContent-Length: 999999\r\n\r\n"));
        assert!(big.starts_with("HTTP/1.1 413"));
        let add = |u: &str| {
            let body = format!("{{\"url\":\"{u}\"}}");
            http(port, &format!("POST /api/add HTTP/1.1\r\n{h}X-Foxtrot-Token: secret\r\nContent-Length: {}\r\n\r\n{body}", body.len()))
        };
        assert!(add("https://www.youtube.com/watch?v=a").starts_with("HTTP/1.1 200"));
        assert!(add("file:///C:/Windows/win.ini").starts_with("HTTP/1.1 400"));
        assert!(add("http://127.0.0.1:8080/x").starts_with("HTTP/1.1 400"));
        srv.unblock();
    }

    #[test]
    fn slow_client_is_cut_off() {
        let (srv, port) = serve(0, Arc::new(Stub)).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1").unwrap();
        // never finish the headers: the server must close within its deadline
        let t = Instant::now();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        assert!(t.elapsed() < Duration::from_secs(15));
        assert!(out.starts_with("HTTP/1.1 408"));
        srv.unblock();
    }

    #[test]
    fn host_and_url_rules() {
        assert!(host_allowed(Some("127.0.0.1:47823"), 47823));
        assert!(host_allowed(Some("localhost:47823"), 47823));
        assert!(!host_allowed(Some("127.0.0.1:1"), 47823));
        assert!(!host_allowed(Some("evil.com:47823"), 47823));
        assert!(!host_allowed(Some("127.0.0.1.evil.com:47823"), 47823));
        assert!(!host_allowed(None, 47823));
        assert!(add_url_allowed("https://music.youtube.com/watch?v=x"));
        assert!(add_url_allowed("https://open.spotify.com/track/abc"));
        assert!(add_url_allowed("https://on.soundcloud.com/abc"));
        assert!(add_url_allowed("daft punk - one more time"));
        assert!(!add_url_allowed("https://evilyoutube.com/x"));
        assert!(!add_url_allowed("https://youtube.com.evil.com/x"));
        assert!(!add_url_allowed("http://192.168.1.1/"));
        assert!(!add_url_allowed("file:///etc/passwd"));
        assert!(!add_url_allowed("--exec calc"));
        assert!(!add_url_allowed(""));
    }
}
