//! Play history and listening statistics. All bucketing uses the local time zone.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::params;

use super::tracks;
use crate::db::Db;
use crate::error::{now_ms, AppResult};
use crate::models::*;

/// SHARED (player): insert a row into `plays` and update the track's play_count /
/// skip_count / last_played. Ignore records with listened_ms < 5000 unless skipped.
pub fn record_play(db: &Db, rec: &PlayRecord) -> AppResult<()> {
    if rec.listened_ms < 5000 && !rec.skipped {
        return Ok(());
    }
    db.tx(|tx| {
        let exists: i64 = tx.query_row("SELECT COUNT(*) FROM tracks WHERE id = ?1", [rec.track_id], |r| r.get(0))?;
        if exists == 0 {
            return Ok(());
        }
        tx.execute(
            "INSERT INTO plays (track_id, started_at, listened_ms, completed, skipped, context)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![rec.track_id, rec.started_at, rec.listened_ms as i64, rec.completed as i64, rec.skipped as i64, rec.context],
        )?;
        if rec.completed {
            tx.execute(
                "UPDATE tracks SET play_count = play_count + 1, last_played = ?1 WHERE id = ?2",
                params![rec.started_at, rec.track_id],
            )?;
        }
        if rec.skipped {
            tx.execute("UPDATE tracks SET skip_count = skip_count + 1 WHERE id = ?1", [rec.track_id])?;
        }
        Ok(())
    })
}

fn local_dt(ms: i64) -> chrono::DateTime<Local> {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(|| Local.timestamp_millis_opt(0).unwrap())
}

fn local_midnight_ms(d: NaiveDate) -> i64 {
    let ndt = d.and_hms_opt(0, 0, 0).unwrap();
    Local
        .from_local_datetime(&ndt)
        .earliest()
        .or_else(|| Local.from_local_datetime(&(ndt + Duration::hours(1))).earliest())
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

/// (current streak, longest streak) from a set of days with plays. The current streak ends
/// today, or yesterday if nothing has been played yet today (the streak is still alive).
pub fn streaks(days: &BTreeSet<NaiveDate>, today: NaiveDate) -> (u32, u32) {
    let mut longest = 0u32;
    let mut run = 0u32;
    let mut prev: Option<NaiveDate> = None;
    for d in days {
        run = match prev {
            Some(p) if *d - p == Duration::days(1) => run + 1,
            _ => 1,
        };
        longest = longest.max(run);
        prev = Some(*d);
    }
    let mut cur = 0u32;
    let mut d = if days.contains(&today) { today } else { today - Duration::days(1) };
    while days.contains(&d) {
        cur += 1;
        d -= Duration::days(1);
    }
    (cur, longest)
}

pub fn overview(db: &Db, range: StatsRange) -> AppResult<StatsOverview> {
    let today = Local::now().date_naive();
    let start_day: Option<NaiveDate> = match range {
        StatsRange::Week => Some(today - Duration::days(6)),
        StatsRange::Month => Some(today - Duration::days(29)),
        StatsRange::Year => Some(today - Duration::days(364)),
        StatsRange::AllTime => None,
    };
    let start_ms = start_day.map(local_midnight_ms).unwrap_or(0);

    struct P {
        track_id: TrackId,
        started_at: i64,
        listened: u64,
        completed: bool,
        skipped: bool,
        artist: String,
        genre: Option<String>,
        cover: Option<String>,
    }
    let plays: Vec<P> = db.with(|c| {
        let mut st = c.prepare(
            "SELECT p.track_id, p.started_at, p.listened_ms, p.completed, p.skipped, t.artist, t.genre, t.cover_path
             FROM plays p JOIN tracks t ON t.id = p.track_id WHERE p.started_at >= ?1 ORDER BY p.started_at",
        )?;
        let rows = st.query_map([start_ms], |r| {
            Ok(P {
                track_id: r.get(0)?,
                started_at: r.get(1)?,
                listened: r.get::<_, i64>(2)?.max(0) as u64,
                completed: r.get::<_, i64>(3)? != 0,
                skipped: r.get::<_, i64>(4)? != 0,
                artist: r.get(5)?,
                genre: r.get(6)?,
                cover: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })?;

    let mut total_listened = 0u64;
    let mut total_plays = 0u32;
    let mut total_skips = 0u32;
    let mut by_hour = vec![0u64; 24];
    let mut by_weekday = vec![0u64; 7];
    let mut day_map: HashMap<NaiveDate, (u64, u32)> = HashMap::new();
    let mut track_agg: HashMap<TrackId, (u32, u64)> = HashMap::new();
    let mut artist_agg: HashMap<String, (u32, u64, HashMap<String, u32>)> = HashMap::new();
    let mut genre_agg: HashMap<String, u32> = HashMap::new();
    let mut first_day: Option<NaiveDate> = None;

    for p in &plays {
        let dt = local_dt(p.started_at);
        let day = dt.date_naive();
        first_day = Some(first_day.map_or(day, |f| f.min(day)));
        total_listened += p.listened;
        by_hour[dt.hour() as usize] += p.listened;
        by_weekday[dt.weekday().num_days_from_monday() as usize] += p.listened;
        let e = day_map.entry(day).or_default();
        e.0 += p.listened;
        if p.skipped {
            total_skips += 1;
        }
        if p.completed {
            total_plays += 1;
            e.1 += 1;
        }
        let t = track_agg.entry(p.track_id).or_default();
        let a = artist_agg.entry(p.artist.clone()).or_default();
        t.1 += p.listened;
        a.1 += p.listened;
        if p.completed {
            t.0 += 1;
            a.0 += 1;
            if let Some(cv) = &p.cover {
                *a.2.entry(cv.clone()).or_default() += 1;
            }
            if let Some(g) = p.genre.as_deref().map(str::trim).filter(|g| !g.is_empty()) {
                *genre_agg.entry(g.to_string()).or_default() += 1;
            }
        }
    }

    // top tracks
    let mut tops: Vec<(TrackId, u32, u64)> = track_agg.iter().map(|(k, v)| (*k, v.0, v.1)).collect();
    tops.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    tops.truncate(10);
    let ids: Vec<TrackId> = tops.iter().map(|t| t.0).collect();
    let mut tmap: HashMap<TrackId, Track> = tracks::get_many(db, &ids)?.into_iter().map(|t| (t.id, t)).collect();
    let top_tracks: Vec<TrackStat> = tops
        .iter()
        .filter_map(|(id, plays, ms)| tmap.remove(id).map(|track| TrackStat { track, plays: *plays, listened_ms: *ms }))
        .collect();

    let mut arts: Vec<ArtistStat> = artist_agg
        .iter()
        .map(|(name, (pl, ms, covers))| ArtistStat {
            artist: name.clone(),
            plays: *pl,
            listened_ms: *ms,
            cover_path: covers.iter().max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0))).map(|(k, _)| k.clone()),
        })
        .collect();
    arts.sort_by(|a, b| b.plays.cmp(&a.plays).then(b.listened_ms.cmp(&a.listened_ms)).then(a.artist.cmp(&b.artist)));
    let unique_artists = arts.len() as u32;
    arts.truncate(10);

    let mut genres: Vec<(String, u32)> = genre_agg.into_iter().collect();
    genres.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    genres.truncate(10);

    // daily series
    let series_start = match (start_day, first_day) {
        (Some(s), _) => s,
        (None, Some(f)) => f.max(today - Duration::days(364)),
        (None, None) => today,
    };
    let mut by_day = Vec::new();
    let mut d = series_start;
    while d <= today {
        let (ms, pl) = day_map.get(&d).copied().unwrap_or_default();
        by_day.push(DayStat { date: d.format("%Y-%m-%d").to_string(), listened_ms: ms, plays: pl });
        d += Duration::days(1);
    }

    // streaks over all history
    let day_strs: Vec<String> = db.with(|c| {
        let mut st = c.prepare("SELECT DISTINCT date(started_at/1000, 'unixepoch', 'localtime') FROM plays")?;
        let rows = st.query_map([], |r| r.get::<_, Option<String>>(0))?;
        Ok(rows.filter_map(|r| r.ok().flatten()).collect())
    })?;
    let days: BTreeSet<NaiveDate> = day_strs.iter().filter_map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).collect();
    let (current_streak_days, longest_streak_days) = streaks(&days, today);

    let (library_track_count, library_duration_ms): (i64, i64) = db.with(|c| {
        Ok(c.query_row("SELECT COUNT(*), COALESCE(SUM(duration_ms),0) FROM tracks", [], |r| Ok((r.get(0)?, r.get(1)?)))?)
    })?;

    Ok(StatsOverview {
        range,
        total_listened_ms: total_listened,
        total_plays,
        total_skips,
        unique_tracks: track_agg.len() as u32,
        unique_artists,
        top_tracks,
        top_artists: arts,
        top_genres: genres,
        by_hour,
        by_weekday,
        by_day,
        current_streak_days,
        longest_streak_days,
        library_track_count: library_track_count as u32,
        library_duration_ms: library_duration_ms.max(0) as u64,
    })
}

pub fn history(db: &Db, limit: u32, offset: u32) -> AppResult<Vec<HistoryItem>> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT {}, p.started_at, p.listened_ms, p.completed, p.skipped
             FROM plays p JOIN tracks t ON t.id = p.track_id
             ORDER BY p.started_at DESC, p.id DESC LIMIT ?1 OFFSET ?2",
            tracks::COLS
        ))?;
        let rows = st.query_map(params![limit as i64, offset as i64], |r| {
            Ok(HistoryItem {
                track: tracks::row_to_track(r)?,
                played_at: r.get(tracks::N_COLS)?,
                listened_ms: r.get::<_, i64>(tracks::N_COLS + 1)?.max(0) as u64,
                completed: r.get::<_, i64>(tracks::N_COLS + 2)? != 0,
                skipped: r.get::<_, i64>(tracks::N_COLS + 3)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

pub fn clear_history(db: &Db) -> AppResult<()> {
    db.tx(|tx| {
        tx.execute("DELETE FROM plays", [])?;
        tx.execute("UPDATE tracks SET play_count = 0, skip_count = 0, last_played = NULL", [])?;
        Ok(())
    })
}

#[allow(dead_code)]
fn _now() -> i64 {
    now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NewTrack;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn streak_math() {
        let days: BTreeSet<_> = ["2024-01-01", "2024-01-02", "2024-01-03", "2024-01-10", "2024-01-11"].iter().map(|s| d(s)).collect();
        assert_eq!(streaks(&days, d("2024-01-11")), (2, 3));
        assert_eq!(streaks(&days, d("2024-01-12")), (2, 3)); // yesterday still counts
        assert_eq!(streaks(&days, d("2024-01-14")), (0, 3));
        assert_eq!(streaks(&BTreeSet::new(), d("2024-01-14")), (0, 0));
    }

    #[test]
    fn record_and_overview() {
        let db = Db::open_in_memory().unwrap();
        let id = tracks::insert(&db, &NewTrack { title: "T".into(), artist: "A".into(), path: "x".into(), genre: Some("Rock".into()), format: "mp3".into(), ..Default::default() }).unwrap();
        let now = now_ms();
        let rec = |listened, completed, skipped| PlayRecord { track_id: id, started_at: now, listened_ms: listened, completed, skipped, context: None };
        record_play(&db, &rec(1000, false, false)).unwrap(); // ignored
        record_play(&db, &rec(200_000, true, false)).unwrap();
        record_play(&db, &rec(2000, false, true)).unwrap();
        let t = tracks::get(&db, id).unwrap();
        assert_eq!((t.play_count, t.skip_count), (1, 1));
        let o = overview(&db, StatsRange::Week).unwrap();
        assert_eq!((o.total_plays, o.total_skips, o.unique_tracks), (1, 1, 1));
        assert_eq!(o.by_day.len(), 7);
        assert_eq!(o.by_hour.len(), 24);
        assert_eq!(o.current_streak_days, 1);
        assert_eq!(o.top_genres, vec![("Rock".to_string(), 1)]);
        assert_eq!(history(&db, 10, 0).unwrap().len(), 2);
        let all = overview(&db, StatsRange::AllTime).unwrap();
        assert_eq!(all.by_day.len(), 1);
        clear_history(&db).unwrap();
        assert_eq!(tracks::get(&db, id).unwrap().play_count, 0);
    }
}
