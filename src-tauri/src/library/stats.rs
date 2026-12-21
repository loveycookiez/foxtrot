//! Play history and listening statistics. All bucketing uses the local time zone.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::params;

use super::tracks;
use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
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

/// Parse a "YYYY-MM-DD" local date.
pub fn parse_day(s: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| AppError::Invalid(format!("not a date (YYYY-MM-DD): {s}")))
}

/// Resolve the optional explicit `from`/`to` pair of a stats command. Both ends are inclusive local
/// dates; either may be omitted (open ended). Returns `None` when neither is given.
pub fn parse_bounds(from: Option<&str>, to: Option<&str>) -> AppResult<Option<(Option<NaiveDate>, Option<NaiveDate>)>> {
    let f = from.filter(|s| !s.trim().is_empty()).map(parse_day).transpose()?;
    let t = to.filter(|s| !s.trim().is_empty()).map(parse_day).transpose()?;
    if let (Some(f), Some(t)) = (f, t) {
        if f > t {
            return Err(AppError::Invalid("`from` is after `to`".into()));
        }
    }
    Ok(if f.is_none() && t.is_none() { None } else { Some((f, t)) })
}

pub fn overview(db: &Db, range: StatsRange) -> AppResult<StatsOverview> {
    overview_between(db, range, None)
}

/// Like `overview`, but with an explicit inclusive local date range instead of the rolling window.
/// `bounds` is `(from, to)`; a missing end is open. The daily series covers the range (capped at today).
/// With explicit bounds the longest streak is the longest one *inside* the range.
pub fn overview_between(db: &Db, range: StatsRange, bounds: Option<(Option<NaiveDate>, Option<NaiveDate>)>) -> AppResult<StatsOverview> {
    let today = Local::now().date_naive();
    let explicit = bounds.is_some();
    let start_day: Option<NaiveDate> = match bounds {
        Some((from, _)) => from,
        None => match range {
            StatsRange::Week => Some(today - Duration::days(6)),
            StatsRange::Month => Some(today - Duration::days(29)),
            StatsRange::Year => Some(today - Duration::days(364)),
            StatsRange::AllTime => None,
        },
    };
    let end_day: Option<NaiveDate> = bounds.and_then(|(_, to)| to);
    let start_ms = start_day.map(local_midnight_ms).unwrap_or(0);
    // Exclusive upper bound: local midnight after the last day.
    let end_ms = end_day.map(|d| local_midnight_ms(d + Duration::days(1))).unwrap_or(i64::MAX);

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
             FROM plays p JOIN tracks t ON t.id = p.track_id WHERE p.started_at >= ?1 AND p.started_at < ?2 ORDER BY p.started_at",
        )?;
        let rows = st.query_map(params![start_ms, end_ms], |r| {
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
    let series_end = end_day.map_or(today, |e| e.min(today));
    let mut by_day = Vec::new();
    let mut d = series_start;
    while d <= series_end {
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
    let (current_streak_days, mut longest_streak_days) = streaks(&days, today);
    if explicit {
        let inside: BTreeSet<NaiveDate> = days
            .iter()
            .copied()
            .filter(|d| start_day.map_or(true, |s| *d >= s) && end_day.map_or(true, |e| *d <= e))
            .collect();
        longest_streak_days = streaks(&inside, today).1;
    }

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

/// Listening per calendar month (local time), oldest first, for months that have any plays.
pub fn months(db: &Db) -> AppResult<Vec<MonthStat>> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT strftime('%Y-%m', started_at/1000, 'unixepoch', 'localtime') AS m, COALESCE(SUM(listened_ms),0), SUM(completed)
             FROM plays GROUP BY m ORDER BY m",
        )?;
        let rows = st.query_map([], |r| {
            Ok(MonthStat {
                month: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                listened_ms: r.get::<_, i64>(1)?.max(0) as u64,
                plays: r.get::<_, i64>(2)?.max(0) as u32,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|m| !m.month.is_empty()).collect())
    })
}

/// Compare the period `[from, to]` with `[prev_from, prev_to]` (all inclusive local dates, the previous
/// pair optional), and find what was discovered during the period.
pub fn compare(db: &Db, from: NaiveDate, to: NaiveDate, prev: Option<(NaiveDate, NaiveDate)>) -> AppResult<PeriodCompare> {
    let start = local_midnight_ms(from);
    let end = local_midnight_ms(to + Duration::days(1));
    let mut out = PeriodCompare::default();

    if let Some((pf, pt)) = prev {
        let (ps, pe) = (local_midnight_ms(pf), local_midnight_ms(pt + Duration::days(1)));
        db.with(|c| {
            let (ms, n): (i64, i64) = c.query_row(
                "SELECT COALESCE(SUM(listened_ms),0), COALESCE(SUM(completed),0) FROM plays WHERE started_at >= ?1 AND started_at < ?2",
                params![ps, pe],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            out.prev_listened_ms = ms.max(0) as u64;
            out.prev_plays = n.max(0) as u32;
            out.prev_top_artist = c
                .query_row(
                    "SELECT t.artist FROM plays p JOIN tracks t ON t.id = p.track_id
                     WHERE p.started_at >= ?1 AND p.started_at < ?2 AND p.completed = 1
                     GROUP BY t.artist ORDER BY COUNT(*) DESC, SUM(p.listened_ms) DESC, t.artist ASC LIMIT 1",
                    params![ps, pe],
                    |r| r.get::<_, String>(0),
                )
                .ok();
            Ok(())
        })?;
    }

    // Songs whose very first play is inside the period, most played first.
    let (found, new_artists, earlier): (Vec<(TrackId, u32, u64)>, u32, bool) = db.with(|c| {
        let earlier: i64 = c.query_row("SELECT COUNT(*) FROM plays WHERE started_at < ?1", [start], |r| r.get(0))?;
        let mut st = c.prepare(
            "SELECT p.track_id, SUM(p.completed), SUM(p.listened_ms)
             FROM plays p
             WHERE p.started_at >= ?1 AND p.started_at < ?2
               AND NOT EXISTS (SELECT 1 FROM plays q WHERE q.track_id = p.track_id AND q.started_at < ?1)
             GROUP BY p.track_id",
        )?;
        let rows = st.query_map(params![start, end], |r| {
            Ok((r.get::<_, TrackId>(0)?, r.get::<_, i64>(1)?.max(0) as u32, r.get::<_, i64>(2)?.max(0) as u64))
        })?;
        let found = rows.collect::<Result<Vec<_>, _>>()?;
        let new_artists: i64 = c.query_row(
            "SELECT COUNT(DISTINCT t.artist) FROM plays p JOIN tracks t ON t.id = p.track_id
             WHERE p.started_at >= ?1 AND p.started_at < ?2
               AND NOT EXISTS (SELECT 1 FROM plays q JOIN tracks u ON u.id = q.track_id WHERE u.artist = t.artist AND q.started_at < ?1)",
            params![start, end],
            |r| r.get(0),
        )?;
        Ok((found, new_artists.max(0) as u32, earlier > 0))
    })?;
    out.has_earlier_history = earlier;
    out.new_artists = new_artists;
    out.discovered = found.len() as u32;
    let mut best = found;
    best.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    best.truncate(3);
    let ids: Vec<TrackId> = best.iter().map(|t| t.0).collect();
    let mut tmap: HashMap<TrackId, Track> = tracks::get_many(db, &ids)?.into_iter().map(|t| (t.id, t)).collect();
    out.discovered_top = best
        .iter()
        .filter_map(|(id, plays, ms)| tmap.remove(id).map(|track| TrackStat { track, plays: *plays, listened_ms: *ms }))
        .collect();
    Ok(out)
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

    fn at(day: &str, hour: u32) -> i64 {
        local_midnight_ms(d(day)) + hour as i64 * 3_600_000
    }

    fn song(db: &Db, title: &str, artist: &str) -> TrackId {
        tracks::insert(db, &NewTrack { title: title.into(), artist: artist.into(), path: format!("{title}.mp3"), format: "mp3".into(), ..Default::default() }).unwrap()
    }

    fn play(db: &Db, id: TrackId, when: i64) {
        record_play(db, &PlayRecord { track_id: id, started_at: when, listened_ms: 180_000, completed: true, skipped: false, context: None }).unwrap();
    }

    #[test]
    fn explicit_range_selects_only_that_period() {
        let db = Db::open_in_memory().unwrap();
        let a = song(&db, "A", "Alpha");
        let b = song(&db, "B", "Beta");
        play(&db, a, at("2023-12-31", 23)); // just before
        play(&db, a, at("2024-01-01", 0)); // first instant
        play(&db, b, at("2024-06-15", 21));
        play(&db, b, at("2024-12-31", 23)); // last day
        play(&db, a, at("2025-01-01", 1)); // just after
        let o = overview_between(&db, StatsRange::AllTime, parse_bounds(Some("2024-01-01"), Some("2024-12-31")).unwrap()).unwrap();
        assert_eq!(o.total_plays, 3);
        assert_eq!(o.unique_tracks, 2);
        assert_eq!(o.by_day.len(), 366); // leap year, one entry per day
        assert_eq!(o.by_day[0].date, "2024-01-01");
        assert_eq!(o.by_day[365].date, "2024-12-31");
        assert_eq!(o.top_artists[0].artist, "Beta");
        assert_eq!(o.by_hour.iter().filter(|h| **h > 0).count(), 3); // hours 0, 21, 23
        // streaks inside the range: Jan 1 alone, Jun 15 alone, Dec 31 alone
        assert_eq!(o.longest_streak_days, 1);
        // a month inside the year
        let june = overview_between(&db, StatsRange::Month, parse_bounds(Some("2024-06-01"), Some("2024-06-30")).unwrap()).unwrap();
        assert_eq!((june.total_plays, june.by_day.len()), (1, 30));
        // an empty period is fine
        let none = overview_between(&db, StatsRange::Month, parse_bounds(Some("2022-03-01"), Some("2022-03-31")).unwrap()).unwrap();
        assert_eq!((none.total_plays, none.top_tracks.len(), none.by_day.len()), (0, 0, 31));
        // open ended `to`
        let since = overview_between(&db, StatsRange::AllTime, parse_bounds(Some("2024-12-01"), None).unwrap()).unwrap();
        assert_eq!(since.total_plays, 2);
    }

    #[test]
    fn bounds_validation() {
        assert!(parse_bounds(None, None).unwrap().is_none());
        assert!(parse_bounds(Some(""), Some("")).unwrap().is_none());
        assert!(parse_bounds(Some("2024-02-30"), None).is_err());
        assert!(parse_bounds(Some("2024-05-02"), Some("2024-05-01")).is_err());
        assert!(parse_bounds(Some("2024-05-01"), Some("2024-05-01")).unwrap().is_some());
    }

    #[test]
    fn longest_streak_inside_range() {
        let db = Db::open_in_memory().unwrap();
        let a = song(&db, "A", "Alpha");
        for day in ["2024-03-01", "2024-03-02", "2024-03-03", "2024-03-04", "2024-04-01", "2024-04-02"] {
            play(&db, a, at(day, 12));
        }
        let all = overview_between(&db, StatsRange::AllTime, parse_bounds(Some("2024-01-01"), Some("2024-12-31")).unwrap()).unwrap();
        assert_eq!(all.longest_streak_days, 4);
        let apr = overview_between(&db, StatsRange::AllTime, parse_bounds(Some("2024-04-01"), Some("2024-04-30")).unwrap()).unwrap();
        assert_eq!(apr.longest_streak_days, 2);
    }

    #[test]
    fn months_listing() {
        let db = Db::open_in_memory().unwrap();
        let a = song(&db, "A", "Alpha");
        play(&db, a, at("2024-05-10", 12));
        play(&db, a, at("2024-05-11", 12));
        play(&db, a, at("2024-07-02", 12));
        let m = months(&db).unwrap();
        assert_eq!(m.iter().map(|x| (x.month.as_str(), x.plays)).collect::<Vec<_>>(), vec![("2024-05", 2), ("2024-07", 1)]);
        assert_eq!(m[0].listened_ms, 360_000);
        assert!(months(&Db::open_in_memory().unwrap()).unwrap().is_empty());
    }

    #[test]
    fn compare_periods_and_discoveries() {
        let db = Db::open_in_memory().unwrap();
        let old = song(&db, "Old", "Alpha");
        let new1 = song(&db, "New1", "Beta");
        let new2 = song(&db, "New2", "Gamma");
        // 2023: Alpha dominates
        play(&db, old, at("2023-03-01", 10));
        play(&db, old, at("2023-03-02", 10));
        // 2024: the old song again, plus two discoveries (Beta twice)
        play(&db, old, at("2024-02-01", 10));
        play(&db, new1, at("2024-02-02", 10));
        play(&db, new1, at("2024-02-03", 10));
        play(&db, new2, at("2024-02-04", 10));
        let c = compare(&db, d("2024-01-01"), d("2024-12-31"), Some((d("2023-01-01"), d("2023-12-31")))).unwrap();
        assert_eq!(c.prev_plays, 2);
        assert_eq!(c.prev_listened_ms, 360_000);
        assert_eq!(c.prev_top_artist.as_deref(), Some("Alpha"));
        assert_eq!(c.discovered, 2);
        assert_eq!(c.discovered_top[0].track.title, "New1");
        assert_eq!(c.discovered_top[0].plays, 2);
        assert_eq!(c.new_artists, 2);
        assert!(c.has_earlier_history);
        // the very first period has no earlier history, so nothing is "discovered" in a meaningful way
        let first = compare(&db, d("2023-01-01"), d("2023-12-31"), None).unwrap();
        assert!(!first.has_earlier_history);
        assert_eq!(first.prev_plays, 0);
        assert!(first.prev_top_artist.is_none());
        // empty period
        let empty = compare(&db, d("2030-01-01"), d("2030-12-31"), Some((d("2029-01-01"), d("2029-12-31")))).unwrap();
        assert_eq!((empty.discovered, empty.new_artists, empty.prev_plays), (0, 0, 0));
        assert!(empty.discovered_top.is_empty());
    }
}
