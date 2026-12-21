//! Feed assembly: subscriptions, uploads, liked videos, playlists, the music filter and caching.
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::api::{self, ApiErr, Raw, Sub};
use super::parse;
use super::Ctx;
use crate::db::{kv_get, kv_set};
use crate::error::{now_ms, AppResult};
use crate::models::{YtChannel, YtFeed, YtVideo};

pub const FEED_KEY: &str = "yt_feed";
pub const SUBS_KEY: &str = "yt_subs";
pub const PREFS_KEY: &str = "yt_channel_prefs";
pub const GUESS_KEY: &str = "yt_channel_guess";
/// A cached feed or subscription list is fresh for this long (seconds).
pub const FRESH_SECS: i64 = 3600;
const MAX_SUBS: usize = 500;
const MAX_CHANNELS_FETCHED: usize = 150;
const MAX_UPLOADS: usize = 200;
const MAX_AGE_DAYS: i64 = 60;

type Flags = HashMap<String, bool>;

#[derive(Serialize, Deserialize)]
struct StoredSubs {
    fetched_at: i64,
    items: Vec<Sub>,
}

pub fn now_secs() -> i64 {
    now_ms() / 1000
}

pub fn is_fresh(fetched_at: i64) -> bool {
    now_secs() - fetched_at < FRESH_SECS
}

pub fn cached_feed(ctx: &Ctx) -> Option<YtFeed> {
    kv_get::<YtFeed>(&ctx.db, FEED_KEY).ok().flatten()
}

pub fn prefs(ctx: &Ctx) -> Flags {
    kv_get(&ctx.db, PREFS_KEY).ok().flatten().unwrap_or_default()
}

pub fn guesses(ctx: &Ctx) -> Flags {
    kv_get(&ctx.db, GUESS_KEY).ok().flatten().unwrap_or_default()
}

/// Topic and VEVO channels are music by name alone.
pub fn name_guess(channel_title: &str) -> bool {
    parse::is_topic(channel_title) || parse::is_vevo(channel_title)
}

/// Music channel guess: by name, or at least half of the recent uploads are music.
pub fn music_guess(channel_title: &str, music: usize, total: usize) -> bool {
    name_guess(channel_title) || (total > 0 && music * 2 >= total)
}

/// The user's choice, else the guess.
pub fn is_included(pref: Option<bool>, guess: bool) -> bool {
    pref.unwrap_or(guess)
}

fn guess_for(id: &str, title: &str, guesses: &Flags) -> bool {
    guesses.get(id).copied().unwrap_or_else(|| name_guess(title))
}

/// Upload candidates (video, is_music) -> the feed list: included channels only, music only
/// unless the user explicitly included the channel, newest first, at most 60 days old, at most 200.
pub fn select_uploads(cands: Vec<(YtVideo, bool)>, prefs: &Flags, guesses: &Flags, now: i64) -> Vec<YtVideo> {
    let cutoff = now - MAX_AGE_DAYS * 86_400;
    let mut seen = HashSet::new();
    let mut out: Vec<(i64, YtVideo)> = cands
        .into_iter()
        .filter_map(|(v, music)| {
            let pref = prefs.get(&v.channel_id).copied();
            let included = is_included(pref, guess_for(&v.channel_id, &v.channel_title, guesses));
            if !included || !(music || pref == Some(true)) {
                return None;
            }
            let ts = v.published_at.as_deref().and_then(|p| chrono::DateTime::parse_from_rfc3339(p).ok()).map(|d| d.timestamp()).unwrap_or(0);
            if ts < cutoff || !seen.insert(v.id.clone()) {
                return None;
            }
            Some((ts, v))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.truncate(MAX_UPLOADS);
    out.into_iter().map(|(_, v)| v).collect()
}

/// Fetch order priority: explicit includes, then likely music, then unknown, then likely not. Excluded are skipped.
fn priority(sub: &Sub, prefs: &Flags, guesses: &Flags) -> Option<u8> {
    match prefs.get(&sub.id) {
        Some(true) => Some(0),
        Some(false) => None,
        None => Some(match guesses.get(&sub.id) {
            Some(true) => 1,
            None if name_guess(&sub.title) => 1,
            None => 2,
            Some(false) => 3,
        }),
    }
}

pub async fn subs_cached_or_fetch(ctx: &Ctx, force: bool) -> Result<Vec<Sub>, ApiErr> {
    let cached = kv_get::<StoredSubs>(&ctx.db, SUBS_KEY).ok().flatten();
    if !force {
        if let Some(c) = cached.as_ref().filter(|c| is_fresh(c.fetched_at)) {
            return Ok(c.items.clone());
        }
    }
    match api::subscriptions(ctx, MAX_SUBS).await {
        Ok(items) => {
            let _ = kv_set(&ctx.db, SUBS_KEY, &StoredSubs { fetched_at: now_secs(), items: items.clone() });
            Ok(items)
        }
        Err(e @ (ApiErr::Offline | ApiErr::Quota)) => cached.map(|c| c.items).ok_or(e),
        Err(e) => Err(e),
    }
}

pub async fn channels(ctx: &Ctx) -> AppResult<Vec<YtChannel>> {
    let subs = subs_cached_or_fetch(ctx, false).await?;
    let (prefs, guesses) = (prefs(ctx), guesses(ctx));
    let mut out: Vec<YtChannel> = subs
        .into_iter()
        .map(|s| {
            let guess = guess_for(&s.id, &s.title, &guesses);
            YtChannel { included: is_included(prefs.get(&s.id).copied(), guess), music_guess: guess, id: s.id, title: s.title, thumbnail: s.thumbnail }
        })
        .collect();
    out.sort_by_key(|c| c.title.to_lowercase());
    Ok(out)
}

pub fn set_channel_included(ctx: &Ctx, channel_id: &str, included: bool) -> AppResult<()> {
    let mut p = prefs(ctx);
    p.insert(channel_id.to_string(), included);
    kv_set(&ctx.db, PREFS_KEY, &p)?;
    // Mark the cached feed stale so the next read refreshes it with the new choice.
    if let Some(mut f) = cached_feed(ctx) {
        f.fetched_at = 0;
        kv_set(&ctx.db, FEED_KEY, &f)?;
    }
    Ok(())
}

fn abort_worthy(e: &ApiErr) -> bool {
    matches!(e, ApiErr::Quota | ApiErr::Offline | ApiErr::Auth)
}

/// Fetches everything from YouTube and stores it as the cached feed.
pub async fn fetch_feed(ctx: &Ctx) -> Result<YtFeed, ApiErr> {
    let subs = subs_cached_or_fetch(ctx, true).await?;
    let prefs = prefs(ctx);
    let mut guesses = guesses(ctx);

    let mut order: Vec<(u8, &Sub)> = subs.iter().filter_map(|s| priority(s, &prefs, &guesses).map(|p| (p, s))).collect();
    order.sort_by_key(|(p, _)| *p);
    order.truncate(MAX_CHANNELS_FETCHED);

    let targets: Vec<Sub> = order.into_iter().map(|(_, s)| s.clone()).collect();
    let mut results: Vec<(Sub, Result<Vec<Raw>, ApiErr>)> = Vec::new();
    for chunk in targets.chunks(6) {
        let batch = futures_util::future::join_all(chunk.iter().map(|s| async move { (s.clone(), api::channel_uploads(ctx, &s.id).await) })).await;
        let failed = batch.iter().any(|(_, r)| r.as_ref().is_err_and(abort_worthy));
        results.extend(batch);
        if failed {
            break;
        }
    }

    let mut per_channel: Vec<(Sub, Vec<Raw>)> = Vec::new();
    for (s, r) in results {
        match r {
            Ok(items) => per_channel.push((s, items)),
            Err(e) if abort_worthy(&e) => return Err(e),
            Err(e) => log::warn!("youtube: skipped channel {}: {e:?}", s.id),
        }
    }

    let mut ids: Vec<String> = per_channel.iter().flat_map(|(_, v)| v.iter().map(|r| r.id.clone())).collect();
    ids.sort();
    ids.dedup();
    let details: HashMap<String, Raw> = api::video_details(ctx, &ids).await?.into_iter().map(|r| (r.id.clone(), r)).collect();

    let mut cands: Vec<(YtVideo, bool)> = Vec::new();
    for (sub, items) in per_channel {
        let mut music = 0usize;
        let mut total = 0usize;
        for mut r in items {
            let Some(d) = details.get(&r.id) else { continue };
            r.category = d.category.clone();
            r.duration_ms = d.duration_ms;
            r.channel_id = sub.id.clone();
            if r.channel_title.is_empty() {
                r.channel_title = sub.title.clone();
            }
            let is_m = r.is_music();
            total += 1;
            if is_m {
                music += 1;
            }
            cands.push((r.into_video(), is_m));
        }
        guesses.insert(sub.id.clone(), music_guess(&sub.title, music, total));
    }
    let _ = kv_set(&ctx.db, GUESS_KEY, &guesses);
    let uploads = select_uploads(cands, &prefs, &guesses, now_secs());

    let liked = match api::liked(ctx, 2).await {
        Ok(raws) => raws.into_iter().filter(Raw::is_music).map(Raw::into_video).collect(),
        Err(e) if abort_worthy(&e) => return Err(e),
        Err(e) => {
            log::warn!("youtube: liked videos unavailable: {e:?}");
            vec![]
        }
    };
    let playlists = match api::playlists(ctx).await {
        Ok(p) => p,
        Err(e) if abort_worthy(&e) => return Err(e),
        Err(e) => {
            log::warn!("youtube: playlists unavailable: {e:?}");
            vec![]
        }
    };

    let feed = YtFeed { uploads, liked, playlists, fetched_at: now_secs() };
    if let Err(e) = kv_set(&ctx.db, FEED_KEY, &feed) {
        log::warn!("youtube: could not cache the feed: {e}");
    }
    Ok(feed)
}

pub async fn playlist_items(ctx: &Ctx, playlist_id: &str) -> Result<Vec<YtVideo>, ApiErr> {
    let items = api::playlist_items(ctx, playlist_id, 200).await?;
    let ids: Vec<String> = items.iter().map(|r| r.id.clone()).collect();
    let details: HashMap<String, Raw> = api::video_details(ctx, &ids).await?.into_iter().map(|r| (r.id.clone(), r)).collect();
    Ok(items
        .into_iter()
        .filter_map(|mut r| {
            let d = details.get(&r.id)?;
            r.category = d.category.clone();
            r.duration_ms = d.duration_ms;
            Some(r.into_video())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vid(id: &str, ch: &str, ch_title: &str, age_days: i64, now: i64) -> YtVideo {
        let ts = now - age_days * 86_400;
        YtVideo {
            id: id.into(),
            channel_id: ch.into(),
            channel_title: ch_title.into(),
            published_at: chrono::DateTime::from_timestamp(ts, 0).map(|d| d.to_rfc3339()),
            ..YtVideo::default()
        }
    }

    #[test]
    fn guess_rules() {
        assert!(music_guess("Foo - Topic", 0, 10));
        assert!(music_guess("BarVEVO", 0, 10));
        assert!(music_guess("Band", 5, 10));
        assert!(!music_guess("Band", 4, 10));
        assert!(!music_guess("Band", 0, 0));
    }

    #[test]
    fn included_prefers_user_choice() {
        assert!(is_included(None, true));
        assert!(!is_included(None, false));
        assert!(!is_included(Some(false), true));
        assert!(is_included(Some(true), false));
    }

    #[test]
    fn uploads_selection() {
        let now = 1_800_000_000;
        let prefs: Flags = [("explicit".to_string(), true), ("banned".to_string(), false)].into();
        let guesses: Flags = [("music".to_string(), true), ("banned".to_string(), true), ("talk".to_string(), false)].into();
        let cands = vec![
            (vid("a", "music", "M", 1, now), true),
            (vid("b", "music", "M", 2, now), false), // non-music from a guessed channel: dropped
            (vid("c", "explicit", "E", 3, now), false), // explicit include keeps non-music
            (vid("d", "banned", "B", 1, now), true), // explicitly excluded
            (vid("e", "talk", "T", 1, now), true), // channel guessed non-music
            (vid("f", "music", "M", 61, now), true), // too old
            (vid("a", "music", "M", 1, now), true), // duplicate
        ];
        let out = select_uploads(cands, &prefs, &guesses, now);
        let ids: Vec<&str> = out.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "c"]);
    }

    #[test]
    fn fetch_priority() {
        let s = |id: &str, t: &str| Sub { id: id.into(), title: t.into(), thumbnail: None };
        let prefs: Flags = [("x".to_string(), true), ("y".to_string(), false)].into();
        let guesses: Flags = [("g".to_string(), true), ("n".to_string(), false)].into();
        assert_eq!(priority(&s("x", "t"), &prefs, &guesses), Some(0));
        assert_eq!(priority(&s("y", "t"), &prefs, &guesses), None);
        assert_eq!(priority(&s("g", "t"), &prefs, &guesses), Some(1));
        assert_eq!(priority(&s("u", "A - Topic"), &prefs, &guesses), Some(1));
        assert_eq!(priority(&s("u", "plain"), &prefs, &guesses), Some(2));
        assert_eq!(priority(&s("n", "t"), &prefs, &guesses), Some(3));
    }
}
