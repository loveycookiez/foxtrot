//! Deezer and iTunes access for online matching: one shared client, a request limiter that
//! stays under Deezer's ~50 requests / 5 s, back-off on quota errors, and pure JSON parsers.

use std::collections::{HashMap, VecDeque};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;

use crate::models::OnlineMatch;

const UA: &str = "Foxtrot/0.1 (local music player)";
/// Deezer allows 50 requests per 5 seconds; stay clearly below.
const DZ_BURST: usize = 40;
const DZ_WINDOW: Duration = Duration::from_secs(5);
/// Apple rate-limits the search API to roughly 20 calls a minute.
const IT_GAP: Duration = Duration::from_millis(3_200);

/// Why a lookup could not be completed.
#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// No connection (or timeouts): leave tracks pending and stop quietly.
    Offline,
    /// HTTP 429 / quota error that persisted after retries.
    RateLimited,
    /// The provider says the thing does not exist.
    NotFound,
    Other(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Offline => f.write_str("offline"),
            Fail::RateLimited => f.write_str("rate limited"),
            Fail::NotFound => f.write_str("not found"),
            Fail::Other(s) => f.write_str(s),
        }
    }
}

fn map_req(e: reqwest::Error) -> Fail {
    if e.is_decode() || e.is_status() || e.is_builder() {
        Fail::Other(e.to_string())
    } else {
        Fail::Offline
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackDetail {
    pub isrc: Option<String>,
    pub track_no: Option<u32>,
    pub year: Option<i32>,
    pub album_id: Option<u64>,
    pub album: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlbumInfo {
    pub genre: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i32>,
}

pub struct Net {
    client: reqwest::Client,
    dz_window: AsyncMutex<VecDeque<Instant>>,
    dz_blocked_until: parking_lot::Mutex<Option<Instant>>,
    it_next: AsyncMutex<Instant>,
    tracks: parking_lot::Mutex<HashMap<u64, TrackDetail>>,
    albums: parking_lot::Mutex<HashMap<u64, AlbumInfo>>,
}

static NET: LazyLock<Net> = LazyLock::new(Net::new);

/// The shared client (cheap to call).
pub fn net() -> &'static Net {
    &NET
}

impl Net {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(6))
            .build()
            .unwrap_or_default();
        Net {
            client,
            dz_window: AsyncMutex::new(VecDeque::new()),
            dz_blocked_until: parking_lot::Mutex::new(None),
            it_next: AsyncMutex::new(Instant::now()),
            tracks: parking_lot::Mutex::new(HashMap::new()),
            albums: parking_lot::Mutex::new(HashMap::new()),
        }
    }

    async fn dz_acquire(&self) {
        loop {
            let blocked = *self.dz_blocked_until.lock();
            if let Some(until) = blocked {
                let now = Instant::now();
                if until > now {
                    tokio::time::sleep(until - now).await;
                    continue;
                }
            }
            let wait = {
                let mut w = self.dz_window.lock().await;
                let now = Instant::now();
                while w.front().is_some_and(|t| now.duration_since(*t) >= DZ_WINDOW) {
                    w.pop_front();
                }
                if w.len() < DZ_BURST {
                    w.push_back(now);
                    return;
                }
                DZ_WINDOW.saturating_sub(now.duration_since(w[0])) + Duration::from_millis(20)
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// GET a Deezer API path as JSON, with limiter and quota back-off.
    async fn dz_get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Fail> {
        for attempt in 0..3u64 {
            self.dz_acquire().await;
            let resp = self
                .client
                .get(format!("https://api.deezer.com{path}"))
                .query(query)
                .send()
                .await
                .map_err(map_req)?;
            let status = resp.status();
            if status.as_u16() == 429 {
                self.dz_backoff(attempt);
                continue;
            }
            if !status.is_success() {
                return Err(if status.is_server_error() { Fail::Other(format!("deezer HTTP {status}")) } else { Fail::NotFound });
            }
            let v: Value = resp.json().await.map_err(map_req)?;
            if let Some(err) = v.get("error") {
                match err.get("code").and_then(Value::as_i64).unwrap_or(0) {
                    4 | 100 => {
                        self.dz_backoff(attempt);
                        continue;
                    }
                    800 => return Err(Fail::NotFound),
                    code => return Err(Fail::Other(format!("deezer error {code}"))),
                }
            }
            return Ok(v);
        }
        Err(Fail::RateLimited)
    }

    fn dz_backoff(&self, attempt: u64) {
        *self.dz_blocked_until.lock() = Some(Instant::now() + Duration::from_secs(2 + 4 * attempt));
    }

    pub async fn deezer_search(&self, q: &str, limit: u32) -> Result<Vec<OnlineMatch>, Fail> {
        let v = self.dz_get("/search", &[("q", q.to_string()), ("limit", limit.to_string())]).await?;
        Ok(parse_deezer_search(&v))
    }

    /// Exact lookup by ISRC (`/track/isrc:XXX`).
    pub async fn deezer_by_isrc(&self, isrc: &str) -> Result<Option<OnlineMatch>, Fail> {
        match self.dz_get(&format!("/track/isrc:{isrc}"), &[]).await {
            Ok(v) => {
                let mut m = parse_deezer_track_match(&v);
                if let Some(m) = m.as_mut() {
                    if m.isrc.is_none() {
                        m.isrc = Some(isrc.to_string());
                    }
                }
                Ok(m)
            }
            Err(Fail::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub async fn deezer_track(&self, id: u64) -> Result<TrackDetail, Fail> {
        if let Some(d) = self.tracks.lock().get(&id) {
            return Ok(d.clone());
        }
        let v = self.dz_get(&format!("/track/{id}"), &[]).await?;
        let d = parse_deezer_track(&v);
        let mut g = self.tracks.lock();
        if g.len() > 500 {
            g.clear();
        }
        g.insert(id, d.clone());
        Ok(d)
    }

    pub async fn deezer_album(&self, id: u64) -> Result<AlbumInfo, Fail> {
        if let Some(a) = self.albums.lock().get(&id) {
            return Ok(a.clone());
        }
        let v = self.dz_get(&format!("/album/{id}"), &[]).await?;
        let a = parse_deezer_album(&v);
        let mut g = self.albums.lock();
        if g.len() > 500 {
            g.clear();
        }
        g.insert(id, a.clone());
        Ok(a)
    }

    pub async fn itunes_search(&self, term: &str, limit: u32) -> Result<Vec<OnlineMatch>, Fail> {
        {
            let mut next = self.it_next.lock().await;
            let now = Instant::now();
            if *next > now {
                tokio::time::sleep(*next - now).await;
            }
            *next = Instant::now() + IT_GAP;
        }
        let resp = self
            .client
            .get("https://itunes.apple.com/search")
            .query(&[("term", term), ("entity", "song"), ("limit", limit.to_string().as_str())])
            .send()
            .await
            .map_err(map_req)?;
        let status = resp.status();
        if status.as_u16() == 429 || status.as_u16() == 403 {
            return Err(Fail::RateLimited);
        }
        if !status.is_success() {
            return Err(Fail::Other(format!("itunes HTTP {status}")));
        }
        let v: Value = resp.json().await.map_err(map_req)?;
        Ok(parse_itunes(&v))
    }

    /// Fill a Deezer candidate with the details the search result lacks (ISRC, track number,
    /// year, genre, album artist). Failures are not fatal: whatever was found is kept.
    pub async fn enrich_deezer(&self, m: &mut OnlineMatch) -> Result<(), Fail> {
        let Some(id) = m.id.strip_prefix("deezer:").and_then(|s| s.parse::<u64>().ok()) else {
            return Ok(());
        };
        let d = self.deezer_track(id).await?;
        merge_detail(m, &d);
        if let Some(aid) = d.album_id {
            match self.deezer_album(aid).await {
                Ok(a) => {
                    if m.genre.is_none() {
                        m.genre = a.genre;
                    }
                    if m.album_artist.is_none() {
                        m.album_artist = a.album_artist;
                    }
                    if m.year.is_none() {
                        m.year = a.year;
                    }
                }
                Err(Fail::Offline) => return Err(Fail::Offline),
                Err(_) => {}
            }
        }
        Ok(())
    }
}

impl Default for Net {
    fn default() -> Self {
        Self::new()
    }
}

pub fn merge_detail(m: &mut OnlineMatch, d: &TrackDetail) {
    if m.isrc.is_none() {
        m.isrc = d.isrc.clone();
    }
    if m.track_no.is_none() {
        m.track_no = d.track_no;
    }
    if m.year.is_none() {
        m.year = d.year;
    }
    if m.album.is_none() {
        m.album = d.album.clone();
    }
    if m.cover_url.is_none() {
        m.cover_url = d.cover_url.clone();
    }
}

// ───────────────────────── parsers (pure) ─────────────────────────

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}

fn https(url: Option<String>) -> Option<String> {
    url.filter(|u| u.starts_with("https://"))
}

fn year_of(date: &str) -> Option<i32> {
    date.get(0..4).and_then(|y| y.parse::<i32>().ok()).filter(|y| *y >= 1000)
}

fn deezer_cover(album: &Value) -> Option<String> {
    https(s(album, "cover_xl")).or_else(|| https(s(album, "cover_big")))
}

fn parse_deezer_item(it: &Value) -> Option<OnlineMatch> {
    let id = it.get("id").and_then(Value::as_u64)?;
    let title = s(it, "title")?;
    let artist = it.get("artist").and_then(|a| s(a, "name"))?;
    let album = it.get("album");
    Some(OnlineMatch {
        id: format!("deezer:{id}"),
        title,
        artist,
        album: album.and_then(|a| s(a, "title")),
        album_artist: None,
        genre: None,
        year: it.get("release_date").and_then(Value::as_str).and_then(year_of),
        track_no: it.get("track_position").and_then(Value::as_u64).filter(|n| *n > 0).map(|n| n as u32),
        duration_ms: it.get("duration").and_then(Value::as_u64).filter(|d| *d > 0).map(|d| d * 1000),
        isrc: s(it, "isrc"),
        cover_url: album.and_then(deezer_cover),
        score: 0.0,
    })
}

pub fn parse_deezer_search(v: &Value) -> Vec<OnlineMatch> {
    v.get("data").and_then(Value::as_array).map(|a| a.iter().filter_map(parse_deezer_item).collect()).unwrap_or_default()
}

/// A full `/track/{id}` body as a candidate.
pub fn parse_deezer_track_match(v: &Value) -> Option<OnlineMatch> {
    parse_deezer_item(v)
}

pub fn parse_deezer_track(v: &Value) -> TrackDetail {
    let album = v.get("album");
    TrackDetail {
        isrc: s(v, "isrc"),
        track_no: v.get("track_position").and_then(Value::as_u64).filter(|n| *n > 0).map(|n| n as u32),
        year: v
            .get("release_date")
            .and_then(Value::as_str)
            .and_then(year_of)
            .or_else(|| album.and_then(|a| a.get("release_date")).and_then(Value::as_str).and_then(year_of)),
        album_id: album.and_then(|a| a.get("id")).and_then(Value::as_u64),
        album: album.and_then(|a| s(a, "title")),
        cover_url: album.and_then(deezer_cover),
    }
}

pub fn parse_deezer_album(v: &Value) -> AlbumInfo {
    let genre = v
        .pointer("/genres/data")
        .and_then(Value::as_array)
        .and_then(|g| g.iter().filter_map(|x| s(x, "name")).find(|n| !matches!(n.to_lowercase().as_str(), "multi-genre" | "unknown")));
    AlbumInfo {
        genre,
        album_artist: v.get("artist").and_then(|a| s(a, "name")),
        year: v.get("release_date").and_then(Value::as_str).and_then(year_of),
    }
}

/// iTunes artwork URLs are 100x100; the same path serves larger sizes.
pub fn itunes_big_cover(url: &str) -> String {
    static SIZE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"/\d+x\d+(bb|sr)?\.(jpg|png)$").unwrap());
    SIZE.replace(url, "/1000x1000bb.$2").into_owned()
}

pub fn parse_itunes(v: &Value) -> Vec<OnlineMatch> {
    let Some(arr) = v.get("results").and_then(Value::as_array) else {
        return vec![];
    };
    arr.iter()
        .filter(|r| r.get("kind").and_then(Value::as_str).is_none_or(|k| k == "song"))
        .filter_map(|r| {
            let id = r.get("trackId").and_then(Value::as_u64)?;
            Some(OnlineMatch {
                id: format!("itunes:{id}"),
                title: s(r, "trackName")?,
                artist: s(r, "artistName")?,
                album: s(r, "collectionName"),
                album_artist: s(r, "collectionArtistName"),
                genre: s(r, "primaryGenreName"),
                year: r.get("releaseDate").and_then(Value::as_str).and_then(year_of),
                track_no: r.get("trackNumber").and_then(Value::as_u64).filter(|n| *n > 0).map(|n| n as u32),
                duration_ms: r.get("trackTimeMillis").and_then(Value::as_u64).filter(|d| *d > 0),
                isrc: None,
                cover_url: https(s(r, "artworkUrl100").map(|u| itunes_big_cover(&u))),
                score: 0.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn parses_deezer_search_fixture() {
        let v = fx(include_str!("fixtures/dz_search.json"));
        let r = parse_deezer_search(&v);
        assert_eq!(r.len(), 4);
        assert_eq!(r[1].id, "deezer:67238735");
        assert_eq!(r[1].artist, "Daft Punk");
        assert_eq!(r[1].album.as_deref(), Some("Random Access Memories"));
        assert_eq!(r[1].duration_ms, Some(367_000));
        assert_eq!(r[1].isrc.as_deref(), Some("USQX91300108"));
        assert!(r[1].cover_url.as_deref().unwrap_or("").starts_with("https://"));
    }

    #[test]
    fn parses_deezer_track_and_album_fixtures() {
        let d = parse_deezer_track(&fx(include_str!("fixtures/dz_track.json")));
        assert_eq!(d.track_no, Some(8));
        assert_eq!(d.year, Some(2013));
        assert_eq!(d.album_id, Some(6575789));
        assert_eq!(d.isrc.as_deref(), Some("USQX91300108"));
        let a = parse_deezer_album(&fx(include_str!("fixtures/dz_album.json")));
        assert_eq!(a.genre.as_deref(), Some("Dance"));
        assert_eq!(a.album_artist.as_deref(), Some("Daft Punk"));
        assert_eq!(a.year, Some(2013));
        let mut m = parse_deezer_search(&fx(include_str!("fixtures/dz_search.json"))).remove(1);
        merge_detail(&mut m, &d);
        assert_eq!(m.track_no, Some(8));
        assert_eq!(m.year, Some(2013));
    }

    #[test]
    fn parses_itunes_fixture() {
        let r = parse_itunes(&fx(include_str!("fixtures/it_search.json")));
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].id, "itunes:617154366");
        assert_eq!(r[0].title, "Get Lucky");
        assert_eq!(r[0].album_artist.as_deref(), Some("Daft Punk"));
        assert_eq!(r[0].track_no, Some(8));
        assert_eq!(r[0].year, Some(2013));
        assert_eq!(r[0].duration_ms, Some(369_629));
        assert!(r[0].cover_url.as_deref().unwrap_or("").ends_with("/1000x1000bb.jpg"));
    }

    #[test]
    fn parsers_tolerate_garbage() {
        assert!(parse_deezer_search(&fx("{}")).is_empty());
        assert!(parse_deezer_search(&fx(r#"{"data":[{"id":1},{"title":"x"}]}"#)).is_empty());
        assert!(parse_itunes(&fx(r#"{"results":[{"kind":"song"}]}"#)).is_empty());
        assert_eq!(parse_deezer_track(&fx("{}")), TrackDetail::default());
    }

    #[test]
    fn http_cover_urls_are_dropped() {
        let v = fx(r#"{"data":[{"id":1,"title":"a","artist":{"name":"b"},"album":{"title":"c","cover_xl":"http://x/y.jpg"}}]}"#);
        assert!(parse_deezer_search(&v)[0].cover_url.is_none());
    }
}
