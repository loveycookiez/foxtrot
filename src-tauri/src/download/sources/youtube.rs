//! YouTube / YouTube Music (and generic yt-dlp URLs) resolve + manual search.
use serde_json::Value;

use super::{Ctx, SearchResult};
use crate::download::matcher::watch_url;
use crate::download::metadata::{clean_video_title, split_artists};
use crate::download::ytdlp::{self, jstr, parse_entries, parse_entry, Entry};
use crate::error::{AppError, AppResult};
use crate::models::{ResolvedInput, ResolvedTrack, SearchSource};

fn is_unavailable(title: &str) -> bool {
    matches!(title, "[Private video]" | "[Deleted video]" | "[Unavailable]") || title.starts_with("[Private") || title.starts_with("[Deleted")
}

/// Build a ResolvedTrack from a yt-dlp info/entry JSON.
pub fn track_from_info(v: &Value, origin: &str) -> Option<ResolvedTrack> {
    let e = parse_entry(v)?;
    if is_unavailable(&e.title) {
        return None;
    }
    // YT Music "Topic" uploads carry real music metadata.
    let music_track = jstr(v, "track");
    let music_artist = jstr(v, "artist").or_else(|| {
        v.get("artists")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))
            .filter(|s| !s.is_empty())
    });
    let (artist, title) = match (&music_track, &music_artist) {
        (Some(t), Some(a)) => (a.clone(), t.clone()),
        _ => clean_video_title(&e.title, &e.channel),
    };
    let artist = if artist.is_empty() { clean_channel_or(&e.channel) } else { artist };
    let url = if origin == "youtube" { watch_url(&e) } else { e.url.clone() };
    Some(ResolvedTrack {
        title,
        artist,
        album: jstr(v, "album"),
        album_artist: None,
        year: v.get("release_year").and_then(|y| y.as_i64()).map(|y| y as i32),
        track_no: v.get("track_number").and_then(|y| y.as_u64()).map(|y| y as u32),
        genre: None,
        duration_ms: e.duration_ms,
        isrc: None,
        cover_url: e.thumbnail.clone(),
        origin: origin.into(),
        audio_url: Some(url),
        existing_track_id: None,
    })
}

fn clean_channel_or(ch: &str) -> String {
    crate::download::metadata::clean_channel(ch)
}

/// True when the URL points at a playlist/album/channel rather than one video.
fn wants_single(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return true };
    let host = u.host_str().unwrap_or("");
    let has_v = u.query_pairs().any(|(k, _)| k == "v") || host.contains("youtu.be");
    has_v
}

/// Resolve any yt-dlp-supported URL (YouTube video/playlist, music.youtube.com, SoundCloud, ...).
pub async fn resolve(ctx: &Ctx, input: &str, origin: &str) -> AppResult<ResolvedInput> {
    let single = wants_single(input);
    let mut args: Vec<&str> = vec!["-J", "--flat-playlist"];
    if single {
        args.push("--no-playlist");
    }
    args.push("--");
    args.push(input);
    let v = ytdlp::run_json(ctx, &args, 120).await?;
    let is_playlist = v.get("entries").is_some();
    if is_playlist {
        let title = jstr(&v, "title").unwrap_or_else(|| "Playlist".into());
        let items: Vec<ResolvedTrack> = v
            .get("entries")
            .and_then(|e| e.as_array())
            .map(|a| a.iter().filter_map(|e| track_from_info(e, origin)).collect())
            .unwrap_or_default();
        if items.is_empty() {
            return Err(AppError::NotFound("no playable tracks found at that link".into()));
        }
        let cover = jstr(&v, "thumbnail")
            .or_else(|| v.get("thumbnails").and_then(|t| t.as_array()).and_then(|t| t.last()).and_then(|t| jstr(t, "url")))
            .or_else(|| items.iter().find_map(|i| i.cover_url.clone()));
        let kind = if input.contains("/browse/") || input.contains("playlist?list=OLAK") { "album" } else { "playlist" };
        return Ok(ResolvedInput { kind: kind.into(), title, cover_url: cover, items });
    }
    let t = track_from_info(&v, origin).ok_or_else(|| AppError::NotFound("could not read that video".into()))?;
    Ok(ResolvedInput { kind: "track".into(), title: t.title.clone(), cover_url: t.cover_url.clone(), items: vec![t] })
}

fn entry_to_result(e: Entry, source: SearchSource) -> SearchResult {
    let url = if matches!(source, SearchSource::Youtube | SearchSource::YoutubeMusic) { watch_url(&e) } else { e.url.clone() };
    SearchResult {
        source,
        url,
        title: e.title,
        artist: e.channel,
        album: None,
        duration_ms: e.duration_ms,
        thumbnail_url: e.thumbnail,
        view_count: e.view_count,
        isrc: None,
    }
}

pub async fn search(ctx: &Ctx, query: &str, source: SearchSource, limit: u32) -> AppResult<Vec<SearchResult>> {
    let target = match source {
        SearchSource::Youtube => format!("ytsearch{limit}:{query}"),
        SearchSource::YoutubeMusic => ytdlp::ytm_search_url(query),
        SearchSource::Soundcloud => format!("scsearch{limit}:{query}"),
        SearchSource::Spotify => return Ok(vec![]),
    };
    let v = ytdlp::flat(ctx, &target, 60).await?;
    let mut out: Vec<SearchResult> = parse_entries(&v).into_iter().map(|e| entry_to_result(e, source)).collect();
    out.truncate(limit as usize);
    // Prefer the first artist as display for topic channels
    for r in &mut out {
        if r.artist.ends_with("- Topic") {
            r.artist = split_artists(&crate::download::metadata::clean_channel(&r.artist)).join(", ");
        }
    }
    Ok(out)
}
