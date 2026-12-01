//! Online matching for scanned local tracks (OWNER: match agent). Looks songs up on Deezer
//! (iTunes as fallback) and, only for a confident match, fills in info the file's tags lack.
//! Never forces a match, never overwrites the file's own title/artist, never writes to files.
//! See ARCHITECTURE.md ("Online matching").
//!
//! Modules: `score` (pure similarity + the never-force rule), `net` (Deezer/iTunes access,
//! limiter, parsers), `apply` (DB writes: fill only empty fields, exact undo).

mod apply;
mod net;
pub mod score;

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use std::time::Duration;

use futures_util::StreamExt;
use regex::Regex;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::library::scan::status;
use crate::library::tracks;
use crate::models::{OnlineMatch, Track, TrackId};
use crate::state::AppState;

use net::{merge_detail, net, Fail};
use score::{decide, evaluate, has_real_artist, is_generic_title, isrc_key, rank, Query};

/// Tracks looked up at the same time.
const CONCURRENCY: usize = 3;
/// Pending tracks taken from the DB per round.
const BATCH: usize = 30;
/// Candidates returned to the UI.
const MAX_CANDIDATES: usize = 8;

static RUNNING: AtomicBool = AtomicBool::new(false);

// ───────────────────────── public API ─────────────────────────

/// SHARED (scanner, commands): process every track with match_status 'pending' in the
/// background (no-op if a worker is already running or `settings.match_online` is off).
/// Reports progress through `library::scan::status` (phase "matching").
pub fn spawn_worker(app: &AppHandle) {
    let enabled = app.state::<AppState>().settings.read().match_online;
    if !enabled || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { worker(app).await });
}

/// SHARED (commands): candidates for a track, best first. `query` overrides the search text
/// (manual search from the UI); otherwise the track's title + artist are used. Applies nothing.
pub async fn candidates(app: &AppHandle, track: &Track, query: Option<&str>) -> AppResult<Vec<OnlineMatch>> {
    let _ = app;
    let q = Query::from_track(track);
    let net = net();
    let free = query.map(str::trim).filter(|s| !s.is_empty());
    let mut all: Vec<OnlineMatch> = Vec::new();
    let (mut ok, mut last_err) = (false, None::<Fail>);
    let mut note = |r: Result<Vec<OnlineMatch>, Fail>, all: &mut Vec<OnlineMatch>| match r {
        Ok(v) => {
            ok = true;
            all.extend(v);
        }
        Err(e) => last_err = Some(e),
    };
    match free {
        Some(text) => {
            let text = text.replace('"', " ");
            note(net.deezer_search(&text, 10).await, &mut all);
            note(net.itunes_search(&text, 10).await, &mut all);
        }
        None => {
            let (a, t) = (search_artist(&q.artist), search_title(&q.title));
            if !t.is_empty() {
                if has_real_artist(&q.artist) && !a.is_empty() {
                    note(net.deezer_search(&format!("artist:\"{a}\" track:\"{t}\""), 10).await, &mut all);
                }
                note(net.deezer_search(&join_words(&a, &t), 10).await, &mut all);
                note(net.itunes_search(&join_words(&a, &t), 10).await, &mut all);
            }
        }
    }
    if !ok {
        if let Some(e) = last_err {
            return Err(AppError::Other(match e {
                Fail::Offline => "Could not reach the online music databases. Check your connection.".into(),
                Fail::RateLimited => "The online music databases are busy. Try again in a minute.".into(),
                other => format!("Online lookup failed: {other}"),
            }));
        }
    }
    let ranked = rank(&q, all);
    Ok(ranked.into_iter().take(MAX_CANDIDATES).map(|(m, _)| m).collect())
}

/// SHARED (commands): apply a candidate the user picked (`Some`) or clear the match (`None`,
/// which restores the values read from the file). Sets match_status 'manual'.
pub async fn apply_manual(app: &AppHandle, id: TrackId, candidate: Option<OnlineMatch>) -> AppResult<Track> {
    let (db, covers) = {
        let st = app.state::<AppState>();
        (st.db.clone(), st.paths.covers_dir.clone())
    };
    tracks::get(&db, id)?;
    match candidate {
        None => {
            apply::clear(&db, id)?;
            apply::mark_cleared(&db, id)?;
        }
        Some(mut m) => {
            // Network first: a failure here must not leave the track half-cleared.
            if m.id.starts_with("deezer:") {
                if let Err(e) = net().enrich_deezer(&mut m).await {
                    log::debug!("match enrich failed: {e}");
                }
            }
            apply::clear(&db, id)?;
            let cur = tracks::get(&db, id)?;
            let cover = match (&cur.cover_path, &m.cover_url) {
                (None, Some(url)) => fetch_cover(&covers, url).await,
                _ => None,
            };
            apply::apply(&db, id, &m, cover.as_deref(), "manual", false)?;
        }
    }
    emit_changed(app, &[id]);
    tracks::get(&db, id)
}

/// SHARED (commands): mark tracks 'pending' again and start the worker.
pub fn rematch(app: &AppHandle, db: &Db, ids: &[TrackId]) -> AppResult<()> {
    let changed = apply::mark_pending(db, ids)?;
    if !changed.is_empty() {
        emit_changed(app, &changed);
        spawn_worker(app);
    }
    Ok(())
}

// ───────────────────────── worker ─────────────────────────

fn emit_changed(app: &AppHandle, ids: &[TrackId]) {
    let _ = app.emit("library:changed", serde_json::json!({ "trackIds": ids }));
}

/// Update the shared progress unless a folder scan owns the status right now.
fn progress(app: &AppHandle, force: bool, f: impl FnOnce(&mut crate::models::ScanStatus)) {
    status::update(app, force, |s| {
        if s.phase == "scanning" {
            return;
        }
        s.phase = "matching".into();
        f(s);
    });
}

fn finish_progress(app: &AppHandle) {
    status::update(app, true, |s| {
        if s.phase == "matching" {
            s.phase = "idle".into();
            s.current = None;
        }
    });
}

async fn worker(app: AppHandle) {
    loop {
        let (clean, skipped) = run_once(&app).await;
        finish_progress(&app);
        RUNNING.store(false, Ordering::SeqCst);
        // Tracks that became pending while we were finishing: go again (not after a failure).
        let (db, on) = {
            let st = app.state::<AppState>();
            (st.db.clone(), st.settings.read().match_online)
        };
        let more = clean && on && apply::pending_count(&db).unwrap_or(0) > skipped;
        if !more || RUNNING.swap(true, Ordering::SeqCst) {
            break;
        }
    }
}

struct Outcome {
    matched: bool,
}

/// One pass over the pending tracks. Returns (ended cleanly, number of tracks skipped for
/// non-network errors).
async fn run_once(app: &AppHandle) -> (bool, usize) {
    let (db, enabled) = {
        let st = app.state::<AppState>();
        (st.db.clone(), st.settings.clone())
    };
    let mut skipped: HashSet<TrackId> = HashSet::new();
    let (mut done, mut matched) = (0u32, 0u32);
    let mut limited_streak = 0u32;
    let start_total = apply::pending_count(&db).unwrap_or(0) as u32;
    progress(app, true, |s| {
        s.match_done = 0;
        s.matched = 0;
        s.match_total = start_total;
        s.current = None;
    });
    loop {
        if !enabled.read().match_online {
            return (false, skipped.len());
        }
        let pending = apply::pending_ids(&db, BATCH + skipped.len()).unwrap_or_default();
        let batch: Vec<TrackId> = pending.into_iter().filter(|id| !skipped.contains(id)).take(BATCH).collect();
        if batch.is_empty() {
            return (true, skipped.len());
        }
        let remaining = apply::pending_count(&db).unwrap_or(0).saturating_sub(skipped.len()) as u32;
        progress(app, false, |s| s.match_total = done + remaining);

        let (mut offline, mut limited) = (false, false);
        let mut changed: Vec<TrackId> = Vec::new();
        {
            let mut results = futures_util::stream::iter(batch)
                .map(|id| {
                    let app = app.clone();
                    async move { (id, process_one(&app, id).await) }
                })
                .buffer_unordered(CONCURRENCY);
            while let Some((id, res)) = results.next().await {
                match res {
                    Ok(o) => {
                        done += 1;
                        if o.matched {
                            matched += 1;
                        }
                        changed.push(id);
                        progress(app, false, |s| {
                            s.match_done = done;
                            s.matched = matched;
                        });
                    }
                    Err(Fail::Offline) => {
                        offline = true;
                        break;
                    }
                    Err(Fail::RateLimited) => limited = true,
                    Err(e) => {
                        log::debug!("match of track {id} skipped: {e}");
                        skipped.insert(id);
                    }
                }
            }
        }
        if !changed.is_empty() {
            emit_changed(app, &changed);
        }
        if offline {
            log::info!("online matching paused: offline");
            return (false, skipped.len());
        }
        if limited {
            limited_streak += 1;
            if limited_streak > 3 {
                log::info!("online matching paused: rate limited");
                return (false, skipped.len());
            }
            tokio::time::sleep(Duration::from_secs(20 * limited_streak as u64)).await;
        } else {
            limited_streak = 0;
        }
    }
}

fn db_err(e: AppError) -> Fail {
    Fail::Other(e.to_string())
}

async fn process_one(app: &AppHandle, id: TrackId) -> Result<Outcome, Fail> {
    let (db, covers) = {
        let st = app.state::<AppState>();
        (st.db.clone(), st.paths.covers_dir.clone())
    };
    let t = tracks::get(&db, id).map_err(db_err)?;
    if t.match_status != "pending" {
        return Ok(Outcome { matched: false });
    }
    let label = format!("{} \u{2013} {}", t.artist, t.title);
    progress(app, false, |s| s.current = Some(label));
    // A re-match starts from the file's own values, not from what an earlier match filled in.
    apply::clear(&db, id).map_err(db_err)?;
    let t = tracks::get(&db, id).map_err(db_err)?;
    let q = Query::from_track(&t);
    match lookup(&q).await? {
        None => {
            apply::record_none(&db, id).map_err(db_err)?;
            Ok(Outcome { matched: false })
        }
        Some(m) => {
            let cover = match (&t.cover_path, &m.cover_url) {
                (None, Some(url)) => fetch_cover(&covers, url).await,
                _ => None,
            };
            let applied = apply::apply(&db, id, &m, cover.as_deref(), "matched", true).map_err(db_err)?;
            Ok(Outcome { matched: applied.is_some() })
        }
    }
}

// ───────────────────────── lookup ─────────────────────────

static FEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(feat|ft|featuring)\b\.?.*$").unwrap());
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\(\[\{][^\)\]\}]*[\)\]\}]").unwrap());
static ARTIST_SPLIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*(,|;|&|\s/\s|\+|\bfeat\b\.?|\bft\b\.?|\bfeaturing\b|\bwith\b|\bx\b)\s*").unwrap());
static DASH_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s-\s.*$").unwrap());

/// Search text for a title: no brackets, "feat." or " - Remastered" suffix, no quotes.
fn search_title(s: &str) -> String {
    let t = BRACKETS.replace_all(s, " ");
    let t = FEAT.replace(&t, "");
    let t = DASH_SUFFIX.replace(&t, "");
    t.replace('"', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Search text for an artist: the lead artist only.
fn search_artist(s: &str) -> String {
    let t = BRACKETS.replace_all(s, " ");
    let first = ARTIST_SPLIT.split(&t).next().unwrap_or("").trim().to_string();
    first.replace('"', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn join_words(a: &str, t: &str) -> String {
    format!("{a} {t}").trim().to_string()
}

/// Provider errors that mean "stop and keep the track pending".
fn fatal(e: &Fail) -> bool {
    matches!(e, Fail::Offline | Fail::RateLimited)
}

fn any_plausible(q: &Query, cands: &[OnlineMatch]) -> bool {
    cands.iter().any(|c| evaluate(q, c).plausible())
}

/// Find the one confident match for a query, or `None`. Errors only for offline / rate limit
/// (the caller then leaves the track pending).
async fn lookup(q: &Query) -> Result<Option<OnlineMatch>, Fail> {
    let net = net();
    // 1. The file's own ISRC identifies the recording exactly.
    if let Some(isrc) = q.isrc.as_deref().map(isrc_key).filter(|k| k.len() == 12) {
        match net.deezer_by_isrc(&isrc).await {
            Ok(Some(mut m)) => {
                let s = evaluate(q, &m);
                if s.isrc_eq {
                    if let Err(e) = net.enrich_deezer(&mut m).await {
                        if fatal(&e) {
                            return Err(e);
                        }
                    }
                    m.score = s.score;
                    return Ok(Some(m));
                }
            }
            Ok(None) => {}
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => {}
        }
    }
    // 2. Nothing to search with: never guess.
    if !has_real_artist(&q.artist) || is_generic_title(&q.title) {
        return Ok(None);
    }
    let (a, t) = (search_artist(&q.artist), search_title(&q.title));
    if a.is_empty() || t.is_empty() {
        return Ok(None);
    }

    let mut cands: Vec<OnlineMatch> = Vec::new();
    // 3. Deezer: fielded search, then a plain query.
    for query in [format!("artist:\"{a}\" track:\"{t}\""), join_words(&a, &t)] {
        match net.deezer_search(&query, 10).await {
            Ok(v) => cands.extend(v),
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => {}
        }
        if any_plausible(q, &cands) {
            break;
        }
    }
    // 4. iTunes only when Deezer has nothing good.
    if !any_plausible(q, &cands) {
        match net.itunes_search(&join_words(&a, &t), 10).await {
            Ok(v) => cands.extend(v),
            Err(Fail::Offline) => return Err(Fail::Offline),
            Err(_) => {}
        }
    }
    if cands.is_empty() {
        return Ok(None);
    }

    let mut ranked = rank(q, cands);
    // 5. Details (ISRC, track number, year) for the best few, so equal recordings can be told apart.
    let mut detailed = false;
    for (m, s) in ranked.iter_mut().take(3) {
        if !s.plausible() {
            continue;
        }
        let Some(id) = m.id.strip_prefix("deezer:").and_then(|x| x.parse::<u64>().ok()) else { continue };
        match net.deezer_track(id).await {
            Ok(d) => {
                merge_detail(m, &d);
                detailed = true;
            }
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => {}
        }
    }
    if detailed {
        ranked = rank(q, ranked.into_iter().map(|(m, _)| m).collect());
    }
    if decide(q, &ranked).is_none() {
        return Ok(None);
    }
    let mut winner = ranked.swap_remove(0).0;
    if winner.id.starts_with("deezer:") {
        let score = winner.score;
        if let Err(e) = net.enrich_deezer(&mut winner).await {
            if fatal(&e) {
                return Err(e);
            }
        }
        winner.score = score;
    }
    Ok(Some(winner))
}

// ───────────────────────── covers ─────────────────────────

/// Download a cover, make it a square JPEG and store it as `match-<hash>.jpg` in the covers dir.
async fn fetch_cover(covers_dir: &Path, url: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let bytes = tracks::load_image_source(url).await.ok()?;
    let jpeg = crate::download::tagging::process_cover(&bytes).ok()?;
    let path = covers_dir.join(format!("{}{}.jpg", apply::COVER_PREFIX, tracks::short_hash(&jpeg)));
    std::fs::create_dir_all(covers_dir).ok()?;
    if !path.exists() {
        std::fs::write(&path, &jpeg).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_text_is_cleaned() {
        assert_eq!(search_title("Get Lucky (feat. Pharrell Williams) [Remastered]"), "Get Lucky");
        assert_eq!(search_title("Under Pressure - 2011 Remaster"), "Under Pressure");
        assert_eq!(search_title("Say \"Hello\" ft. X"), "Say Hello");
        assert_eq!(search_artist("Daft Punk feat. Pharrell Williams"), "Daft Punk");
        assert_eq!(search_artist("Simon & Garfunkel"), "Simon");
        assert_eq!(search_artist("AC/DC"), "AC/DC");
    }

    /// Live network test: `cargo test --lib online -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_lookup() {
        let q = Query { title: "Get Lucky".into(), artist: "Daft Punk".into(), album: Some("Random Access Memories".into()), duration_ms: 369_000, isrc: None };
        let m = lookup(&q).await.expect("network").expect("a confident match");
        println!("matched: {m:#?}");
        assert!(m.id.starts_with("deezer:"));
        assert!(m.year.is_some() && m.track_no.is_some() && m.genre.is_some() && m.isrc.is_some());
        // Something that does not exist must not be forced.
        let q = Query { title: "Zxqv Plorbt Wumble".into(), artist: "Nobody Qwertyuiop".into(), album: None, duration_ms: 123_000, isrc: None };
        assert!(lookup(&q).await.expect("network").is_none());
        // Wrong artist for a real title.
        let q = Query { title: "Get Lucky".into(), artist: "Metallica".into(), album: None, duration_ms: 369_000, isrc: None };
        assert!(lookup(&q).await.expect("network").is_none());
    }
}
