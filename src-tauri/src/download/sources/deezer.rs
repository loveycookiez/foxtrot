//! Deezer public API: text search (resolve fallback), ISRC lookup, metadata enrichment.
use serde_json::Value;

use super::{verify_match, Ctx};
use crate::error::{AppError, AppResult};
use crate::models::ResolvedTrack;

#[derive(Debug, Clone, Default)]
pub struct DzTrack {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_id: Option<u64>,
    pub cover: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
}

impl DzTrack {
    pub fn to_resolved(&self, origin: &str) -> ResolvedTrack {
        ResolvedTrack {
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            album_artist: None,
            year: self.year,
            track_no: self.track_no,
            genre: None,
            duration_ms: self.duration_ms,
            isrc: self.isrc.clone(),
            cover_url: self.cover.clone(),
            origin: origin.into(),
            audio_url: None,
            existing_track_id: None,
        }
    }
}

fn parse_track(v: &Value) -> Option<DzTrack> {
    let id = v.get("id")?.as_u64()?;
    let title = v.get("title").and_then(|x| x.as_str())?.to_string();
    let artist = v.pointer("/artist/name").and_then(|x| x.as_str())?.to_string();
    let album = v.pointer("/album/title").and_then(|x| x.as_str()).map(String::from);
    let cover = v
        .pointer("/album/cover_xl")
        .and_then(|x| x.as_str())
        .or_else(|| v.pointer("/album/cover_big").and_then(|x| x.as_str()))
        .filter(|s| !s.is_empty() && !s.contains("/images/cover//"))
        .map(String::from);
    let year = v
        .get("release_date")
        .and_then(|x| x.as_str())
        .or_else(|| v.pointer("/album/release_date").and_then(|x| x.as_str()))
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok())
        .filter(|y| *y > 1000);
    Some(DzTrack {
        id,
        title,
        artist,
        album,
        album_id: v.pointer("/album/id").and_then(|x| x.as_u64()),
        cover,
        duration_ms: v.get("duration").and_then(|d| d.as_u64()).filter(|d| *d > 0).map(|d| d * 1000),
        isrc: v.get("isrc").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from),
        year,
        track_no: v.get("track_position").and_then(|x| x.as_u64()).filter(|n| *n > 0).map(|n| n as u32),
    })
}

async fn get_json(ctx: &Ctx, url: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    let v: Value = ctx.http.get(url).query(query).send().await?.error_for_status()?.json().await?;
    if let Some(e) = v.get("error") {
        return Err(AppError::Other(format!("deezer: {e}")));
    }
    Ok(v)
}

pub async fn search_raw(ctx: &Ctx, q: &str, limit: u32) -> AppResult<Vec<DzTrack>> {
    let lim = limit.to_string();
    let v = get_json(ctx, "https://api.deezer.com/search", &[("q", q), ("limit", &lim)]).await?;
    Ok(v.get("data").and_then(|d| d.as_array()).map(|a| a.iter().filter_map(parse_track).collect()).unwrap_or_default())
}

pub async fn search_fielded(ctx: &Ctx, artist: &str, title: &str, limit: u32) -> AppResult<Vec<DzTrack>> {
    let a = artist.replace('"', "");
    let t = title.replace('"', "");
    search_raw(ctx, &format!("artist:\"{a}\" track:\"{t}\""), limit).await
}

pub async fn track(ctx: &Ctx, id: u64) -> AppResult<DzTrack> {
    let v = get_json(ctx, &format!("https://api.deezer.com/track/{id}"), &[]).await?;
    parse_track(&v).ok_or_else(|| AppError::NotFound(format!("deezer track {id}")))
}

pub async fn by_isrc(ctx: &Ctx, isrc: &str) -> Option<DzTrack> {
    let v = get_json(ctx, &format!("https://api.deezer.com/track/isrc:{isrc}"), &[]).await.ok()?;
    parse_track(&v)
}

async fn album_genre(ctx: &Ctx, album_id: u64) -> Option<String> {
    let v = get_json(ctx, &format!("https://api.deezer.com/album/{album_id}"), &[]).await.ok()?;
    v.pointer("/genres/data/0/name").and_then(|x| x.as_str()).map(String::from)
}

/// Album / playlist track listing (for Deezer URLs and album resolve).
pub async fn collection(ctx: &Ctx, kind: &str, id: &str) -> AppResult<(String, Option<String>, Vec<DzTrack>)> {
    let meta = get_json(ctx, &format!("https://api.deezer.com/{kind}/{id}"), &[]).await?;
    let name = meta.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let cover = meta
        .get("cover_xl")
        .or_else(|| meta.get("picture_xl"))
        .and_then(|x| x.as_str())
        .map(String::from);
    let album_title = if kind == "album" { Some(name.clone()) } else { None };
    let year = meta
        .get("release_date")
        .and_then(|x| x.as_str())
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok());
    let mut out = Vec::new();
    let mut url = format!("https://api.deezer.com/{kind}/{id}/tracks?limit=100");
    for _ in 0..30 {
        let v = get_json(ctx, &url, &[]).await?;
        if let Some(a) = v.get("data").and_then(|d| d.as_array()) {
            for it in a {
                if let Some(mut t) = parse_track(it) {
                    if kind == "album" {
                        if t.album.is_none() {
                            t.album = album_title.clone();
                        }
                        if t.cover.is_none() {
                            t.cover = cover.clone();
                        }
                        if t.year.is_none() {
                            t.year = year;
                        }
                    }
                    out.push(t);
                }
            }
        }
        match v.get("next").and_then(|n| n.as_str()) {
            Some(n) => url = n.to_string(),
            None => break,
        }
    }
    Ok((name, cover, out))
}

fn needs_enrichment(t: &ResolvedTrack) -> bool {
    t.isrc.is_none() || t.album.is_none() || t.cover_url.is_none() || t.year.is_none() || t.genre.is_none()
}

/// Fill missing isrc/album/cover/year/genre/track_no from Deezer (verified match only), then iTunes.
/// For youtube/soundcloud-origin tracks the cover is replaced by the (square, high-res) album art.
pub async fn enrich(ctx: &Ctx, t: &mut ResolvedTrack) {
    if !needs_enrichment(t) && !matches!(t.origin.as_str(), "youtube" | "soundcloud") {
        return;
    }
    let replace_cover = matches!(t.origin.as_str(), "youtube" | "soundcloud");
    let mut found: Option<DzTrack> = None;
    if let Some(isrc) = t.isrc.clone() {
        found = by_isrc(ctx, &isrc).await;
    }
    if found.is_none() && !t.artist.is_empty() && !t.title.is_empty() {
        let main = super::super::metadata::split_artists(&t.artist).into_iter().next().unwrap_or_default();
        let title = super::super::metadata::strip_noise(&t.title);
        let cands = search_fielded(ctx, &main, &title, 5).await.unwrap_or_default();
        found = cands
            .into_iter()
            .find(|c| verify_match(&t.title, &t.artist, t.duration_ms, &c.title, &c.artist, c.duration_ms));
        if found.is_none() {
            // looser free-text query
            let cands = search_raw(ctx, &format!("{} {}", main, title), 5).await.unwrap_or_default();
            found = cands
                .into_iter()
                .find(|c| verify_match(&t.title, &t.artist, t.duration_ms, &c.title, &c.artist, c.duration_ms));
        }
    }
    if let Some(mut d) = found {
        // full track object carries isrc/release_date/track_position
        if d.isrc.is_none() || d.year.is_none() {
            if let Ok(full) = track(ctx, d.id).await {
                d.isrc = d.isrc.or(full.isrc);
                d.year = d.year.or(full.year);
                d.track_no = d.track_no.or(full.track_no);
                d.cover = d.cover.or(full.cover);
            }
        }
        if t.isrc.is_none() {
            t.isrc = d.isrc.clone();
        }
        if t.album.is_none() {
            t.album = d.album.clone();
        }
        if t.year.is_none() {
            t.year = d.year;
        }
        if t.track_no.is_none() {
            t.track_no = d.track_no;
        }
        if t.duration_ms.is_none() {
            t.duration_ms = d.duration_ms;
        }
        if d.cover.is_some() && (t.cover_url.is_none() || replace_cover) {
            t.cover_url = d.cover.clone();
        }
        if t.genre.is_none() {
            if let Some(aid) = d.album_id {
                t.genre = album_genre(ctx, aid).await;
            }
        }
    }
    if t.album.is_none() || t.cover_url.is_none() || t.year.is_none() {
        super::itunes::enrich(ctx, t, replace_cover && t.cover_url.is_some()).await;
    }
}
