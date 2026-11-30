//! Minimal Deezer public API client (no key): polite UA, 8 s timeout, at most 4 requests in
//! flight and a hard per-refresh request budget.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::error::{AppError, AppResult};

pub const BASE: &str = "https://api.deezer.com";
pub const MAX_CONCURRENCY: usize = 4;
pub const REQUEST_BUDGET: usize = 58;
/// Hard wall-clock limit for one feed build; later requests fail fast once it has passed.
pub const DEADLINE: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DzArtist {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub nb_fan: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DzAlbum {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub cover_xl: Option<String>,
    #[serde(default)]
    pub cover_big: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub record_type: Option<String>,
    #[serde(default)]
    pub fans: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DzTrack {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub title_short: Option<String>,
    #[serde(default)]
    pub title_version: Option<String>,
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub rank: Option<u64>,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub isrc: Option<String>,
    #[serde(default)]
    pub artist: Option<DzArtist>,
    #[serde(default)]
    pub album: Option<DzAlbum>,
}

impl DzTrack {
    /// Title with the version suffix, e.g. "Song (Live)". Deezer's `title` already includes
    /// the version for most tracks.
    pub fn full_title(&self) -> String {
        let v = self.title_version.as_deref().unwrap_or("").trim();
        if v.is_empty() || self.title.contains(v) {
            self.title.clone()
        } else {
            format!("{} {}", self.title, v)
        }
    }
}

/// Parse a `{ "data": [...] }` page, skipping malformed items; error bodies give an empty list.
pub fn parse_page<T: DeserializeOwned>(v: &Value) -> Vec<T> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| a.iter().filter_map(|x| serde_json::from_value::<T>(x.clone()).ok()).collect())
        .unwrap_or_default()
}

pub struct Dz {
    client: reqwest::Client,
    sem: Arc<Semaphore>,
    used: AtomicUsize,
    ok: AtomicUsize,
    limited: AtomicUsize,
    started: Instant,
    budget: usize,
}

impl Dz {
    pub fn new() -> AppResult<Self> {
        Self::with_budget(REQUEST_BUDGET)
    }

    pub fn with_budget(budget: usize) -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .user_agent("Foxtrot/0.1 (local music player)")
            .timeout(Duration::from_secs(8))
            .build()?;
        Ok(Dz {
            client,
            sem: Arc::new(Semaphore::new(MAX_CONCURRENCY)),
            used: AtomicUsize::new(0),
            ok: AtomicUsize::new(0),
            limited: AtomicUsize::new(0),
            started: Instant::now(),
            budget,
        })
    }

    pub fn requests_used(&self) -> usize {
        self.used.load(Ordering::SeqCst).min(self.budget)
    }

    /// Number of requests that returned a usable body (0 means we are probably offline).
    pub fn requests_ok(&self) -> usize {
        self.ok.load(Ordering::SeqCst)
    }

    /// Number of quota / rate-limit answers (Deezer sends HTTP 200 with `{"error":{"code":4}}`).
    pub fn rate_limited(&self) -> usize {
        self.limited.load(Ordering::SeqCst)
    }

    /// GET `{BASE}{path}` as JSON. Errors when the budget or deadline is spent, the request
    /// fails, or Deezer answers with an `error` body (a quota error is retried once).
    pub async fn get(&self, path: impl Into<String>, query: Vec<(&'static str, String)>) -> AppResult<Value> {
        let path: String = path.into();
        let mut retried = false;
        loop {
            if self.started.elapsed() > DEADLINE {
                return Err(AppError::Other("deezer deadline exceeded".into()));
            }
            if self.used.fetch_add(1, Ordering::SeqCst) >= self.budget {
                return Err(AppError::Other("deezer request budget exhausted".into()));
            }
            let v = {
                let _permit = self.sem.acquire().await.map_err(|e| AppError::Other(e.to_string()))?;
                let r = self.client.get(format!("{BASE}{path}")).query(&query).send().await?.error_for_status()?;
                r.json::<Value>().await?
            };
            if let Some(err) = v.get("error") {
                let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
                if code == 4 || code == 100 {
                    self.limited.fetch_add(1, Ordering::SeqCst);
                    if !retried {
                        retried = true;
                        tokio::time::sleep(Duration::from_millis(1500)).await;
                        continue;
                    }
                }
                return Err(AppError::Other(format!("deezer error {code}")));
            }
            self.ok.fetch_add(1, Ordering::SeqCst);
            return Ok(v);
        }
    }

    pub async fn list<T: DeserializeOwned>(&self, path: impl Into<String>, query: Vec<(&'static str, String)>) -> Vec<T> {
        let path: String = path.into();
        match self.get(path.as_str(), query).await {
            Ok(v) => parse_page(&v),
            Err(e) => {
                log::debug!("deezer {path} failed: {e}");
                vec![]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fixture_pages() {
        let v: Value = serde_json::from_str(include_str!("fixtures/radio.json")).unwrap();
        let tracks: Vec<DzTrack> = parse_page(&v);
        assert!(tracks.len() >= 5);
        let t = &tracks[0];
        assert!(t.id > 0 && !t.title.is_empty());
        assert!(t.preview.as_deref().unwrap_or("").starts_with("https://"));
        assert!(t.album.as_ref().and_then(|a| a.cover_xl.clone()).is_some());
        assert!(t.artist.as_ref().map(|a| !a.name.is_empty()).unwrap_or(false));
    }

    #[test]
    fn error_body_is_empty_page() {
        let v: Value = serde_json::from_str(r#"{"error":{"type":"Exception","message":"Quota","code":4}}"#).unwrap();
        assert!(parse_page::<DzTrack>(&v).is_empty());
    }
}
