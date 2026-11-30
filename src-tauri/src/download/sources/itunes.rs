//! iTunes Search API: metadata/cover fallback.
use serde_json::Value;

use super::{verify_match, Ctx};
use crate::error::AppResult;
use crate::models::ResolvedTrack;

#[derive(Debug, Clone)]
pub struct ItTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub track_no: Option<u32>,
    pub duration_ms: Option<u64>,
}

pub fn big_cover(url: &str) -> String {
    // .../100x100bb.jpg -> 1000x1000bb.jpg
    let re = regex::Regex::new(r"/\d+x\d+(bb|-\d+)?\.(jpg|png)$").ok();
    match re {
        Some(re) if re.is_match(url) => re.replace(url, "/1000x1000bb.$2").to_string(),
        _ => url.to_string(),
    }
}

pub async fn search(ctx: &Ctx, term: &str, limit: u32) -> AppResult<Vec<ItTrack>> {
    let lim = limit.to_string();
    let v: Value = ctx
        .http
        .get("https://itunes.apple.com/search")
        .query(&[("term", term), ("entity", "song"), ("limit", lim.as_str())])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut out = Vec::new();
    if let Some(a) = v.get("results").and_then(|r| r.as_array()) {
        for r in a {
            let (Some(title), Some(artist)) = (
                r.get("trackName").and_then(|x| x.as_str()),
                r.get("artistName").and_then(|x| x.as_str()),
            ) else {
                continue;
            };
            out.push(ItTrack {
                title: title.into(),
                artist: artist.into(),
                album: r.get("collectionName").and_then(|x| x.as_str()).map(String::from),
                cover: r.get("artworkUrl100").and_then(|x| x.as_str()).map(big_cover),
                year: r.get("releaseDate").and_then(|x| x.as_str()).and_then(|d| d.get(0..4)).and_then(|y| y.parse().ok()),
                genre: r.get("primaryGenreName").and_then(|x| x.as_str()).map(String::from),
                track_no: r.get("trackNumber").and_then(|x| x.as_u64()).map(|n| n as u32),
                duration_ms: r.get("trackTimeMillis").and_then(|x| x.as_u64()),
            });
        }
    }
    Ok(out)
}

pub async fn enrich(ctx: &Ctx, t: &mut ResolvedTrack, replace_cover: bool) {
    if t.title.is_empty() {
        return;
    }
    let main = super::super::metadata::split_artists(&t.artist).into_iter().next().unwrap_or_default();
    let term = format!("{} {}", main, super::super::metadata::strip_noise(&t.title));
    let Ok(cands) = search(ctx, term.trim(), 5).await else { return };
    let Some(c) = cands
        .into_iter()
        .find(|c| verify_match(&t.title, &t.artist, t.duration_ms, &c.title, &c.artist, c.duration_ms))
    else {
        return;
    };
    if t.album.is_none() {
        t.album = c.album;
    }
    if t.year.is_none() {
        t.year = c.year;
    }
    if t.genre.is_none() {
        t.genre = c.genre;
    }
    if t.track_no.is_none() {
        t.track_no = c.track_no;
    }
    if c.cover.is_some() && (t.cover_url.is_none() || replace_cover) {
        t.cover_url = c.cover;
    }
}
