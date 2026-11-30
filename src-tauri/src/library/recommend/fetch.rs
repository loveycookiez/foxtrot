//! Candidate gathering from the public Deezer API (about 45 requests per refresh, all through
//! the shared [`Dz`] client which enforces concurrency 4 and the request budget).

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use futures_util::future::join_all;

use super::assemble::{Cand, Gathered, SectionSpec, MIN_ITEMS};
use super::deezer::{Dz, DzAlbum, DzArtist, DzTrack};
use super::names::{artist_key, canonical_genres, deezer_genre_id};
use super::taste::{SeedArtist, SeedTrack, Taste};
use crate::library::tracks::normalize_title;

const SEED_ARTISTS: usize = 6;
const SEED_TRACKS: usize = 5;
const RELATED_SEEDS: usize = 2;
const RELATED_PER_SEED: usize = 5;
const ALBUM_SEEDS: usize = 4;
const FRESH_DAYS: i64 = 365;

pub type IdCache = HashMap<String, i64>;

fn clean_query_title(t: &str) -> String {
    let cut = t.find(['(', '[']).unwrap_or(t.len());
    t[..cut].trim().trim_end_matches(['-', '–']).trim().to_string()
}

/// Quotes would break Deezer's advanced-search syntax.
fn q_safe(s: &str) -> String {
    s.replace('"', " ").trim().to_string()
}

/// Resolve a Deezer artist id for a library artist (cached by normalised name).
async fn resolve_artist(dz: &Dz, cache: &IdCache, seed: &SeedArtist) -> Option<i64> {
    if let Some(id) = cache.get(&seed.key).filter(|i| **i > 0) {
        return Some(*id);
    }
    let found: Vec<DzArtist> = dz.list("/search/artist", vec![("q", seed.name.clone()), ("limit", "5".into())]).await;
    // the most popular artist whose normalised name matches exactly ...
    let exact = found.iter().filter(|a| artist_key(&a.name) == seed.key).max_by_key(|a| a.nb_fan.unwrap_or(0));
    if let Some(a) = exact {
        return Some(a.id);
    }
    // ... else a close fuzzy match ("Yorushika" vs "Yorushika!")
    found
        .iter()
        .filter(|a| strsim::jaro_winkler(&artist_key(&a.name), &seed.key) >= 0.93)
        .max_by_key(|a| a.nb_fan.unwrap_or(0))
        .map(|a| a.id)
}

/// Find the Deezer track for a library seed track (ISRC first, then artist + title search).
async fn resolve_track(dz: &Dz, seed: &SeedTrack) -> Option<DzTrack> {
    if let Some(isrc) = &seed.isrc {
        if let Ok(v) = dz.get(format!("/track/isrc:{isrc}"), vec![]).await {
            if let Ok(t) = serde_json::from_value::<DzTrack>(v) {
                if t.id > 0 && t.artist.is_some() {
                    return Some(t);
                }
            }
        }
    }
    let title = clean_query_title(&seed.title);
    let q = format!("artist:\"{}\" track:\"{}\"", q_safe(&seed.artist), q_safe(&title));
    let found: Vec<DzTrack> = dz.list("/search/track", vec![("q", q), ("limit", "5".into())]).await;
    let ak = artist_key(&seed.artist);
    let nt = normalize_title(&seed.title);
    let mine = |t: &&DzTrack| t.artist.as_ref().map(|a| artist_key(&a.name) == ak).unwrap_or(false);
    found
        .iter()
        .filter(mine)
        .find(|t| normalize_title(&t.full_title()) == nt)
        .or_else(|| found.iter().find(mine))
        .cloned()
}

async fn artist_top(dz: &Dz, id: i64, seed: &SeedArtist, limit: usize) -> Vec<DzTrack> {
    let mut v: Vec<DzTrack> = dz.list(format!("/artist/{id}/top"), vec![("limit", limit.to_string())]).await;
    if v.len() < 5 && limit >= 10 {
        // Deezer's "top" is sparse for some artists: fall back to a track search by artist.
        let q = format!("artist:\"{}\"", q_safe(&seed.name));
        let extra: Vec<DzTrack> = dz.list("/search/track", vec![("q", q), ("limit", "15".into())]).await;
        for t in extra {
            let ok = t.artist.as_ref().map(|a| artist_key(&a.name) == seed.key).unwrap_or(false);
            if ok && !v.iter().any(|x| x.id == t.id) {
                v.push(t);
            }
        }
    }
    v
}

fn mk_cand(track: DzTrack, section: &str, pos: usize, affinity: f32, source_w: f32, reason: String) -> Cand {
    Cand {
        track,
        album_title: None,
        cover: None,
        section: section.to_string(),
        pos,
        affinity,
        source_w,
        bonus: 0.0,
        reason,
        seed_track_id: None,
        seed_artist: None,
    }
}

fn spec(id: &str, kind: &'static str, title: String, subtitle: Option<String>, priority: u32) -> SectionSpec {
    SectionSpec { id: id.to_string(), kind, title, subtitle, priority, min_items: MIN_ITEMS }
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// Everything for a library with listening history or favorites. Returns the candidates and
/// any newly resolved artist ids (to persist).
pub async fn gather(dz: &Dz, taste: &Taste, cache: &IdCache, now_ms: i64) -> (Gathered, IdCache) {
    let mut g = Gathered::default();
    let mut new_ids = IdCache::new();
    let today = chrono::DateTime::from_timestamp_millis(now_ms).map(|d| d.date_naive()).unwrap_or_default();

    let seed_artists: Vec<&SeedArtist> = taste.seed_artists.iter().take(SEED_ARTISTS).collect();
    let seed_tracks: Vec<&SeedTrack> = taste.seed_tracks.iter().take(SEED_TRACKS).collect();

    // Stage 1: ids.
    let (aids, tres) = futures_util::future::join(
        join_all(seed_artists.iter().map(|s| resolve_artist(dz, cache, s))),
        join_all(seed_tracks.iter().map(|s| resolve_track(dz, s))),
    )
    .await;
    // artists with a Deezer id (index into seed_artists kept)
    let mut artists: Vec<(&SeedArtist, i64)> = Vec::new();
    for (s, id) in seed_artists.iter().zip(aids) {
        if let Some(id) = id {
            new_ids.insert(s.key.clone(), id);
            artists.push((s, id));
        }
    }
    // "Because you liked" seeds: resolved tracks from distinct artists, at most 2.
    let mut because: Vec<(&SeedTrack, DzTrack, i64)> = Vec::new();
    let mut used_artists: HashSet<i64> = HashSet::new();
    for (s, t) in seed_tracks.iter().zip(tres) {
        let Some(t) = t else { continue };
        let Some(aid) = t.artist.as_ref().map(|a| a.id).filter(|i| *i > 0) else { continue };
        if because.len() < 2 && used_artists.insert(aid) {
            because.push((s, t, aid));
        }
    }

    // genres with a Deezer chart
    let mut genres: Vec<(String, u32, f32)> = Vec::new();
    for w in &taste.profile.top_genres {
        let name = canonical_genres(&w.name).into_iter().next().unwrap_or_else(|| w.name.clone());
        if let Some(gid) = deezer_genre_id(&name) {
            if !genres.iter().any(|x| x.1 == gid) {
                genres.push((name, gid, w.weight));
            }
        }
        if genres.len() >= 2 {
            break;
        }
    }

    // Stage 2 (everything independent of each other; the client limits concurrency).
    let tops_f = join_all(artists.iter().map(|(s, id)| artist_top(dz, *id, s, 10)));
    let related_f = join_all(
        artists
            .iter()
            .take(RELATED_SEEDS)
            .map(|(_, id)| dz.list::<DzArtist>(format!("/artist/{id}/related"), vec![("limit", "8".into())])),
    );
    let radio_f = join_all(
        because.iter().map(|(_, _, aid)| dz.list::<DzTrack>(format!("/artist/{aid}/radio"), vec![])),
    );
    let albums_f = join_all(
        artists
            .iter()
            .take(ALBUM_SEEDS)
            .map(|(_, id)| dz.list::<DzAlbum>(format!("/artist/{id}/albums"), vec![("limit", "50".into())])),
    );
    let genre_f = join_all(
        genres.iter().map(|(_, gid, _)| dz.list::<DzTrack>(format!("/chart/{gid}/tracks"), vec![("limit", "25".into())])),
    );
    let (tops, related, radios, albums, genre_charts) = tokio::join!(tops_f, related_f, radio_f, albums_f, genre_f);

    // Stage 3: related artists' top tracks, and album tracks.
    let mut rel_jobs: Vec<(usize, usize, DzArtist)> = Vec::new();
    for (ai, rels) in related.iter().enumerate() {
        let own = artists[ai].0.key.clone();
        for (ri, r) in rels.iter().filter(|r| artist_key(&r.name) != own).take(RELATED_PER_SEED).enumerate() {
            rel_jobs.push((ai, ri, r.clone()));
        }
    }
    struct AlbumPick {
        ai: usize,
        album: DzAlbum,
        fresh: bool,
    }
    let mut picks: Vec<AlbumPick> = Vec::new();
    for (ai, list) in albums.iter().enumerate() {
        let fresh = list
            .iter()
            .filter_map(|a| parse_date(a.release_date.as_deref()?).map(|d| (d, a)))
            .filter(|(d, _)| (today - *d).num_days() <= FRESH_DAYS && (*d - today).num_days() <= 7)
            .max_by_key(|(d, a)| (*d, a.id))
            .map(|(_, a)| a.clone());
        let deep = list
            .iter()
            .filter(|a| fresh.as_ref().map(|f| f.id != a.id).unwrap_or(true))
            .filter(|a| a.record_type.as_deref() == Some("album"))
            .max_by_key(|a| (a.fans.unwrap_or(0), a.id))
            .cloned();
        if let Some(f) = fresh {
            picks.push(AlbumPick { ai, album: f, fresh: true });
        }
        if let Some(d) = deep {
            picks.push(AlbumPick { ai, album: d, fresh: false });
        }
    }
    let rel_tops_f = join_all(rel_jobs.iter().map(|(_, _, r)| dz.list::<DzTrack>(format!("/artist/{}/top", r.id), vec![("limit", "5".into())])));
    let album_tracks_f = join_all(picks.iter().map(|p| dz.list::<DzTrack>(format!("/album/{}/tracks", p.album.id), vec![])));
    let (rel_tops, album_tracks) = tokio::join!(rel_tops_f, album_tracks_f);

    // ── becauseTrack ──
    for (n, ((seed, dzt, _), radio)) in because.iter().zip(&radios).enumerate() {
        let id = format!("because:{}", seed.id);
        let title = format!("Because you liked {}", seed.title);
        g.sections.push(spec(&id, "becauseTrack", title.clone(), Some(seed.artist.clone()), if n == 0 { 10 } else { 22 }));
        for (i, t) in radio.iter().filter(|t| t.id != dzt.id).enumerate() {
            let mut c = mk_cand(t.clone(), &id, i, seed.weight.max(0.3), 1.0, title.clone());
            c.seed_track_id = Some(seed.id);
            c.seed_artist = Some(seed.artist.clone());
            g.cands.push(c);
        }
    }

    // ── similarArtists ──
    for (ai, (seed, _)) in artists.iter().take(RELATED_SEEDS).enumerate() {
        let id = format!("similar:{}", seed.key);
        g.sections.push(spec(
            &id,
            "similarArtists",
            format!("Similar to {}", seed.name),
            Some("Artists in the same orbit".into()),
            if ai == 0 { 20 } else { 55 },
        ));
        for (k, (jai, ri, _)) in rel_jobs.iter().enumerate() {
            if *jai != ai {
                continue;
            }
            for (i, t) in rel_tops[k].iter().enumerate() {
                let mut c = mk_cand(t.clone(), &id, i + ri, seed.weight, 0.9, format!("Similar to {}", seed.name));
                c.seed_artist = Some(seed.name.clone());
                g.cands.push(c);
            }
        }
    }

    // ── moreFrom ──
    g.sections.push(spec(
        "moreFrom",
        "moreFrom",
        "More from artists you love".into(),
        Some("Tracks you may have missed".into()),
        30,
    ));
    for (ai, (seed, _)) in artists.iter().enumerate() {
        // only the artist's own tracks (Deezer lists collaborations under the lead artist)
        let own = tops[ai].iter().filter(|t| t.artist.as_ref().map(|a| artist_key(&a.name) == seed.key).unwrap_or(false));
        for (i, t) in own.enumerate() {
            let mut c = mk_cand(t.clone(), "moreFrom", i + ai, seed.weight, 0.8, format!("More from {}", seed.name));
            c.seed_artist = Some(seed.name.clone());
            g.cands.push(c);
        }
    }

    // ── fresh + deepCuts ──
    g.sections.push(spec("fresh", "fresh", "New from your artists".into(), Some("Releases from the last 12 months".into()), 40));
    g.sections.push(spec(
        "deepCuts",
        "deepCuts",
        "Deep cuts".into(),
        Some("Lesser-known tracks from albums by your artists".into()),
        50,
    ));
    for (p, tracks) in picks.iter().zip(&album_tracks) {
        let (seed, _) = artists[p.ai];
        let album_title = p.album.title.clone().unwrap_or_default();
        let cover = p.album.cover_xl.clone().or_else(|| p.album.cover_big.clone());
        if p.fresh {
            for (i, t) in tracks.iter().enumerate() {
                let mut c = mk_cand(t.clone(), "fresh", i, seed.weight, 0.9, format!("New from {}", seed.name));
                c.bonus = 0.1;
                c.album_title = Some(album_title.clone());
                c.cover = cover.clone();
                c.seed_artist = Some(seed.name.clone());
                g.cands.push(c);
            }
        } else {
            let known: HashSet<i64> = tops[p.ai].iter().map(|t| t.id).collect();
            let mut deep: Vec<&DzTrack> =
                tracks.iter().filter(|t| !known.contains(&t.id) && t.duration.unwrap_or(0) >= 60).collect();
            // least popular first = deepest cuts
            deep.sort_by_key(|t| (t.rank.unwrap_or(0), t.id));
            for (i, t) in deep.into_iter().enumerate() {
                let mut c = mk_cand(
                    t.clone(),
                    "deepCuts",
                    i,
                    seed.weight,
                    0.7,
                    format!("Deep cut from {}", if album_title.is_empty() { &seed.name } else { &album_title }),
                );
                c.album_title = Some(album_title.clone());
                c.cover = cover.clone();
                c.seed_artist = Some(seed.name.clone());
                g.cands.push(c);
            }
        }
    }

    // ── genre ──
    for (n, ((name, _, weight), chart)) in genres.iter().zip(&genre_charts).enumerate() {
        let id = format!("genre:{}", name.to_lowercase());
        g.sections.push(spec(&id, "genre", format!("Popular in {name}"), Some("Because of what you listen to".into()), 60 + n as u32));
        for (i, t) in chart.iter().enumerate() {
            g.cands.push(mk_cand(t.clone(), &id, i, weight.max(0.3), 0.7, format!("Popular in {name}")));
        }
    }

    (g, new_ids)
}

/// Empty library: the Deezer chart as a single "fresh" section.
pub async fn gather_chart(dz: &Dz) -> Gathered {
    let chart: Vec<DzTrack> = dz.list("/chart/0/tracks", vec![("limit", "30".into())]).await;
    let mut g = Gathered::default();
    g.sections.push(spec("fresh", "fresh", "Trending now".into(), Some("Popular on Deezer right now".into()), 40));
    for (i, t) in chart.into_iter().enumerate() {
        g.cands.push(mk_cand(t, "fresh", i, 0.5, 1.0, "Trending on Deezer".into()));
    }
    g
}
