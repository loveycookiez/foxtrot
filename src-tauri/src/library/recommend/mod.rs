//! Recommendation engine: taste profile from local plays/favorites, candidates from the public
//! Deezer API, deterministic scoring + filtering, feed cached in kv `rec_feed` for 12 h.
//!
//! - `taste`: affinity profile (decay, skips, favorites, library presence)
//! - `names`: artist-string splitting + genre normalisation
//! - `fetch`: Deezer candidate gathering (<= ~45 requests, concurrency 4, 8 s timeouts)
//! - `assemble`: scoring, exclusion of owned/dismissed/variant tracks, dedupe, caps, sections
//! - `feedback`: notInterested / dislikeArtist / got / undo (kv `rec_feedback`)

pub mod assemble;
pub mod deezer;
pub mod feedback;
pub mod fetch;
pub mod names;
pub mod taste;

use std::sync::atomic::{AtomicBool, Ordering};

use assemble::{Ctx, Gathered, LibIndex};
use deezer::Dz;
use feedback::Feedback;
use taste::{LibTrack, Taste};

use crate::db::{kv_get, kv_set, Db};
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{RecommendationFeed, TasteProfile};

pub const FEED_KEY: &str = "rec_feed";
pub const IDS_KEY: &str = "deezer_artist_ids";
pub const META_KEY: &str = "rec_feed_meta";
pub const FEED_TTL_MS: i64 = 12 * 60 * 60 * 1000;

static BUILD_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static BACKGROUND_RUNNING: AtomicBool = AtomicBool::new(false);

/// Current taste profile (local data only).
pub fn profile(db: &Db) -> AppResult<TasteProfile> {
    let (tracks, plays) = taste::load(db)?;
    Ok(taste::build(&tracks, &plays, now_ms()).profile)
}

/// Turn gathered candidates into the final feed (pure).
pub fn compose(tracks: &[LibTrack], taste: &Taste, gathered: Gathered, fb: &Feedback, cold: bool, now: i64) -> RecommendationFeed {
    let lib = LibIndex::new(tracks);
    let ctx = Ctx { lib: &lib, feedback: fb, allow_variants: taste.allow_variants };
    RecommendationFeed {
        generated_at: now,
        profile: taste.profile.clone(),
        sections: assemble::assemble(gathered, &ctx),
        cold_start: cold,
    }
}

/// Build a fresh feed (network). Never holds the DB lock across an await.
pub async fn build_feed_with(db: &Db, dz: &Dz) -> AppResult<RecommendationFeed> {
    let now = now_ms();
    let (tracks, plays) = taste::load(db)?;
    let taste = taste::build(&tracks, &plays, now);
    let fb = Feedback::load(db);

    let (gathered, cold) = if tracks.is_empty() || taste.seed_artists.is_empty() {
        (fetch::gather_chart(dz).await, true)
    } else {
        let mut cache: fetch::IdCache = kv_get(db, IDS_KEY).ok().flatten().unwrap_or_default();
        let (g, new_ids) = fetch::gather(dz, &taste, &cache, now).await;
        if !new_ids.is_empty() && new_ids.iter().any(|(k, v)| cache.get(k) != Some(v)) {
            cache.extend(new_ids);
            let _ = kv_set(db, IDS_KEY, &cache);
        }
        (g, taste.cold_start)
    };
    if dz.requests_ok() == 0 {
        let msg = if dz.rate_limited() > 0 { "Deezer is rate limiting requests, try again later" } else { "Could not reach Deezer" };
        return Err(AppError::Other(msg.into()));
    }
    log::debug!("recommend: {} Deezer requests", dz.requests_used());
    let feed = compose(&tracks, &taste, gathered, &fb, cold, now);
    if feed.sections.is_empty() && dz.rate_limited() > 0 {
        // a throttled build must not be cached as "nothing to recommend" for 12 h
        return Err(AppError::Other("Deezer is rate limiting requests, try again later".into()));
    }
    Ok(feed)
}

pub async fn build_feed(db: &Db) -> AppResult<RecommendationFeed> {
    let dz = Dz::new()?;
    build_feed_with(db, &dz).await
}

pub fn cached_feed(db: &Db) -> Option<RecommendationFeed> {
    kv_get::<RecommendationFeed>(db, FEED_KEY).ok().flatten()
}

/// Re-apply current feedback and library to a (possibly cached) feed.
pub fn refiltered(db: &Db, mut feed: RecommendationFeed) -> RecommendationFeed {
    let tracks = taste::load(db).map(|x| x.0).unwrap_or_default();
    let lib = LibIndex::new(&tracks);
    let fb = Feedback::load(db);
    let ctx = Ctx { lib: &lib, feedback: &fb, allow_variants: true };
    feed.sections = assemble::refilter(feed.sections, &ctx);
    feed
}

/// Library size when the cached feed was built (invalidates the cache when it changes a lot).
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
struct FeedMeta {
    tracks: i64,
    favorites: i64,
}

fn library_counts(db: &Db) -> FeedMeta {
    db.with(|c| {
        let (t, f): (i64, i64) = c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(CASE WHEN favorite != 0 THEN 1 ELSE 0 END), 0) FROM tracks",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(FeedMeta { tracks: t, favorites: f })
    })
    .unwrap_or_default()
}

/// True when the library changed enough since the cached feed was built that its taste
/// profile and sections are probably wrong (first import, big scan, many new favorites).
fn library_changed(db: &Db) -> bool {
    let Some(old) = kv_get::<FeedMeta>(db, META_KEY).ok().flatten() else { return false };
    let now = library_counts(db);
    if old.tracks == 0 {
        return now.tracks > 0;
    }
    (now.tracks - old.tracks).abs() >= 5.max(old.tracks / 4) || (now.favorites - old.favorites).abs() >= 5
}

fn cache_fresh(db: &Db, c: &RecommendationFeed) -> bool {
    now_ms() - c.generated_at < FEED_TTL_MS && !library_changed(db)
}

/// Resets the background-refresh flag even if the task panics.
struct BgGuard;
impl Drop for BgGuard {
    fn drop(&mut self) {
        BACKGROUND_RUNNING.store(false, Ordering::SeqCst);
    }
}

/// Build under the global lock and store. Without `force`, a feed another task has just
/// stored is reused.
async fn rebuild_and_store(db: &Db, force: bool) -> AppResult<RecommendationFeed> {
    let _guard = BUILD_LOCK.lock().await;
    if !force {
        if let Some(c) = cached_feed(db) {
            if cache_fresh(db, &c) {
                return Ok(c);
            }
        }
    }
    let counts = library_counts(db);
    let feed = build_feed(db).await?;
    kv_set(db, FEED_KEY, &feed)?;
    let _ = kv_set(db, META_KEY, &counts);
    Ok(feed)
}

/// The feed command's logic. Fresh cache -> returned as is. Stale cache -> returned at once
/// while a background refresh runs and calls `on_update`. No cache or `refresh` -> built now.
/// Deezer track id from a recommendation id like "deezer:3135556".
pub fn deezer_track_id(id: &str) -> Option<i64> {
    id.strip_prefix("deezer:").and_then(|s| s.trim().parse::<i64>().ok()).filter(|&n| n > 0)
}

/// A freshly signed 30 s preview URL for a recommendation. Deezer signs preview links with a
/// short expiry (~15-20 min, `hdnea=exp=...`), so URLs stored in the 12 h feed cache are
/// usually dead (HTTP 403) by the time the user presses Preview. `Ok(None)` = no preview.
pub async fn fresh_preview_url(id: &str) -> AppResult<Option<String>> {
    let Some(tid) = deezer_track_id(id) else { return Ok(None) };
    let dz = Dz::with_budget(2)?;
    let v = dz.get(format!("/track/{tid}"), vec![]).await?;
    let t: deezer::DzTrack = serde_json::from_value(v)?;
    Ok(t.preview.filter(|p| p.starts_with("https://")))
}

pub async fn get_feed(
    db: Db,
    refresh: bool,
    on_update: impl Fn(&RecommendationFeed) + Send + Sync + 'static,
) -> AppResult<RecommendationFeed> {
    let cached = cached_feed(&db);
    if let (false, Some(c)) = (refresh, &cached) {
        let out = refiltered(&db, c.clone());
        if !cache_fresh(&db, c) && !BACKGROUND_RUNNING.swap(true, Ordering::SeqCst) {
            let db2 = db.clone();
            tokio::spawn(async move {
                let _guard = BgGuard;
                match rebuild_and_store(&db2, false).await {
                    Ok(f) => on_update(&refiltered(&db2, f)),
                    Err(e) => log::warn!("recommend background refresh failed: {e}"),
                }
            });
        }
        return Ok(out);
    }
    match rebuild_and_store(&db, refresh).await {
        Ok(f) => Ok(refiltered(&db, f)),
        Err(e) => match cached {
            Some(c) => {
                log::warn!("recommend refresh failed, serving cached feed: {e}");
                Ok(refiltered(&db, c))
            }
            None => Err(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{stats, tracks};
    use crate::models::{NewTrack, PlayRecord};
    use assemble::{Cand, SectionSpec};
    use deezer::{parse_page, DzTrack};

    #[test]
    fn deezer_track_id_parses_only_deezer_ids() {
        assert_eq!(deezer_track_id("deezer:3135556"), Some(3135556));
        assert_eq!(deezer_track_id("deezer: 42 "), Some(42));
        assert_eq!(deezer_track_id("deezer:0"), None);
        assert_eq!(deezer_track_id("deezer:abc"), None);
        assert_eq!(deezer_track_id("itunes:123"), None);
        assert_eq!(deezer_track_id(""), None);
    }

    /// Live: a freshly fetched preview URL must actually be playable (not 403).
    #[tokio::test]
    #[ignore]
    async fn live_fresh_preview_is_playable() {
        let url = fresh_preview_url("deezer:3135556").await.unwrap().expect("preview");
        let r = reqwest::Client::new().get(&url).header("Range", "bytes=0-1").send().await.unwrap();
        assert!(r.status().is_success(), "status {}", r.status());
    }

    fn seed_library(db: &Db, artists: &[(&str, &str, bool)]) -> Vec<i64> {
        artists
            .iter()
            .enumerate()
            .map(|(i, (artist, title, fav))| {
                let id = tracks::insert(
                    db,
                    &NewTrack {
                        title: (*title).into(),
                        artist: (*artist).into(),
                        path: format!("C:/m/{i}.mp3"),
                        format: "mp3".into(),
                        duration_ms: 200_000,
                        ..Default::default()
                    },
                )
                .unwrap();
                if *fav {
                    tracks::set_favorite(db, id, true).unwrap();
                }
                id
            })
            .collect()
    }

    fn fixture_gathered() -> Gathered {
        let v: serde_json::Value = serde_json::from_str(include_str!("fixtures/radio.json")).unwrap();
        let list: Vec<DzTrack> = parse_page(&v);
        let mut g = Gathered::default();
        g.sections.push(SectionSpec {
            id: "moreFrom".into(),
            kind: "moreFrom",
            title: "More".into(),
            subtitle: None,
            priority: 30,
            min_items: assemble::MIN_ITEMS,
        });
        for (i, t) in list.into_iter().enumerate() {
            g.cands.push(Cand {
                track: t,
                album_title: None,
                cover: None,
                section: "moreFrom".into(),
                pos: i,
                affinity: 1.0,
                source_w: 0.8,
                bonus: 0.0,
                reason: "More from X".into(),
                seed_track_id: None,
                seed_artist: Some("X".into()),
            });
        }
        g
    }

    #[test]
    fn cold_start_feed_uses_favorites_and_library() {
        let db = Db::open_in_memory().unwrap();
        seed_library(&db, &[("Yorushika", "Lemon", true), ("Ado", "Usseewa", false)]);
        // only 3 plays => cold start
        for _ in 0..3 {
            stats::record_play(
                &db,
                &PlayRecord { track_id: 1, started_at: now_ms() - 1000, listened_ms: 200_000, completed: true, skipped: false, context: None },
            )
            .unwrap();
        }
        let (tracks, plays) = taste::load(&db).unwrap();
        let t = taste::build(&tracks, &plays, now_ms());
        assert!(t.cold_start);
        assert_eq!(t.profile.favorites_considered, 1);
        assert_eq!(t.profile.top_artists[0].name, "Yorushika");
        assert_eq!(t.seed_tracks[0].title, "Lemon");
        let feed = compose(&tracks, &t, fixture_gathered(), &Feedback::default(), t.cold_start, now_ms());
        assert!(feed.cold_start);
        assert_eq!(feed.sections.len(), 1);
        assert!(feed.sections[0].items.len() >= 4);
        // feed round-trips through JSON (kv cache) with camelCase keys
        let s = serde_json::to_string(&feed).unwrap();
        assert!(s.contains("coldStart") && s.contains("generatedAt") && s.contains("previewUrl"));
        let back: RecommendationFeed = serde_json::from_str(&s).unwrap();
        assert_eq!(back.sections[0].items.len(), feed.sections[0].items.len());
    }

    #[test]
    fn cached_feed_is_refiltered_by_feedback() {
        let db = Db::open_in_memory().unwrap();
        let (tracks, plays) = taste::load(&db).unwrap();
        let t = taste::build(&tracks, &plays, now_ms());
        let feed = compose(&tracks, &t, fixture_gathered(), &Feedback::default(), true, now_ms());
        let first = feed.sections[0].items[0].clone();
        kv_set(&db, FEED_KEY, &feed).unwrap();
        feedback::record(&db, &first.id, &first.artist, "got").unwrap();
        let out = refiltered(&db, cached_feed(&db).unwrap());
        assert!(out.sections[0].items.iter().all(|r| r.id != first.id));
    }

    /// Live: builds a feed for a temp DB seeded with real artists. Run with
    /// `cargo test --lib recommend -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn live_feed_for_seeded_library() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed_library(
            &db,
            &[
                ("ヨルシカ / n-buna", "ただ君に晴れ", true),
                ("Yorushika", "Lemon", false),
                ("Ado", "うっせぇわ", true),
                ("Ado", "新時代", false),
                ("The Weeknd", "Blinding Lights", true),
                ("The Weeknd feat. Daft Punk", "Starboy", false),
            ],
        );
        for (n, id) in ids.iter().enumerate() {
            for k in 0..(4 + n as i64) {
                stats::record_play(
                    &db,
                    &PlayRecord {
                        track_id: *id,
                        started_at: now_ms() - (k + 1) * 3 * 86_400_000,
                        listened_ms: 190_000,
                        completed: true,
                        skipped: false,
                        context: None,
                    },
                )
                .unwrap();
            }
        }
        let dz = Dz::new().unwrap();
        let feed = build_feed_with(&db, &dz).await.unwrap();
        println!("requests used: {}", dz.requests_used());
        println!("cold_start: {} profile: {:?}", feed.cold_start, feed.profile);
        for s in &feed.sections {
            println!("\n== [{}] {} ({}) - {} items", s.kind, s.title, s.id, s.items.len());
            for r in s.items.iter().take(5) {
                println!("  {:.3} {} - {} | {} | preview={} cover={}", r.score, r.artist, r.title, r.reason, r.preview_url.is_some(), r.cover_url.is_some());
            }
        }
        assert!(dz.requests_used() <= deezer::REQUEST_BUDGET);
        assert!(!feed.sections.is_empty());
    }
}
