//! Taste profile: artist / genre / track affinity from plays, favorites and library presence.

use std::collections::HashMap;

use super::assemble::is_variant_title;
use super::names::{artist_key, canonical_genres, primary_display};
use crate::db::Db;
use crate::error::AppResult;
use crate::models::{TasteProfile, TrackId, WeightedName};

pub const HALF_LIFE_DAYS: f64 = 30.0;
pub const FAVORITE_BONUS: f64 = 3.0;
pub const LIBRARY_PER_TRACK: f64 = 0.3;
pub const LIBRARY_CAP: f64 = 3.0;
pub const SKIP_WEIGHT: f64 = -0.6;
/// Fewer qualifying plays than this => cold start (seed from favorites + library).
pub const COLD_START_PLAYS: usize = 15;
const DAY_MS: f64 = 86_400_000.0;

#[derive(Debug, Clone)]
pub struct LibTrack {
    pub id: TrackId,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub isrc: Option<String>,
    pub favorite: bool,
    pub duration_ms: u64,
    pub added_at: i64,
}

#[derive(Debug, Clone)]
pub struct PlayRow {
    pub track_id: TrackId,
    pub started_at: i64,
    pub listened_ms: u64,
    pub completed: bool,
    pub skipped: bool,
}

#[derive(Debug, Clone)]
pub struct SeedArtist {
    pub key: String,
    pub name: String,
    pub weight: f32,
}

#[derive(Debug, Clone)]
pub struct SeedTrack {
    pub id: TrackId,
    pub title: String,
    pub artist: String,
    pub isrc: Option<String>,
    pub weight: f32,
}

#[derive(Debug, Clone)]
pub struct Taste {
    pub profile: TasteProfile,
    pub seed_artists: Vec<SeedArtist>,
    pub seed_tracks: Vec<SeedTrack>,
    pub qualifying_plays: usize,
    pub cold_start: bool,
    /// The user listens to live/remix/etc. versions, so do not filter them out.
    pub allow_variants: bool,
}

pub fn load(db: &Db) -> AppResult<(Vec<LibTrack>, Vec<PlayRow>)> {
    db.with(|c| {
        let mut st =
            c.prepare("SELECT id, title, artist, album, genre, isrc, favorite, duration_ms, added_at FROM tracks")?;
        let tracks = st
            .query_map([], |r| {
                Ok(LibTrack {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    genre: r.get(4)?,
                    isrc: r.get(5)?,
                    favorite: r.get::<_, i64>(6)? != 0,
                    duration_ms: r.get::<_, i64>(7)?.max(0) as u64,
                    added_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut st = c.prepare("SELECT track_id, started_at, listened_ms, completed, skipped FROM plays")?;
        let plays = st
            .query_map([], |r| {
                Ok(PlayRow {
                    track_id: r.get(0)?,
                    started_at: r.get(1)?,
                    listened_ms: r.get::<_, i64>(2)?.max(0) as u64,
                    completed: r.get::<_, i64>(3)? != 0,
                    skipped: r.get::<_, i64>(4)? != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((tracks, plays))
    })
}

/// Exponential decay with a 30 day half-life (1.0 for plays in the future / now).
pub fn decay(age_ms: i64) -> f64 {
    let days = (age_ms.max(0) as f64) / DAY_MS;
    0.5f64.powf(days / HALF_LIFE_DAYS)
}

/// completed = 1, partial = listened/duration, skipped = -0.6.
pub fn play_weight(p: &PlayRow, duration_ms: u64) -> f64 {
    if p.skipped {
        SKIP_WEIGHT
    } else if p.completed {
        1.0
    } else if duration_ms == 0 {
        0.5
    } else {
        (p.listened_ms as f64 / duration_ms as f64).clamp(0.0, 1.0)
    }
}

fn normalise(raw: HashMap<String, (String, f64)>, limit: usize) -> Vec<WeightedName> {
    let mut v: Vec<(String, String, f64)> =
        raw.into_iter().map(|(k, (n, w))| (k, n, w)).filter(|x| x.2 > 0.0).collect();
    v.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let max = v.first().map(|x| x.2).unwrap_or(1.0);
    v.into_iter().take(limit).map(|(_, name, w)| WeightedName { name, weight: (w / max) as f32 }).collect()
}

pub fn build(tracks: &[LibTrack], plays: &[PlayRow], now: i64) -> Taste {
    let by_id: HashMap<TrackId, &LibTrack> = tracks.iter().map(|t| (t.id, t)).collect();

    // key -> (display name, raw score)
    let mut artists: HashMap<String, (String, f64)> = HashMap::new();
    let mut genres: HashMap<String, (String, f64)> = HashMap::new();
    let mut track_score: HashMap<TrackId, f64> = HashMap::new();
    let mut lib_count: HashMap<String, f64> = HashMap::new();
    let mut lib_genre_count: HashMap<String, f64> = HashMap::new();
    let mut qualifying = 0usize;
    let mut considered = 0u32;

    for t in tracks {
        let key = artist_key(&t.artist);
        if key.is_empty() {
            continue;
        }
        artists.entry(key.clone()).or_insert_with(|| (primary_display(&t.artist), 0.0));
        *lib_count.entry(key.clone()).or_default() += LIBRARY_PER_TRACK;
        let genre_list = t.genre.as_deref().map(canonical_genres).unwrap_or_default();
        for g in &genre_list {
            genres.entry(g.to_lowercase()).or_insert_with(|| (g.clone(), 0.0));
            *lib_genre_count.entry(g.to_lowercase()).or_default() += LIBRARY_PER_TRACK;
        }
        let mut ts = 0.0;
        if t.favorite {
            ts += 2.0;
            if let Some(e) = artists.get_mut(&key) {
                e.1 += FAVORITE_BONUS;
            }
            for g in &genre_list {
                if let Some(e) = genres.get_mut(&g.to_lowercase()) {
                    e.1 += FAVORITE_BONUS;
                }
            }
        }
        // a freshly added track counts as a little interest, fading like a play
        ts += 0.15 * decay(now - t.added_at);
        track_score.insert(t.id, ts);
    }
    for (k, c) in lib_count {
        if let Some(e) = artists.get_mut(&k) {
            e.1 += c.min(LIBRARY_CAP);
        }
    }
    for (k, c) in lib_genre_count {
        if let Some(e) = genres.get_mut(&k) {
            e.1 += c.min(LIBRARY_CAP);
        }
    }

    for p in plays {
        let Some(t) = by_id.get(&p.track_id) else { continue };
        considered += 1;
        let w = play_weight(p, t.duration_ms);
        if !p.skipped && (p.completed || w >= 0.5) {
            qualifying += 1;
        }
        let v = w * decay(now - p.started_at);
        if let Some(e) = artists.get_mut(&artist_key(&t.artist)) {
            e.1 += v;
        }
        for g in t.genre.as_deref().map(canonical_genres).unwrap_or_default() {
            if let Some(e) = genres.get_mut(&g.to_lowercase()) {
                e.1 += v;
            }
        }
        *track_score.entry(t.id).or_default() += v;
    }

    let top_artists = normalise(artists, 12);
    let top_genres = normalise(genres, 8);
    let favorites = tracks.iter().filter(|t| t.favorite).count() as u32;

    let mut ts: Vec<(TrackId, f64)> = track_score.into_iter().filter(|x| x.1 > 0.0).collect();
    ts.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let tmax = ts.first().map(|x| x.1).unwrap_or(1.0);
    let seed_tracks: Vec<SeedTrack> = ts
        .into_iter()
        .take(8)
        .filter_map(|(id, s)| {
            let t = by_id.get(&id)?;
            Some(SeedTrack {
                id,
                title: t.title.clone(),
                artist: primary_display(&t.artist),
                isrc: t.isrc.clone().filter(|i| !i.trim().is_empty()),
                weight: (s / tmax) as f32,
            })
        })
        .collect();

    let seed_artists = top_artists
        .iter()
        .map(|w| SeedArtist { key: artist_key(&w.name), name: w.name.clone(), weight: w.weight })
        .collect();

    let variants = tracks.iter().filter(|t| is_variant_title(&t.title)).count();
    let allow_variants = tracks.len() >= 5 && variants * 10 >= tracks.len();

    Taste {
        profile: TasteProfile { top_artists, top_genres, plays_considered: considered, favorites_considered: favorites },
        seed_artists,
        seed_tracks,
        qualifying_plays: qualifying,
        cold_start: qualifying < COLD_START_PLAYS,
        allow_variants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const DAY: i64 = 86_400_000;

    fn lt(id: i64, title: &str, artist: &str, genre: Option<&str>, fav: bool) -> LibTrack {
        LibTrack {
            id,
            title: title.into(),
            artist: artist.into(),
            album: None,
            genre: genre.map(Into::into),
            isrc: None,
            favorite: fav,
            duration_ms: 200_000,
            added_at: NOW - 400 * DAY,
        }
    }
    fn play(id: i64, days_ago: i64, completed: bool, skipped: bool, listened: u64) -> PlayRow {
        PlayRow { track_id: id, started_at: NOW - days_ago * DAY, listened_ms: listened, completed, skipped }
    }
    fn weight_of(t: &Taste, name: &str) -> f32 {
        t.profile.top_artists.iter().find(|a| a.name == name).map(|a| a.weight).unwrap_or(0.0)
    }

    #[test]
    fn decay_halves_every_30_days() {
        assert!((decay(0) - 1.0).abs() < 1e-9);
        assert!((decay(30 * DAY) - 0.5).abs() < 1e-9);
        assert!((decay(60 * DAY) - 0.25).abs() < 1e-9);
        assert!((decay(-5 * DAY) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn play_weights() {
        assert_eq!(play_weight(&play(1, 0, true, false, 200_000), 200_000), 1.0);
        assert_eq!(play_weight(&play(1, 0, false, false, 50_000), 200_000), 0.25);
        assert_eq!(play_weight(&play(1, 0, false, true, 3_000), 200_000), -0.6);
    }

    #[test]
    fn recent_plays_beat_old_plays() {
        let tracks = vec![lt(1, "a", "Recent", None, false), lt(2, "b", "Old", None, false)];
        let mut plays = vec![];
        for _ in 0..5 {
            plays.push(play(1, 1, true, false, 200_000));
            plays.push(play(2, 120, true, false, 200_000));
        }
        let t = build(&tracks, &plays, NOW);
        assert_eq!(t.profile.top_artists[0].name, "Recent");
        assert!(weight_of(&t, "Old") < 0.2, "{}", weight_of(&t, "Old"));
        assert_eq!(t.profile.top_artists[0].weight, 1.0);
    }

    #[test]
    fn skips_are_negative() {
        let tracks = vec![lt(1, "a", "Loved", None, false), lt(2, "b", "Skipped", None, false)];
        let mut plays = vec![];
        for _ in 0..4 {
            plays.push(play(1, 2, true, false, 200_000));
            plays.push(play(2, 2, false, true, 1_000));
        }
        // the skipped artist's plays are net negative, only library presence (0.3) is left
        let t = build(&tracks, &plays, NOW);
        assert!(weight_of(&t, "Skipped") < 0.1);
        assert!(weight_of(&t, "Loved") > 0.9);
    }

    #[test]
    fn favorites_add_bonus() {
        let tracks = vec![lt(1, "a", "Fav", None, true), lt(2, "b", "Plain", None, false)];
        let t = build(&tracks, &[], NOW);
        assert_eq!(t.profile.favorites_considered, 1);
        assert_eq!(t.profile.top_artists[0].name, "Fav");
        // (3 + 0.3) vs 0.3
        assert!((weight_of(&t, "Plain") - 0.3 / 3.3).abs() < 1e-3);
        assert_eq!(t.seed_tracks[0].id, 1);
    }

    #[test]
    fn messy_artists_merge_and_genres_normalise() {
        let tracks = vec![
            lt(1, "a", "ヨルシカ / n-buna", Some("J-Pop"), false),
            lt(2, "b", "ヨルシカ", Some("jpop"), false),
            lt(3, "c", "Ado feat. X", Some("J Pop"), false),
        ];
        let t = build(&tracks, &[], NOW);
        assert_eq!(t.profile.top_artists.len(), 2);
        assert_eq!(t.profile.top_artists[0].name, "ヨルシカ");
        assert_eq!(t.profile.top_genres.len(), 1);
        assert_eq!(t.profile.top_genres[0].name, "J-Pop");
    }

    #[test]
    fn cold_start_threshold() {
        let tracks = vec![lt(1, "a", "A", None, false)];
        let few: Vec<_> = (0..14).map(|_| play(1, 1, true, false, 200_000)).collect();
        assert!(build(&tracks, &few, NOW).cold_start);
        let many: Vec<_> = (0..15).map(|_| play(1, 1, true, false, 200_000)).collect();
        let t = build(&tracks, &many, NOW);
        assert!(!t.cold_start);
        assert_eq!(t.profile.plays_considered, 15);
        // skips do not count as qualifying
        let skips: Vec<_> = (0..20).map(|_| play(1, 1, false, true, 1_000)).collect();
        assert!(build(&tracks, &skips, NOW).cold_start);
    }

    #[test]
    fn empty_library_has_no_seeds() {
        let t = build(&[], &[], NOW);
        assert!(t.cold_start && t.seed_artists.is_empty() && t.seed_tracks.is_empty());
    }
}
