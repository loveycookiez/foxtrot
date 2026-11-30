//! Radio: local similarity mix and online (Deezer) suggestions.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde::Deserialize;

use super::tracks::{self, normalize_title, primary_artist};
use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{SuggestedTrack, Track, TrackId};

const WINDOW_MS: i64 = 30 * 60 * 1000;

/// Tiny xorshift RNG (no external dependency needed for jitter/shuffle).
struct Rng(u64);
impl Rng {
    fn new() -> Self {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Rng(n | 1)
    }
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn co_listened(db: &Db, seed: TrackId) -> AppResult<HashSet<TrackId>> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT DISTINCT p2.track_id FROM plays p1
             JOIN plays p2 ON p2.started_at BETWEEN p1.started_at - ?2 AND p1.started_at + ?2
             WHERE p1.track_id = ?1 AND p2.track_id <> ?1",
        )?;
        let rows = st.query_map(rusqlite::params![seed, WINDOW_MS], |r| r.get::<_, TrackId>(0))?;
        Ok(rows.collect::<Result<HashSet<_>, _>>()?)
    })
}

fn score(seed: &Track, t: &Track, co: &HashSet<TrackId>, rng: &mut Rng) -> f64 {
    let mut s = 0.0;
    if t.artist.eq_ignore_ascii_case(&seed.artist) {
        s += 3.0;
    }
    if let (Some(a), Some(b)) = (&seed.album_artist, &t.album_artist) {
        if !a.is_empty() && a.eq_ignore_ascii_case(b) {
            s += 1.0;
        }
    }
    if let (Some(a), Some(b)) = (&seed.genre, &t.genre) {
        if !a.is_empty() && a.eq_ignore_ascii_case(b) {
            s += 2.0;
        }
    }
    if let (Some(a), Some(b)) = (seed.year, t.year) {
        if (a - b).abs() <= 3 {
            s += 1.0;
        }
    }
    if co.contains(&t.id) {
        s += 2.0;
    }
    if t.favorite {
        s += 1.0;
    }
    s + rng.next_f64() * 1.5
}

/// Reorder so that no artist appears more than twice in a row (best effort).
fn spread_artists(mut pool: Vec<Track>, mut out: Vec<Track>, limit: usize) -> Vec<Track> {
    while out.len() < limit && !pool.is_empty() {
        let n = out.len();
        let blocked = if n >= 2 && out[n - 1].artist.eq_ignore_ascii_case(&out[n - 2].artist) {
            Some(out[n - 1].artist.to_lowercase())
        } else {
            None
        };
        let idx = pool
            .iter()
            .position(|t| blocked.as_ref().map(|b| &t.artist.to_lowercase() != b).unwrap_or(true))
            .unwrap_or(0);
        out.push(pool.remove(idx));
    }
    out
}

pub fn from_track(db: &Db, seed_id: TrackId, limit: u32) -> AppResult<Vec<Track>> {
    let seed = tracks::get(db, seed_id)?;
    let limit = (limit.max(1)) as usize;
    let co = co_listened(db, seed_id)?;
    let all = tracks::list(db, &Default::default())?;
    let mut rng = Rng::new();
    let mut scored: Vec<(f64, Track)> =
        all.into_iter().filter(|t| t.id != seed_id).map(|t| (score(&seed, &t, &co, &mut rng), t)).collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let pool: Vec<Track> = scored.into_iter().map(|(_, t)| t).collect();
    Ok(spread_artists(pool, vec![seed], limit))
}

// ───────────────────────── Deezer ─────────────────────────

#[derive(Deserialize)]
struct Page<T> {
    #[serde(default = "Vec::new")]
    data: Vec<T>,
}
#[derive(Deserialize, Clone)]
struct DzArtist {
    id: i64,
    #[serde(default)]
    name: String,
}
#[derive(Deserialize)]
struct DzAlbum {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    cover_xl: Option<String>,
    #[serde(default)]
    cover_big: Option<String>,
}
#[derive(Deserialize)]
struct DzTrack {
    #[serde(default)]
    title: String,
    #[serde(default)]
    duration: Option<u64>,
    #[serde(default)]
    isrc: Option<String>,
    artist: Option<DzArtist>,
    album: Option<DzAlbum>,
}

async fn dz_get<T: for<'de> Deserialize<'de>>(client: &reqwest::Client, url: &str, q: &[(&str, String)]) -> AppResult<T> {
    let r = client.get(url).query(q).send().await?.error_for_status()?;
    Ok(r.json::<T>().await?)
}

async fn top_tracks(client: &reqwest::Client, artist: &DzArtist, n: u32) -> Vec<SuggestedTrack> {
    let url = format!("https://api.deezer.com/artist/{}/top", artist.id);
    match dz_get::<Page<DzTrack>>(client, &url, &[("limit", n.to_string())]).await {
        Ok(p) => p
            .data
            .into_iter()
            .map(|t| SuggestedTrack {
                title: t.title,
                artist: t.artist.map(|a| a.name).filter(|n| !n.is_empty()).unwrap_or_else(|| artist.name.clone()),
                album: t.album.as_ref().and_then(|a| a.title.clone()),
                duration_ms: t.duration.map(|d| d * 1000),
                cover_url: t.album.and_then(|a| a.cover_xl.or(a.cover_big)),
                isrc: t.isrc.filter(|i| !i.is_empty()),
                library_track_id: None,
            })
            .collect(),
        Err(e) => {
            log::debug!("deezer top failed: {e}");
            vec![]
        }
    }
}

/// Online suggestions for the seed's artist: their top tracks plus top tracks of related
/// artists. Never holds the DB lock across awaits.
pub async fn suggestions(db: &Db, seed_id: TrackId, limit: u32) -> AppResult<Vec<SuggestedTrack>> {
    let seed = tracks::get(db, seed_id)?;
    let limit = limit.clamp(1, 100) as usize;
    let client = reqwest::Client::builder()
        .user_agent("Foxtrot/0.1 (local music player)")
        .timeout(Duration::from_secs(15))
        .build()?;

    let main_name = primary_artist(&seed.artist);
    let search_name = seed.artist.split([',', '&', ';']).next().unwrap_or(&seed.artist).trim().to_string();
    let found: Page<DzArtist> =
        dz_get(&client, "https://api.deezer.com/search/artist", &[("q", search_name.clone()), ("limit", "5".into())]).await?;
    let artist = found
        .data
        .iter()
        .find(|a| primary_artist(&a.name) == main_name)
        .or_else(|| found.data.first())
        .cloned()
        .ok_or_else(|| AppError::NotFound(format!("artist {search_name} on Deezer")))?;

    let related: Page<DzArtist> =
        dz_get(&client, &format!("https://api.deezer.com/artist/{}/related", artist.id), &[("limit", "12".into())])
            .await
            .unwrap_or(Page { data: vec![] });

    let per_artist = ((limit as u32 / 4).max(3)).min(10);
    let seed_top = top_tracks(&client, &artist, per_artist.max(5));
    let rel_tops = futures_util::future::join_all(related.data.iter().take(10).map(|a| top_tracks(&client, a, per_artist)));
    let (seed_top, rel_tops) = futures_util::future::join(seed_top, rel_tops).await;

    // seed artist first, then round-robin over related artists
    let mut ordered: Vec<SuggestedTrack> = Vec::new();
    ordered.extend(seed_top.into_iter().take(limit / 4 + 1));
    let mut idx = 0;
    loop {
        let mut any = false;
        for list in &rel_tops {
            if let Some(t) = list.get(idx) {
                ordered.push(t.clone());
                any = true;
            }
        }
        if !any {
            break;
        }
        idx += 1;
    }

    // dedup, drop the seed itself, mark library matches (one library snapshot, lock released)
    let lib: HashMap<(String, String), TrackId> = db.with(|c| {
        let mut st = c.prepare("SELECT id, title, artist FROM tracks")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, TrackId>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        let mut m = HashMap::new();
        for r in rows {
            let (id, t, a) = r?;
            m.entry((normalize_title(&t), primary_artist(&a))).or_insert(id);
        }
        Ok(m)
    })?;
    let seed_key = (normalize_title(&seed.title), main_name);
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for mut s in ordered {
        let key = (normalize_title(&s.title), primary_artist(&s.artist));
        if key.0.is_empty() || key == seed_key || !seen.insert(key.clone()) {
            continue;
        }
        s.library_track_id = lib.get(&key).copied();
        out.push(s);
        if out.len() >= limit {
            break;
        }
    }
    let _ = now_ms();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NewTrack;

    #[test]
    fn local_radio_seed_first_and_spread() {
        let db = Db::open_in_memory().unwrap();
        let mut ids = vec![];
        for i in 0..12 {
            let artist = if i < 8 { "Same" } else { "Other" };
            ids.push(
                tracks::insert(&db, &NewTrack { title: format!("T{i}"), artist: artist.into(), path: format!("p{i}"), format: "mp3".into(), ..Default::default() }).unwrap(),
            );
        }
        let r = from_track(&db, ids[0], 10).unwrap();
        assert_eq!(r[0].id, ids[0]);
        assert_eq!(r.len(), 10);
        assert_eq!(r.iter().filter(|t| t.id == ids[0]).count(), 1);
        for w in r.windows(3) {
            let all_same = w.iter().all(|t| t.artist == w[0].artist);
            assert!(!all_same, "more than 2 same-artist in a row");
        }
    }
}
