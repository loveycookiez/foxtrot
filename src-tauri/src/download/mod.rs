//! Downloads (OWNER: download agent): yt-dlp/ffmpeg bootstrap, source resolvers
//! (YouTube, YouTube Music, SoundCloud, Spotify API + scrape fallback, Deezer/iTunes
//! metadata), match scoring, job queue, tagging + cover embedding, library insert.

pub mod loudness;
pub mod manager;
pub mod matcher;
pub mod metadata;
pub mod sources;
pub mod tagging;
pub mod tools;
pub mod ytdlp;

pub use manager::DownloadManager;

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::db::Db;
use crate::models::Settings;
use crate::state::{Paths, SharedSettings};

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// Cheaply cloneable context shared by every download submodule.
#[derive(Clone)]
pub struct Ctx {
    pub app: Option<AppHandle>,
    pub db: Db,
    pub paths: Paths,
    pub settings: SharedSettings,
    /// Short-timeout client for API calls.
    pub http: reqwest::Client,
    /// No total timeout (large file downloads).
    pub http_long: reqwest::Client,
}

impl Ctx {
    pub fn new(app: Option<AppHandle>, db: Db, paths: Paths, settings: SharedSettings) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(15))
            .gzip(true)
            .build()
            .unwrap_or_default();
        let http_long = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_default();
        Self { app, db, paths, settings, http, http_long }
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Some(app) = &self.app {
            let _ = app.emit(event, payload);
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }
}

/// Live smoke tests (network + tools). Run with:
/// `RS_SMOKE_DIR=<dir> cargo test --lib download::smoke -- --ignored --nocapture --test-threads=1`
#[cfg(test)]
mod smoke {
    use super::*;
    use crate::models::Settings;
    use parking_lot::RwLock;
    use std::sync::Arc;

    fn ctx() -> Ctx {
        let base = std::path::PathBuf::from(std::env::var("RS_SMOKE_DIR").expect("RS_SMOKE_DIR"));
        let paths = Paths {
            app_data: base.clone(),
            db_file: base.join("library.db"),
            covers_dir: base.join("covers"),
            tools_dir: base.join("tools"),
            temp_dir: base.join("temp"),
            default_music_dir: base.join("music"),
            user_music_dir: base.clone(),
        };
        for d in [&paths.app_data, &paths.covers_dir, &paths.tools_dir, &paths.temp_dir] {
            std::fs::create_dir_all(d).unwrap();
        }
        let db = Db::open(&paths.db_file).unwrap();
        Ctx::new(None, db, paths, Arc::new(RwLock::new(Settings::default())))
    }

    #[tokio::test]
    #[ignore]
    async fn install_tools() {
        let c = ctx();
        tools::ensure(&c).await.unwrap();
        println!("{:?}", tools::status(&c.paths, false).await);
    }

    #[tokio::test]
    #[ignore]
    async fn resolve_spotify_track_embed() {
        let c = ctx();
        let r = sources::resolve(&c, "https://open.spotify.com/track/0VjIjW4GlUZAMYd2vXMi3b").await.unwrap();
        println!("{:#?}", r);
        let r = sources::resolve(&c, "https://open.spotify.com/album/4yP0hdKOZPNshxUOjY0cZj").await.unwrap();
        println!("{} items, first: {:#?}", r.items.len(), r.items.first());
    }

    #[tokio::test]
    #[ignore]
    async fn resolve_query_and_match() {
        let c = ctx();
        let s = c.settings();
        for q in ["The Weeknd - Blinding Lights", "Daft Punk - One More Time", "Queen - Bohemian Rhapsody"] {
            let r = sources::resolve(&c, q).await.unwrap();
            let t = &r.items[0];
            println!("RESOLVED {q:?} -> {} / {} / {:?} isrc={:?} dur={:?}", t.artist, t.title, t.album, t.isrc, t.duration_ms);
            let src = matcher::SourceInfo { title: t.title.clone(), artist: t.artist.clone(), duration_ms: t.duration_ms, isrc: t.isrc.clone() };
            let cands = matcher::find(&c, &src, s.prefer_youtube_music, s.match_auto_accept).await.unwrap();
            println!("DECISION {:?}", matcher::decide(&cands, s.match_auto_accept, s.match_min_score));
            for cd in cands.iter().take(5) {
                println!("  {:.2} | {} | {} | {:?}ms | {}", cd.score, cd.title, cd.channel, cd.duration_ms, cd.reasons.join("; "));
            }
        }
    }

    #[tokio::test]
    #[ignore]
    async fn resolve_youtube_and_search() {
        let c = ctx();
        let r = sources::resolve(&c, "https://www.youtube.com/watch?v=4NRXx6U8ABQ").await.unwrap();
        println!("{:#?}", r.items);
        let r = sources::search(&c, "daft punk one more time", crate::models::SearchSource::YoutubeMusic, 5).await.unwrap();
        for x in r { println!("YTM {} | {} | {:?} | {}", x.title, x.artist, x.duration_ms, x.url); }
        let r = sources::search(&c, "daft punk one more time", crate::models::SearchSource::Soundcloud, 3).await.unwrap();
        for x in r { println!("SC {} | {} | {:?} | {}", x.title, x.artist, x.duration_ms, x.url); }
    }
}

/// True for an absolute http(s) URL with a host. Used before handing any URL to yt-dlp.
pub fn is_http_url(s: &str) -> bool {
    s == s.trim()
        && !s.starts_with('-')
        && url::Url::parse(s).map(|u| matches!(u.scheme(), "http" | "https") && u.has_host()).unwrap_or(false)
}

#[cfg(test)]
mod url_tests {
    use super::is_http_url;
    #[test]
    fn http_only() {
        assert!(is_http_url("https://www.youtube.com/watch?v=a"));
        assert!(!is_http_url("--exec=calc"));
        assert!(!is_http_url("file:///C:/x"));
        assert!(!is_http_url("ytsearch5:x"));
        assert!(!is_http_url(" https://x.com"));
    }
}

/// Largest cover image we accept from the network or disk.
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

/// Read a response body, failing once it exceeds `max` bytes (guards against hostile or
/// runaway servers filling memory).
pub async fn read_limited(mut resp: reqwest::Response, max: usize) -> crate::error::AppResult<Vec<u8>> {
    if resp.content_length().is_some_and(|l| l > max as u64) {
        return Err(crate::error::AppError::Invalid("response too large".into()));
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if out.len() + chunk.len() > max {
            return Err(crate::error::AppError::Invalid("response too large".into()));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// http(s) URL whose host is not loopback / private / link-local / an intranet-style name.
/// Hostnames are not resolved, so this blocks literal and obvious targets only (SSRF
/// hardening for user-supplied cover URLs, not a complete defence against DNS tricks).
pub fn is_public_http_url(s: &str) -> bool {
    use std::net::IpAddr;
    let Ok(u) = url::Url::parse(s) else { return false };
    if !matches!(u.scheme(), "http" | "https") {
        return false;
    }
    match u.host() {
        None => false,
        Some(url::Host::Ipv4(ip)) => is_public_ip(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => is_public_ip(IpAddr::V6(ip)),
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            d.contains('.')
                && d != "localhost"
                && !d.ends_with(".localhost")
                && !d.ends_with(".local")
                && !d.ends_with(".internal")
                && !d.ends_with(".lan")
                && !d.ends_with(".home.arpa")
        }
    }
}

fn is_public_ip(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])))
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(m));
            }
            let s = v.segments();
            !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80)
        }
    }
}

#[cfg(test)]
mod net_tests {
    use super::is_public_http_url as p;
    #[test]
    fn ssrf_blocklist() {
        assert!(p("https://i.scdn.co/image/x"));
        assert!(p("http://8.8.8.8/x"));
        for u in [
            "http://127.0.0.1/x", "http://localhost:8080/", "http://192.168.1.1/", "http://10.0.0.1/", "http://169.254.169.254/latest",
            "http://[::1]/", "http://[fd00::1]/", "http://[::ffff:127.0.0.1]/", "http://printer.local/", "http://intranet/", "file:///C:/x",
            "http://0.0.0.0/", "http://100.64.0.1/",
        ] {
            assert!(!p(u), "{u}");
        }
    }
}
