//! Source resolvers: input detection, resolve, manual search, shared helpers.
pub mod deezer;
pub mod itunes;
pub mod soundcloud;
pub mod spotify;
pub mod youtube;

use futures_util::stream::{self, StreamExt};

use super::matcher::title_similarity;
use super::metadata::{clean_video_title, norm, norm_title, split_artists, strip_noise};
use super::Ctx;
use crate::error::{AppError, AppResult};
use crate::models::{ResolvedInput, ResolvedTrack, SearchResult, SearchSource};

/// Is `cand` the same recording as the wanted title/artist (used to accept enrichment metadata)?
pub fn verify_match(
    title: &str,
    artist: &str,
    dur_ms: Option<u64>,
    c_title: &str,
    c_artist: &str,
    c_dur_ms: Option<u64>,
) -> bool {
    let a = norm_title(&strip_noise(title));
    let b = norm_title(&strip_noise(c_title));
    if title_similarity(&a, &b) < 0.8 {
        return false;
    }
    let wanted = split_artists(artist).into_iter().next().map(|s| norm(&s)).unwrap_or_default();
    if !wanted.is_empty() {
        let cand_all: Vec<String> = split_artists(c_artist).iter().map(|s| norm(s)).collect();
        let cand_joined = norm(c_artist);
        let ok = cand_all.iter().any(|c| {
            c == &wanted || c.contains(&wanted) || wanted.contains(c.as_str()) || strsim::jaro_winkler(c, &wanted) > 0.92
        }) || cand_joined.contains(&wanted);
        if !ok {
            return false;
        }
    }
    if let (Some(x), Some(y)) = (dur_ms, c_dur_ms) {
        if (x as i64 - y as i64).abs() > 6000 {
            return false;
        }
    }
    true
}

fn host_of(input: &str) -> Option<String> {
    url::Url::parse(input).ok().and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
}

/// Mark duplicates already in the library.
pub fn mark_duplicates(ctx: &Ctx, items: &mut [ResolvedTrack]) {
    for t in items.iter_mut() {
        t.existing_track_id =
            crate::library::tracks::find_duplicate(&ctx.db, &t.title, &t.artist, t.isrc.as_deref()).ok().flatten();
    }
}

/// Resolve any input to normalized metadata. Does not download.
pub async fn resolve(ctx: &Ctx, input: &str) -> AppResult<ResolvedInput> {
    let input = input.trim();
    if input.is_empty() {
        return Err(AppError::Invalid("nothing to resolve".into()));
    }
    let mut result = if spotify::parse_url(input).is_some() {
        spotify::resolve(ctx, input).await?
    } else if let Some(host) = host_of(input).filter(|_| input.starts_with("http")) {
        // yt-dlp based sources need the tools
        if host.contains("deezer.com") {
            resolve_deezer_url(ctx, input).await?
        } else {
            super::tools::ensure(ctx).await?;
            if host.contains("soundcloud.com") {
                soundcloud::resolve(ctx, input).await?
            } else if host.contains("youtube.com") || host.contains("youtu.be") {
                youtube::resolve(ctx, input, "youtube").await?
            } else {
                youtube::resolve(ctx, input, "youtube").await?
            }
        }
    } else {
        resolve_query(ctx, input).await?
    };

    // Enrich small result sets right away; large playlists are enriched per job.
    if result.items.len() <= 30 && result.kind != "search" {
        let enriched: Vec<ResolvedTrack> = stream::iter(std::mem::take(&mut result.items))
            .map(|mut t| async move {
                deezer::enrich(ctx, &mut t).await;
                t
            })
            .buffered(4)
            .collect()
            .await;
        result.items = enriched;
    }
    mark_duplicates(ctx, &mut result.items);
    if result.cover_url.is_none() {
        result.cover_url = result.items.iter().find_map(|i| i.cover_url.clone());
    }
    Ok(result)
}

async fn resolve_deezer_url(ctx: &Ctx, input: &str) -> AppResult<ResolvedInput> {
    let re = regex::Regex::new(r"deezer\.com/(?:[a-z]{2}/)?(track|album|playlist)/(\d+)").unwrap();
    let c = re.captures(input).ok_or_else(|| AppError::Invalid("unsupported Deezer link".into()))?;
    let (kind, id) = (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str());
    if kind == "track" {
        let mut t = deezer::track(ctx, id.parse().unwrap_or(0)).await?;
        if t.album_id.is_some() && t.isrc.is_none() {
            t.isrc = None;
        }
        let r = t.to_resolved("deezer");
        return Ok(ResolvedInput { kind: "track".into(), title: r.title.clone(), cover_url: r.cover_url.clone(), items: vec![r] });
    }
    let (name, cover, tracks) = deezer::collection(ctx, kind, id).await?;
    Ok(ResolvedInput {
        kind: kind.into(),
        title: name,
        cover_url: cover,
        items: tracks.iter().map(|t| t.to_resolved("deezer")).collect(),
    })
}

/// Free text such as "artist - title": Deezer search (iTunes fallback).
async fn resolve_query(ctx: &Ctx, input: &str) -> AppResult<ResolvedInput> {
    let mut items: Vec<ResolvedTrack> = Vec::new();
    let (artist_guess, title_guess) = {
        let (a, t) = clean_video_title(input, "");
        (a, t)
    };
    if !artist_guess.is_empty() && input.contains(" - ") {
        if let Ok(r) = deezer::search_fielded(ctx, &artist_guess, &title_guess, 6).await {
            items.extend(r.into_iter().map(|t| t.to_resolved("deezer")));
        }
    }
    if items.is_empty() {
        if let Ok(r) = deezer::search_raw(ctx, &input.replace(" - ", " "), 8).await {
            items.extend(r.into_iter().map(|t| t.to_resolved("deezer")));
        }
    }
    if items.is_empty() {
        if let Ok(r) = itunes::search(ctx, input, 6).await {
            items.extend(r.into_iter().map(|t| ResolvedTrack {
                title: t.title,
                artist: t.artist,
                album: t.album,
                year: t.year,
                genre: t.genre,
                track_no: t.track_no,
                duration_ms: t.duration_ms,
                cover_url: t.cover,
                origin: "query".into(),
                ..Default::default()
            }));
        }
    }
    if items.is_empty() {
        // Last resort: trust the text as given.
        items.push(ResolvedTrack {
            title: title_guess,
            artist: artist_guess,
            origin: "query".into(),
            ..Default::default()
        });
    }
    for i in &mut items {
        i.origin = "query".into();
    }
    let first_cover = items.iter().find_map(|i| i.cover_url.clone());
    Ok(ResolvedInput { kind: "search".into(), title: input.to_string(), cover_url: first_cover, items })
}

/// Manual search for the UI.
pub async fn search(ctx: &Ctx, query: &str, source: SearchSource, limit: u32) -> AppResult<Vec<SearchResult>> {
    let limit = limit.clamp(1, 30);
    match source {
        SearchSource::Spotify => {
            if spotify::has_keys(ctx) {
                match spotify::search(ctx, query, limit).await {
                    Ok(r) if !r.is_empty() => return Ok(r),
                    Ok(_) => {}
                    Err(e) => log::warn!("Spotify search failed, using Deezer: {e}"),
                }
            }
            // Substitute: Deezer catalogue (result urls are Deezer track links, resolvable by `download_resolve`).
            let r = deezer::search_raw(ctx, query, limit).await?;
            Ok(r.into_iter()
                .map(|t| SearchResult {
                    source: SearchSource::Spotify,
                    url: format!("https://www.deezer.com/track/{}", t.id),
                    title: t.title,
                    artist: t.artist,
                    album: t.album,
                    duration_ms: t.duration_ms,
                    thumbnail_url: t.cover,
                    view_count: None,
                    isrc: t.isrc,
                })
                .collect())
        }
        _ => {
            super::tools::ensure(ctx).await?;
            youtube::search(ctx, query, source, limit).await
        }
    }
}
