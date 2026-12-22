//! Official YouTube Data API v3 access (read-only) and JSON parsing into plain structs.
use std::sync::LazyLock;
use std::time::Duration;

use serde_json::Value;

use super::parse;
use super::token;
use super::Ctx;
use crate::error::AppError;
use crate::models::YtVideo;

const BASE: &str = "https://www.googleapis.com/youtube/v3";

#[derive(Debug, Clone, PartialEq)]
pub enum ApiErr {
    Quota,
    Offline,
    /// Not signed in, or the sign-in is no longer valid.
    Auth,
    NotFound,
    Other(String),
}

impl From<ApiErr> for AppError {
    fn from(e: ApiErr) -> Self {
        AppError::Other(match e {
            ApiErr::Quota => "YouTube's daily limit for this app is used up. Try again tomorrow.".into(),
            ApiErr::Offline => "Can't reach YouTube. Check your internet connection.".into(),
            ApiErr::Auth => "YouTube sign-in expired. Sign in again.".into(),
            ApiErr::NotFound => "YouTube could not find that.".into(),
            ApiErr::Other(s) => s,
        })
    }
}

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("Foxtrot (local music player)")
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_default()
});

pub fn client() -> &'static reqwest::Client {
    &CLIENT
}

pub fn map_req(e: reqwest::Error) -> ApiErr {
    if e.is_decode() || e.is_builder() {
        ApiErr::Other(e.to_string())
    } else {
        ApiErr::Offline
    }
}

/// The Google project behind the client ID has not enabled the API.
const API_OFF: &str = "The YouTube API is switched off for your Google project. In the Google Cloud Console, enable \"YouTube Data API v3\", wait a few minutes, then try again.";

fn error_reason(body: &Value) -> (String, String) {
    let reason = body["error"]["errors"][0]["reason"].as_str().unwrap_or("").to_string();
    let msg = body["error"]["message"].as_str().unwrap_or("").to_string();
    (reason, msg)
}

/// Maps an error response (status + body) to an `ApiErr`.
pub fn classify(status: u16, body: &Value) -> ApiErr {
    let (reason, msg) = error_reason(body);
    match status {
        401 => ApiErr::Auth,
        // The user did not tick the YouTube checkbox on Google's consent screen.
        403 if reason == "insufficientPermissions" => ApiErr::Auth,
        403 if reason == "accessNotConfigured" || msg.contains("it is disabled") => ApiErr::Other(API_OFF.into()),
        403 if matches!(reason.as_str(), "quotaExceeded" | "dailyLimitExceeded" | "rateLimitExceeded" | "userRateLimitExceeded") => ApiErr::Quota,
        404 => ApiErr::NotFound,
        429 => ApiErr::Quota,
        s => {
            if msg.is_empty() {
                ApiErr::Other(format!("YouTube returned an error (HTTP {s})."))
            } else {
                ApiErr::Other(format!("YouTube returned an error (HTTP {s}): {msg}"))
            }
        }
    }
}

/// GET `<base>/<path>` with bearer auth; refreshes the access token once on a 401.
pub async fn get(ctx: &Ctx, path: &str, params: &[(&str, &str)]) -> Result<Value, ApiErr> {
    let url = format!("{BASE}/{path}");
    for attempt in 0..2 {
        let token = token::access_token(ctx).await?;
        let resp = client().get(&url).bearer_auth(&token).query(params).send().await.map_err(map_req)?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(body);
        }
        let err = classify(status.as_u16(), &body);
        if err == ApiErr::Auth && attempt == 0 {
            token::invalidate_access();
            continue;
        }
        return Err(err);
    }
    Err(ApiErr::Auth)
}

/// Raw video facts before the music filter and title parsing.
#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub id: String,
    pub title: String,
    pub channel_id: String,
    pub channel_title: String,
    pub published_at: Option<String>,
    pub thumbnail: Option<String>,
    pub category: Option<String>,
    pub duration_ms: Option<u64>,
}

impl Raw {
    pub fn is_music(&self) -> bool {
        parse::is_music(self.category.as_deref(), &self.channel_title)
    }

    pub fn into_video(self) -> YtVideo {
        let (artist, track_title) = parse::parse_title(&self.title, &self.channel_title);
        YtVideo {
            url: format!("https://www.youtube.com/watch?v={}", self.id),
            id: self.id,
            title: self.title,
            channel_id: self.channel_id,
            channel_title: self.channel_title,
            published_at: self.published_at,
            duration_ms: self.duration_ms.filter(|d| *d > 0),
            thumbnail: self.thumbnail,
            artist,
            track_title,
        }
    }
}

pub fn thumb(snippet: &Value) -> Option<String> {
    let t = &snippet["thumbnails"];
    ["medium", "high", "default", "standard"].iter().find_map(|k| t[*k]["url"].as_str().map(str::to_string))
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn next_page(body: &Value) -> Option<String> {
    body["nextPageToken"].as_str().map(str::to_string)
}

/// `playlistItems` response -> raw videos (private/deleted entries dropped) and the next page token.
pub fn parse_playlist_items(body: &Value) -> (Vec<Raw>, Option<String>) {
    let mut out = Vec::new();
    for it in body["items"].as_array().into_iter().flatten() {
        let sn = &it["snippet"];
        let id = s(&it["contentDetails"]["videoId"]);
        let id = if id.is_empty() { s(&sn["resourceId"]["videoId"]) } else { id };
        let title = s(&sn["title"]);
        if id.is_empty() || title == "Private video" || title == "Deleted video" {
            continue;
        }
        let channel_id = s(&sn["videoOwnerChannelId"]);
        let channel_title = s(&sn["videoOwnerChannelTitle"]);
        // Uploads playlists carry the channel in channelId/channelTitle instead.
        let (channel_id, channel_title) = if channel_id.is_empty() { (s(&sn["channelId"]), s(&sn["channelTitle"])) } else { (channel_id, channel_title) };
        let published = it["contentDetails"]["videoPublishedAt"].as_str().or_else(|| sn["publishedAt"].as_str()).map(str::to_string);
        out.push(Raw { id, title, channel_id, channel_title, published_at: published, thumbnail: thumb(sn), ..Raw::default() });
    }
    (out, next_page(body))
}

/// `videos` response -> raw videos with category and duration.
pub fn parse_videos(body: &Value) -> (Vec<Raw>, Option<String>) {
    let mut out = Vec::new();
    for it in body["items"].as_array().into_iter().flatten() {
        let sn = &it["snippet"];
        let id = s(&it["id"]);
        if id.is_empty() {
            continue;
        }
        out.push(Raw {
            id,
            title: s(&sn["title"]),
            channel_id: s(&sn["channelId"]),
            channel_title: s(&sn["channelTitle"]),
            published_at: sn["publishedAt"].as_str().map(str::to_string),
            thumbnail: thumb(sn),
            category: sn["categoryId"].as_str().map(str::to_string),
            duration_ms: it["contentDetails"]["duration"].as_str().and_then(parse::parse_iso_duration),
        });
    }
    (out, next_page(body))
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sub {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
}

pub fn parse_subscriptions(body: &Value) -> (Vec<Sub>, Option<String>) {
    let mut out = Vec::new();
    for it in body["items"].as_array().into_iter().flatten() {
        let sn = &it["snippet"];
        let id = s(&sn["resourceId"]["channelId"]);
        if id.is_empty() {
            continue;
        }
        out.push(Sub { id, title: s(&sn["title"]), thumbnail: thumb(sn) });
    }
    (out, next_page(body))
}

pub fn parse_playlists(body: &Value) -> Vec<crate::models::YtPlaylist> {
    body["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let id = s(&it["id"]);
            if id.is_empty() {
                return None;
            }
            Some(crate::models::YtPlaylist {
                id,
                title: s(&it["snippet"]["title"]),
                thumbnail: thumb(&it["snippet"]),
                item_count: it["contentDetails"]["itemCount"].as_u64().unwrap_or(0) as u32,
            })
        })
        .collect()
}

// ---- endpoint helpers (1 quota unit each) ----

pub async fn me(ctx: &Ctx) -> Result<Option<(String, Option<String>)>, ApiErr> {
    let body = get(ctx, "channels", &[("part", "snippet"), ("mine", "true")]).await?;
    Ok(parse_me(&body))
}

/// `channels?mine=true` -> the channel's name and avatar; `None` for an account without a channel.
pub fn parse_me(body: &Value) -> Option<(String, Option<String>)> {
    body["items"].as_array().and_then(|a| a.first()).map(|it| (s(&it["snippet"]["title"]), thumb(&it["snippet"])))
}

pub async fn subscriptions(ctx: &Ctx, cap: usize) -> Result<Vec<Sub>, ApiErr> {
    let mut all: Vec<Sub> = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let mut params = vec![("part", "snippet"), ("mine", "true"), ("maxResults", "50")];
        if let Some(p) = page.as_deref() {
            params.push(("pageToken", p));
        }
        let body = get(ctx, "subscriptions", &params).await?;
        let (subs, next) = parse_subscriptions(&body);
        all.extend(subs);
        match next {
            Some(n) if all.len() < cap => page = Some(n),
            _ => break,
        }
    }
    all.truncate(cap);
    Ok(all)
}

/// Latest uploads of one channel (up to 10). A missing uploads playlist is an empty list.
pub async fn channel_uploads(ctx: &Ctx, channel_id: &str) -> Result<Vec<Raw>, ApiErr> {
    let Some(pl) = parse::uploads_playlist_id(channel_id) else { return Ok(vec![]) };
    match get(ctx, "playlistItems", &[("part", "snippet,contentDetails"), ("maxResults", "10"), ("playlistId", &pl)]).await {
        Ok(body) => Ok(parse_playlist_items(&body).0),
        Err(ApiErr::NotFound) => Ok(vec![]),
        Err(e) => Err(e),
    }
}

pub async fn playlist_items(ctx: &Ctx, playlist_id: &str, cap: usize) -> Result<Vec<Raw>, ApiErr> {
    let mut all = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let mut params = vec![("part", "snippet,contentDetails"), ("maxResults", "50"), ("playlistId", playlist_id)];
        if let Some(p) = page.as_deref() {
            params.push(("pageToken", p));
        }
        let body = get(ctx, "playlistItems", &params).await?;
        let (items, next) = parse_playlist_items(&body);
        all.extend(items);
        match next {
            Some(n) if all.len() < cap => page = Some(n),
            _ => break,
        }
    }
    all.truncate(cap);
    Ok(all)
}

/// Category and duration for the given ids (batches of 50). Missing ids are simply absent.
pub async fn video_details(ctx: &Ctx, ids: &[String]) -> Result<Vec<Raw>, ApiErr> {
    let mut out = Vec::new();
    for chunk in ids.chunks(50) {
        let joined = chunk.join(",");
        let body = get(ctx, "videos", &[("part", "snippet,contentDetails"), ("id", &joined), ("maxResults", "50")]).await?;
        out.extend(parse_videos(&body).0);
    }
    Ok(out)
}

pub async fn liked(ctx: &Ctx, max_pages: usize) -> Result<Vec<Raw>, ApiErr> {
    let mut all = Vec::new();
    let mut page: Option<String> = None;
    for _ in 0..max_pages {
        let mut params = vec![("part", "snippet,contentDetails"), ("myRating", "like"), ("maxResults", "50")];
        if let Some(p) = page.as_deref() {
            params.push(("pageToken", p));
        }
        let body = get(ctx, "videos", &params).await?;
        let (items, next) = parse_videos(&body);
        all.extend(items);
        match next {
            Some(n) => page = Some(n),
            None => break,
        }
    }
    Ok(all)
}

pub async fn playlists(ctx: &Ctx) -> Result<Vec<crate::models::YtPlaylist>, ApiErr> {
    let body = get(ctx, "playlists", &[("part", "snippet,contentDetails"), ("mine", "true"), ("maxResults", "50")]).await?;
    Ok(parse_playlists(&body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifies_errors() {
        let quota = json!({"error": {"errors": [{"reason": "quotaExceeded"}], "message": "x"}});
        assert_eq!(classify(403, &quota), ApiErr::Quota);
        assert_eq!(classify(401, &Value::Null), ApiErr::Auth);
        assert_eq!(classify(404, &Value::Null), ApiErr::NotFound);
        assert!(matches!(classify(500, &Value::Null), ApiErr::Other(_)));
    }

    #[test]
    fn parses_playlist_items_and_skips_private() {
        let body = json!({"nextPageToken": "N", "items": [
            {"snippet": {"title": "A - B", "channelId": "UC1", "channelTitle": "Chan", "thumbnails": {"medium": {"url": "http://t"}}},
             "contentDetails": {"videoId": "v1", "videoPublishedAt": "2026-01-01T00:00:00Z"}},
            {"snippet": {"title": "Private video"}, "contentDetails": {"videoId": "v2"}}
        ]});
        let (items, next) = parse_playlist_items(&body);
        assert_eq!(next.as_deref(), Some("N"));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].channel_title, "Chan");
        assert_eq!(items[0].thumbnail.as_deref(), Some("http://t"));
    }

    fn err_body(status: u16, reason: &str, message: &str) -> Value {
        json!({"error": {"code": status, "message": message, "errors": [{"message": message, "domain": "youtube.quota", "reason": reason}]}})
    }

    #[test]
    fn classifies_realistic_error_bodies() {
        let quota = err_body(403, "quotaExceeded", "The request cannot be completed because you have exceeded your <a href=\"/youtube/v3/getting-started#quota\">quota</a>.");
        assert_eq!(classify(403, &quota), ApiErr::Quota);
        let nf = err_body(404, "playlistNotFound", "The playlist identified with the request's <code>playlistId</code> parameter cannot be found.");
        assert_eq!(classify(404, &nf), ApiErr::NotFound);
        let auth = json!({"error": {"code": 401, "message": "Request had invalid authentication credentials.", "errors": [{"message": "Invalid Credentials", "domain": "global", "reason": "authError", "location": "Authorization", "locationType": "header"}], "status": "UNAUTHENTICATED"}});
        assert_eq!(classify(401, &auth), ApiErr::Auth);
        assert_eq!(classify(403, &err_body(403, "insufficientPermissions", "Insufficient Permission")), ApiErr::Auth);
        let off = "YouTube Data API v3 has not been used in project 1 before or it is disabled. Enable it by visiting https://example.com then retry.";
        assert_eq!(classify(403, &err_body(403, "accessNotConfigured", off)), ApiErr::Other(API_OFF.into()));
        assert_eq!(classify(403, &err_body(403, "forbidden", off)), ApiErr::Other(API_OFF.into()));
        // Other 403s keep Google's message.
        match classify(403, &err_body(403, "forbidden", "Access to this channel is forbidden.")) {
            ApiErr::Other(m) => assert!(m.contains("this channel is forbidden")),
            other => panic!("{other:?}"),
        }
        // Error pages that are not JSON.
        assert!(matches!(classify(502, &Value::Null), ApiErr::Other(m) if m.contains("502")));
        assert_eq!(classify(429, &Value::Null), ApiErr::Quota);
        // The messages shown to the user.
        assert_eq!(AppError::from(ApiErr::Quota).to_string(), "YouTube's daily limit for this app is used up. Try again tomorrow.");
    }

    #[test]
    fn parses_subscriptions_list() {
        let body = json!({
            "kind": "youtube#subscriptionListResponse", "etag": "e", "nextPageToken": "CAUQAA",
            "pageInfo": {"totalResults": 3, "resultsPerPage": 50},
            "items": [
                {"kind": "youtube#subscription", "id": "s1", "snippet": {"publishedAt": "2020-01-01T00:00:00Z", "title": "Kavinsky - Topic",
                    "description": "", "resourceId": {"kind": "youtube#channel", "channelId": "UCaaaaaaaaaaaaaaaaaaaaaa"},
                    "channelId": "UCme", "thumbnails": {"default": {"url": "https://yt3.ggpht.com/d"}, "medium": {"url": "https://yt3.ggpht.com/m"}}}},
                {"kind": "youtube#subscription", "id": "s2", "snippet": {"title": "No thumbs", "resourceId": {"channelId": "UCbbbbbbbbbbbbbbbbbbbbbb"}, "thumbnails": {}}},
                {"kind": "youtube#subscription", "id": "s3", "snippet": {"title": "Broken, no resource id"}}
            ]});
        let (subs, next) = parse_subscriptions(&body);
        assert_eq!(next.as_deref(), Some("CAUQAA"));
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].thumbnail.as_deref(), Some("https://yt3.ggpht.com/m"));
        assert_eq!(subs[1].thumbnail, None);
        let (none, n) = parse_subscriptions(&json!({"kind": "youtube#subscriptionListResponse", "pageInfo": {"totalResults": 0}}));
        assert!(none.is_empty() && n.is_none());
    }

    #[test]
    fn parses_realistic_playlist_items_skipping_deleted_and_private() {
        let body = json!({"kind": "youtube#playlistItemListResponse", "items": [
            {"kind": "youtube#playlistItem", "id": "i1", "snippet": {"publishedAt": "2026-12-01T10:00:00Z", "channelId": "UCme", "title": "Artist - Song (Official Video)",
                "thumbnails": {"default": {"url": "d"}, "high": {"url": "h"}}, "channelTitle": "Me", "videoOwnerChannelTitle": "Artist", "videoOwnerChannelId": "UCartist",
                "playlistId": "PL1", "position": 0, "resourceId": {"kind": "youtube#video", "videoId": "vid1"}},
             "contentDetails": {"videoId": "vid1", "videoPublishedAt": "2026-11-30T10:00:00Z"}},
            {"kind": "youtube#playlistItem", "id": "i2", "snippet": {"publishedAt": "2026-12-01T10:00:00Z", "channelId": "UCme", "title": "Deleted video",
                "description": "This video is unavailable.", "thumbnails": {}, "channelTitle": "Me", "playlistId": "PL1", "position": 1,
                "resourceId": {"kind": "youtube#video", "videoId": "vid2"}}, "contentDetails": {"videoId": "vid2"}},
            {"kind": "youtube#playlistItem", "id": "i3", "snippet": {"title": "Private video", "description": "This video is private.", "channelTitle": "Me",
                "resourceId": {"kind": "youtube#video", "videoId": "vid3"}}, "contentDetails": {"videoId": "vid3"}},
            {"kind": "youtube#playlistItem", "id": "i4", "snippet": {"title": "Only resource id", "channelTitle": "Me", "videoOwnerChannelTitle": "Owner",
                "resourceId": {"kind": "youtube#video", "videoId": "vid4"}}},
            {"kind": "youtube#playlistItem", "id": "i5", "snippet": {"title": "No video id at all"}}
        ]});
        let (items, next) = parse_playlist_items(&body);
        assert!(next.is_none());
        let ids: Vec<&str> = items.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["vid1", "vid4"]);
        // The video owner wins over the playlist owner.
        assert_eq!(items[0].channel_title, "Artist");
        assert_eq!(items[0].channel_id, "UCartist");
        assert_eq!(items[0].thumbnail.as_deref(), Some("h"));
        assert_eq!(items[0].published_at.as_deref(), Some("2026-11-30T10:00:00Z"));
        assert_eq!(items[1].published_at, None);
    }

    #[test]
    fn parses_realistic_videos_list() {
        let body = json!({"kind": "youtube#videoListResponse", "pageInfo": {"totalResults": 4, "resultsPerPage": 4}, "items": [
            {"kind": "youtube#video", "id": "m1", "snippet": {"publishedAt": "2026-12-01T10:00:00Z", "channelId": "UCa", "title": "A - B", "channelTitle": "A",
                "thumbnails": {"default": {"url": "d"}, "medium": {"url": "m"}, "high": {"url": "h"}, "standard": {"url": "s"}, "maxres": {"url": "x"}},
                "categoryId": "10", "liveBroadcastContent": "none"}, "contentDetails": {"duration": "PT4M13S", "dimension": "2d", "definition": "hd"}},
            {"kind": "youtube#video", "id": "m2", "snippet": {"channelId": "UCa", "title": "Long mix", "channelTitle": "A", "thumbnails": {"default": {"url": "d"}}, "categoryId": "10"},
                "contentDetails": {"duration": "PT1H2M3S"}},
            {"kind": "youtube#video", "id": "live", "snippet": {"channelId": "UCa", "title": "Live", "channelTitle": "A", "categoryId": "22", "liveBroadcastContent": "live"},
                "contentDetails": {"duration": "P0D"}},
            {"kind": "youtube#video", "id": "nocontent", "snippet": {"channelId": "UCa", "title": "x", "channelTitle": "A"}}
        ]});
        let (v, _) = parse_videos(&body);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].thumbnail.as_deref(), Some("m"));
        assert_eq!(v[0].duration_ms, Some(253_000));
        assert!(v[0].is_music());
        assert_eq!(v[1].thumbnail.as_deref(), Some("d"));
        assert_eq!(v[1].duration_ms, Some(3_723_000));
        assert!(!v[2].is_music());
        // A zero or missing duration becomes None in the final video.
        assert_eq!(v[2].clone().into_video().duration_ms, None);
        assert_eq!(v[3].clone().into_video().duration_ms, None);
        assert!(!v[3].is_music());
        let video = v[0].clone().into_video();
        assert_eq!(video.url, "https://www.youtube.com/watch?v=m1");
        assert_eq!((video.artist.as_str(), video.track_title.as_str()), ("A", "B"));
        // An empty response (all ids unavailable).
        assert!(parse_videos(&json!({"kind": "youtube#videoListResponse", "items": []})).0.is_empty());
    }

    #[test]
    fn parses_playlists_list() {
        let body = json!({"kind": "youtube#playlistListResponse", "items": [
            {"kind": "youtube#playlist", "id": "PL1", "snippet": {"title": "Favs", "thumbnails": {"medium": {"url": "m"}}}, "contentDetails": {"itemCount": 12}},
            {"kind": "youtube#playlist", "id": "PL2", "snippet": {"title": "Empty"}},
            {"kind": "youtube#playlist", "snippet": {"title": "no id"}}
        ]});
        let p = parse_playlists(&body);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].item_count, p[0].thumbnail.as_deref()), (12, Some("m")));
        assert_eq!((p[1].item_count, p[1].thumbnail.clone()), (0, None));
        assert!(parse_playlists(&json!({})).is_empty());
    }

    #[test]
    fn channels_mine_empty_items_has_no_channel() {
        // `me` reads the first item; an account without a YouTube channel has none.
        let body = json!({"kind": "youtube#channelListResponse", "pageInfo": {"totalResults": 0, "resultsPerPage": 5}});
        assert!(parse_me(&body).is_none());
        let with = json!({"items": [{"kind": "youtube#channel", "id": "UCme", "snippet": {"title": "Me", "thumbnails": {"default": {"url": "d"}}}}]});
        assert_eq!(parse_me(&with), Some(("Me".to_string(), Some("d".to_string()))));
    }

    #[test]
    fn parses_videos() {
        let body = json!({"items": [{"id": "v1", "snippet": {"title": "t", "channelId": "UC1", "channelTitle": "c", "categoryId": "10"},
            "contentDetails": {"duration": "PT3M45S"}}]});
        let (v, _) = parse_videos(&body);
        assert!(v[0].is_music());
        assert_eq!(v[0].duration_ms, Some(225_000));
    }
}
