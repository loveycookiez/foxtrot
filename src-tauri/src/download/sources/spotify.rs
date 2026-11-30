//! Spotify: Web API (client credentials) with an embed-page scrape fallback.
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Ctx;
use crate::db::{kv_get, kv_set};
use crate::error::{AppError, AppResult};
use crate::models::{ResolvedInput, ResolvedTrack, SearchResult, SearchSource};
use crate::error::now_ms;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Track,
    Album,
    Playlist,
}

impl Kind {
    fn as_str(&self) -> &'static str {
        match self {
            Kind::Track => "track",
            Kind::Album => "album",
            Kind::Playlist => "playlist",
        }
    }
}

static URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:open\.spotify\.com/(?:intl-[a-z]+/)?(?:embed/)?|spotify:)(track|album|playlist)[/:]([A-Za-z0-9]{10,30})").unwrap()
});
static NEXT_DATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#).unwrap()
});

pub fn parse_url(input: &str) -> Option<(Kind, String)> {
    let c = URL_RE.captures(input)?;
    let kind = match c.get(1)?.as_str().to_ascii_lowercase().as_str() {
        "track" => Kind::Track,
        "album" => Kind::Album,
        _ => Kind::Playlist,
    };
    Some((kind, c.get(2)?.as_str().to_string()))
}

pub fn has_keys(ctx: &Ctx) -> bool {
    let s = ctx.settings.read();
    !s.spotify_client_id.trim().is_empty() && !s.spotify_client_secret.trim().is_empty()
}

// ───────────────────────── Web API ─────────────────────────

#[derive(Serialize, Deserialize)]
struct StoredToken {
    token: String,
    expires_at: i64,
    client_id: String,
}

async fn token(ctx: &Ctx) -> AppResult<String> {
    let (id, secret) = {
        let s = ctx.settings.read();
        (s.spotify_client_id.trim().to_string(), s.spotify_client_secret.trim().to_string())
    };
    if id.is_empty() || secret.is_empty() {
        return Err(AppError::Invalid("no Spotify API keys".into()));
    }
    if let Ok(Some(t)) = kv_get::<StoredToken>(&ctx.db, "spotify_token") {
        if t.client_id == id && t.expires_at > now_ms() + 30_000 {
            return Ok(t.token);
        }
    }
    let resp = ctx
        .http
        .post("https://accounts.spotify.com/api/token")
        .basic_auth(&id, Some(&secret))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::Other(format!("Spotify auth failed: HTTP {}", resp.status())));
    }
    let v: Value = resp.json().await?;
    let tok = v.get("access_token").and_then(|x| x.as_str()).ok_or_else(|| AppError::Other("Spotify auth: no token".into()))?.to_string();
    let ttl = v.get("expires_in").and_then(|x| x.as_i64()).unwrap_or(3600);
    let _ = kv_set(&ctx.db, "spotify_token", &StoredToken { token: tok.clone(), expires_at: now_ms() + ttl * 1000, client_id: id });
    Ok(tok)
}

async fn api_get(ctx: &Ctx, url: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    let tok = token(ctx).await?;
    let resp = ctx.http.get(url).bearer_auth(tok).query(query).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::Other(format!("Spotify API HTTP {} for {url}", resp.status())));
    }
    Ok(resp.json().await?)
}

fn best_image(images: Option<&Value>) -> Option<String> {
    images?
        .as_array()?
        .iter()
        .max_by_key(|i| i.get("width").and_then(|w| w.as_u64()).unwrap_or(0))
        .and_then(|i| i.get("url"))
        .and_then(|u| u.as_str())
        .map(String::from)
}

fn year_of(date: Option<&str>) -> Option<i32> {
    date.and_then(|d| d.get(0..4)).and_then(|y| y.parse().ok())
}

fn api_track(t: &Value, album_ctx: Option<&Value>) -> Option<ResolvedTrack> {
    if t.get("type").and_then(|x| x.as_str()).is_some_and(|x| x != "track") {
        return None;
    }
    let title = t.get("name")?.as_str()?.to_string();
    let artists: Vec<&str> = t.get("artists")?.as_array()?.iter().filter_map(|a| a.get("name")?.as_str()).collect();
    if artists.is_empty() {
        return None;
    }
    let album = t.get("album").or(album_ctx);
    Some(ResolvedTrack {
        title,
        artist: artists.join(", "),
        album: album.and_then(|a| a.get("name")).and_then(|x| x.as_str()).map(String::from),
        album_artist: album
            .and_then(|a| a.get("artists"))
            .and_then(|a| a.as_array())
            .and_then(|a| a.first())
            .and_then(|a| a.get("name"))
            .and_then(|x| x.as_str())
            .map(String::from),
        year: year_of(album.and_then(|a| a.get("release_date")).and_then(|x| x.as_str())),
        track_no: t.get("track_number").and_then(|x| x.as_u64()).map(|n| n as u32),
        genre: None,
        duration_ms: t.get("duration_ms").and_then(|x| x.as_u64()),
        isrc: t.pointer("/external_ids/isrc").and_then(|x| x.as_str()).map(String::from),
        cover_url: best_image(album.and_then(|a| a.get("images"))),
        origin: "spotify".into(),
        audio_url: None,
        existing_track_id: None,
    })
}

async fn api_resolve(ctx: &Ctx, kind: Kind, id: &str) -> AppResult<ResolvedInput> {
    match kind {
        Kind::Track => {
            let v = api_get(ctx, &format!("https://api.spotify.com/v1/tracks/{id}"), &[]).await?;
            let t = api_track(&v, None).ok_or_else(|| AppError::Other("unreadable Spotify track".into()))?;
            Ok(ResolvedInput { kind: "track".into(), title: t.title.clone(), cover_url: t.cover_url.clone(), items: vec![t] })
        }
        Kind::Album => {
            let v = api_get(ctx, &format!("https://api.spotify.com/v1/albums/{id}"), &[]).await?;
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let mut raw: Vec<Value> = v.pointer("/tracks/items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut next = v.pointer("/tracks/next").and_then(|x| x.as_str()).map(String::from);
            while let Some(n) = next {
                let p = api_get(ctx, &n, &[]).await?;
                raw.extend(p.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default());
                next = p.get("next").and_then(|x| x.as_str()).map(String::from);
            }
            let mut items: Vec<ResolvedTrack> = raw.iter().filter_map(|t| api_track(t, Some(&v))).collect();
            // album track objects lack ISRC: fetch full tracks in batches of 50
            let ids: Vec<&str> = raw.iter().filter_map(|t| t.get("id").and_then(|x| x.as_str())).collect();
            let mut isrcs: std::collections::HashMap<String, String> = Default::default();
            for chunk in ids.chunks(50) {
                if let Ok(p) = api_get(ctx, "https://api.spotify.com/v1/tracks", &[("ids", &chunk.join(","))]).await {
                    for t in p.get("tracks").and_then(|x| x.as_array()).into_iter().flatten() {
                        if let (Some(id), Some(i)) = (t.get("id").and_then(|x| x.as_str()), t.pointer("/external_ids/isrc").and_then(|x| x.as_str())) {
                            isrcs.insert(id.to_string(), i.to_string());
                        }
                    }
                }
            }
            for (it, rt) in items.iter_mut().zip(raw.iter().filter(|t| t.get("artists").is_some())) {
                if it.isrc.is_none() {
                    it.isrc = rt.get("id").and_then(|x| x.as_str()).and_then(|i| isrcs.get(i)).cloned();
                }
            }
            Ok(ResolvedInput { kind: "album".into(), title: name, cover_url: best_image(v.get("images")), items })
        }
        Kind::Playlist => {
            let meta = api_get(ctx, &format!("https://api.spotify.com/v1/playlists/{id}"), &[("fields", "name,images")]).await?;
            let mut items = Vec::new();
            let mut url = format!("https://api.spotify.com/v1/playlists/{id}/tracks?limit=100");
            for _ in 0..100 {
                let p = api_get(ctx, &url, &[]).await?;
                for it in p.get("items").and_then(|x| x.as_array()).into_iter().flatten() {
                    if let Some(t) = it.get("track").filter(|t| !t.is_null()) {
                        if let Some(r) = api_track(t, None) {
                            items.push(r);
                        }
                    }
                }
                match p.get("next").and_then(|x| x.as_str()) {
                    Some(n) => url = n.to_string(),
                    None => break,
                }
            }
            Ok(ResolvedInput {
                kind: "playlist".into(),
                title: meta.get("name").and_then(|x| x.as_str()).unwrap_or("Playlist").to_string(),
                cover_url: best_image(meta.get("images")),
                items,
            })
        }
    }
}

// ───────────────────────── Embed scrape ─────────────────────────

fn clean_ws(s: &str) -> String {
    s.replace('\u{a0}', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn embed_cover(entity: &Value) -> Option<String> {
    let imgs = entity.pointer("/visualIdentity/image").and_then(|x| x.as_array());
    let from_vi = imgs.and_then(|a| {
        a.iter()
            .max_by_key(|i| i.get("maxWidth").and_then(|w| w.as_u64()).unwrap_or(0))
            .and_then(|i| i.get("url"))
            .and_then(|u| u.as_str())
            .map(String::from)
    });
    from_vi.or_else(|| {
        entity
            .pointer("/coverArt/sources")
            .and_then(|s| s.as_array())
            .and_then(|a| a.last())
            .and_then(|i| i.get("url"))
            .and_then(|u| u.as_str())
            .map(String::from)
    })
}

pub fn parse_embed(html: &str, kind: Kind) -> AppResult<ResolvedInput> {
    let m = NEXT_DATA.captures(html).ok_or_else(|| AppError::Other("Spotify embed page had no data".into()))?;
    let data: Value = serde_json::from_str(m.get(1).map(|x| x.as_str()).unwrap_or("{}"))?;
    let e = data
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| AppError::Other("Spotify embed: unexpected page structure".into()))?;
    let cover = embed_cover(e);
    let name = e.get("name").or_else(|| e.get("title")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    match kind {
        Kind::Track => {
            let artists: Vec<&str> = e
                .get("artists")
                .and_then(|a| a.as_array())
                .map(|a| a.iter().filter_map(|x| x.get("name")?.as_str()).collect())
                .unwrap_or_default();
            let artist = if artists.is_empty() {
                clean_ws(e.get("subtitle").and_then(|x| x.as_str()).unwrap_or(""))
            } else {
                artists.join(", ")
            };
            let t = ResolvedTrack {
                title: clean_ws(&name),
                artist,
                year: year_of(e.pointer("/releaseDate/isoString").and_then(|x| x.as_str())),
                duration_ms: e.get("duration").and_then(|x| x.as_u64()).filter(|d| *d > 0),
                cover_url: cover.clone(),
                origin: "spotify".into(),
                ..Default::default()
            };
            Ok(ResolvedInput { kind: "track".into(), title: t.title.clone(), cover_url: cover, items: vec![t] })
        }
        Kind::Album | Kind::Playlist => {
            let list = e.get("trackList").and_then(|x| x.as_array()).ok_or_else(|| AppError::Other("Spotify embed: no track list".into()))?;
            let is_album = kind == Kind::Album;
            let album_artist = clean_ws(e.get("subtitle").and_then(|x| x.as_str()).unwrap_or(""));
            let year = year_of(e.pointer("/releaseDate/isoString").and_then(|x| x.as_str()));
            let items = list
                .iter()
                .enumerate()
                .filter(|(_, t)| t.get("entityType").and_then(|x| x.as_str()).map(|x| x == "track").unwrap_or(true))
                .filter_map(|(i, t)| {
                    let title = clean_ws(t.get("title")?.as_str()?);
                    let artist = clean_ws(t.get("subtitle").and_then(|x| x.as_str()).unwrap_or(""));
                    Some(ResolvedTrack {
                        title,
                        artist,
                        album: if is_album { Some(clean_ws(&name)) } else { None },
                        album_artist: if is_album { Some(album_artist.clone()) } else { None },
                        year: if is_album { year } else { None },
                        track_no: if is_album { Some(i as u32 + 1) } else { None },
                        duration_ms: t.get("duration").and_then(|x| x.as_u64()).filter(|d| *d > 0),
                        cover_url: if is_album { cover.clone() } else { None },
                        origin: "spotify".into(),
                        ..Default::default()
                    })
                })
                .collect();
            Ok(ResolvedInput {
                kind: if is_album { "album" } else { "playlist" }.into(),
                title: clean_ws(&name),
                cover_url: cover,
                items,
            })
        }
    }
}

async fn embed_resolve(ctx: &Ctx, kind: Kind, id: &str) -> AppResult<ResolvedInput> {
    let url = format!("https://open.spotify.com/embed/{}/{id}", kind.as_str());
    let html = String::from_utf8_lossy(&crate::download::read_limited(ctx.http.get(&url).send().await?.error_for_status()?, 8 * 1024 * 1024).await?).into_owned();
    parse_embed(&html, kind)
}

/// Resolve a Spotify URL: Web API when keys are set, embed scrape otherwise or on API failure.
pub async fn resolve(ctx: &Ctx, input: &str) -> AppResult<ResolvedInput> {
    let (kind, id) = parse_url(input).ok_or_else(|| AppError::Invalid("not a Spotify track/album/playlist link".into()))?;
    if has_keys(ctx) {
        match api_resolve(ctx, kind, &id).await {
            Ok(r) if !r.items.is_empty() => return Ok(r),
            Ok(_) => log::warn!("Spotify API returned no items, trying embed"),
            Err(e) => log::warn!("Spotify API failed ({e}), trying embed"),
        }
    }
    embed_resolve(ctx, kind, &id).await
}

/// Search tracks through the Web API (requires keys).
pub async fn search(ctx: &Ctx, query: &str, limit: u32) -> AppResult<Vec<SearchResult>> {
    let lim = limit.min(50).to_string();
    let v = api_get(ctx, "https://api.spotify.com/v1/search", &[("q", query), ("type", "track"), ("limit", &lim)]).await?;
    let mut out = Vec::new();
    for t in v.pointer("/tracks/items").and_then(|x| x.as_array()).into_iter().flatten() {
        if let Some(r) = api_track(t, None) {
            let url = t.pointer("/external_urls/spotify").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if url.is_empty() {
                continue;
            }
            out.push(SearchResult {
                source: SearchSource::Spotify,
                url,
                title: r.title,
                artist: r.artist,
                album: r.album,
                duration_ms: r.duration_ms,
                thumbnail_url: r.cover_url,
                view_count: t.get("popularity").and_then(|x| x.as_u64()),
                isrc: r.isrc,
            });
        }
    }
    Ok(out)
}
