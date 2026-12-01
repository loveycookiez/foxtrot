//! Lyrics: cache table, LRC parsing, embedded lyrics, multi-provider fetching
//! (LRCLIB, NetEase, Kugou, YouTube subtitles).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

use regex::Regex;
use rusqlite::params;

use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{LyricLine, Lyrics, LyricsCandidate, Settings, Track, TrackId};

mod providers;
mod query;

const NONE_TTL_MS: i64 = 3 * 24 * 3600 * 1000;
/// Tracks longer than this (medleys, compilations) are never auto-fetched.
const MAX_AUTO_MS: u64 = 12 * 60 * 1000;
/// Minimum candidate score accepted by auto-fetch.
const MIN_SCORE: f32 = 0.6;
/// A synced candidate at or above this score ends the provider walk early.
const GOOD_ENOUGH: f32 = 0.85;

static TIME_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]").unwrap());
static META_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[([A-Za-z#]+):(.*)\]\s*$").unwrap());
static WORD_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?>").unwrap());

fn tag_ms(c: &regex::Captures) -> u64 {
    let m: u64 = c[1].parse().unwrap_or(0);
    let s: u64 = c[2].parse().unwrap_or(0);
    let frac = c
        .get(3)
        .map(|f| {
            let digits = f.as_str();
            let v: f64 = format!("0.{digits}").parse().unwrap_or(0.0);
            (v * 1000.0).round() as u64
        })
        .unwrap_or(0);
    (m * 60 + s) * 1000 + frac
}

/// Parse LRC text: multiple timestamps per line, `[offset:ms]`, metadata tags ignored.
/// Result is sorted by time. Lines without any timestamp are dropped.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut offset: i64 = 0;
    let mut out: Vec<LyricLine> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let stamps: Vec<u64> = {
            // only leading tags count as timestamps
            let mut v = Vec::new();
            let mut rest = line;
            while let Some(m) = TIME_TAG.captures(rest).filter(|c| c.get(0).map(|m| m.start()) == Some(0)) {
                v.push(tag_ms(&m));
                rest = &rest[m.get(0).unwrap().end()..];
            }
            v
        };
        if stamps.is_empty() {
            if let Some(m) = META_TAG.captures(line) {
                if m[1].eq_ignore_ascii_case("offset") {
                    offset = m[2].trim().trim_start_matches('+').parse().unwrap_or(0);
                }
            }
            continue;
        }
        let mut text = line;
        while let Some(m) = TIME_TAG.find(text).filter(|m| m.start() == 0) {
            text = &text[m.end()..];
        }
        let text = WORD_TAG.replace_all(text, "").trim().to_string();
        for s in stamps {
            out.push(LyricLine { time_ms: s, text: text.clone() });
        }
    }
    if offset != 0 {
        for l in &mut out {
            l.time_ms = (l.time_ms as i64 - offset).max(0) as u64;
        }
    }
    out.sort_by_key(|l| l.time_ms); // stable: keeps order of equal timestamps
    out
}

/// Remove LRC tags, returning plain text.
pub fn strip_lrc(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .filter(|l| !META_TAG.is_match(l))
        .map(|l| {
            let l = TIME_TAG.replace_all(l, "");
            WORD_TAG.replace_all(&l, "").trim().to_string()
        })
        .collect();
    lines.join("\n").trim().to_string()
}

pub fn looks_like_lrc(text: &str) -> bool {
    !parse_lrc(text).is_empty()
}

// ───────────────────────── cache ─────────────────────────

struct Row {
    synced_lrc: Option<String>,
    plain: Option<String>,
    instrumental: bool,
    source: String,
    offset_ms: i64,
    fetched_at: i64,
}

fn load_row(db: &Db, id: TrackId) -> AppResult<Option<Row>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT synced_lrc, plain, instrumental, source, offset_ms, fetched_at FROM lyrics WHERE track_id = ?1")?;
        let mut rows = st.query([id])?;
        match rows.next()? {
            Some(r) => Ok(Some(Row {
                synced_lrc: r.get(0)?,
                plain: r.get(1)?,
                instrumental: r.get::<_, i64>(2)? != 0,
                source: r.get(3)?,
                offset_ms: r.get(4)?,
                fetched_at: r.get(5)?,
            })),
            None => Ok(None),
        }
    })
}

fn store(db: &Db, id: TrackId, synced: Option<&str>, plain: Option<&str>, instrumental: bool, source: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO lyrics (track_id, synced_lrc, plain, instrumental, source, offset_ms, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)
             ON CONFLICT(track_id) DO UPDATE SET synced_lrc = excluded.synced_lrc, plain = excluded.plain,
               instrumental = excluded.instrumental, source = excluded.source, fetched_at = excluded.fetched_at",
            params![id, synced, plain, instrumental as i64, source, now_ms()],
        )?;
        Ok(())
    })
}

fn to_lyrics(id: TrackId, r: Row) -> Option<Lyrics> {
    if r.source == "none" {
        return None;
    }
    let synced = r.synced_lrc.as_deref().map(parse_lrc).filter(|v| !v.is_empty());
    Some(Lyrics { track_id: id, synced, plain: r.plain, instrumental: r.instrumental, source: r.source, offset_ms: r.offset_ms })
}

/// Cached row, or lyrics embedded in the audio file (which are then cached). No network.
pub async fn get_cached_or_embedded(db: &Db, track: &Track) -> AppResult<Option<Lyrics>> {
    if let Some(r) = load_row(db, track.id)? {
        if r.source != "none" {
            return Ok(to_lyrics(track.id, r));
        }
    }
    if let Some(l) = read_embedded(db, track).await? {
        return Ok(Some(l));
    }
    Ok(None)
}

async fn read_embedded(db: &Db, track: &Track) -> AppResult<Option<Lyrics>> {
    let path = track.path.clone();
    let text = tokio::task::spawn_blocking(move || embedded_text(Path::new(&path)))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?;
    let Some(text) = text else { return Ok(None) };
    let (synced, plain) = if looks_like_lrc(&text) { (Some(text.clone()), strip_lrc(&text)) } else { (None, text.trim().to_string()) };
    store(db, track.id, synced.as_deref(), Some(&plain), false, "embedded")?;
    Ok(load_row(db, track.id)?.and_then(|r| to_lyrics(track.id, r)))
}

fn embedded_text(path: &Path) -> Option<String> {
    use lofty::prelude::*;
    use lofty::tag::ItemKey;
    let tf = lofty::read_from_path(path).ok()?;
    for tag in tf.tags() {
        for key in [ItemKey::Lyrics, ItemKey::UnsyncLyrics] {
            if let Some(s) = tag.get_string(key).map(str::trim).filter(|s| !s.is_empty()) {
                return Some(s.to_string());
            }
        }
    }
    None
}

// ───────────────────────── provider orchestration ─────────────────────────

static TOOLS_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Remember where `yt-dlp.exe` lives (commands call this with `state.paths.tools_dir`).
pub fn set_tools_dir(p: PathBuf) {
    let _ = TOOLS_DIR.set(p);
}

/// Tools directory: the one registered by a command, else `%APPDATA%/app.foxtrot.player/tools`.
pub(crate) fn tools_dir() -> PathBuf {
    if let Some(p) = TOOLS_DIR.get() {
        return p.clone();
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    // Tauri's app data dir on Linux: $XDG_DATA_HOME, else ~/.local/share.
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("app.foxtrot.player").join("tools")
}

/// Enabled providers in order (unknown names dropped; falls back to the defaults).
pub fn provider_list(db: &Db) -> Vec<String> {
    let configured = crate::db::kv_get::<Settings>(db, "settings").ok().flatten().map(|s| s.lyrics_providers).unwrap_or_else(|| Settings::default().lyrics_providers);
    let mut out: Vec<String> = Vec::new();
    for p in configured {
        let p = p.trim().to_lowercase();
        if providers::KNOWN.contains(&p.as_str()) && !out.contains(&p) {
            out.push(p);
        }
    }
    if out.is_empty() {
        out = Settings::default().lyrics_providers;
    }
    out
}

/// "Not found" rows older than this are ignored: set when the provider list last changed.
fn none_epoch(db: &Db, providers: &[String]) -> i64 {
    let key = "lyrics_providers_state";
    let joined = providers.join(",");
    if let Ok(Some(v)) = crate::db::kv_get::<serde_json::Value>(db, key) {
        if v.get("providers").and_then(|p| p.as_str()) == Some(joined.as_str()) {
            return v.get("since").and_then(|s| s.as_i64()).unwrap_or(0);
        }
    }
    let since = now_ms();
    let _ = crate::db::kv_set(db, key, &serde_json::json!({ "providers": joined, "since": since }));
    since
}

fn prepare(track: &Track, query: Option<&str>) -> (providers::Req, query::Target) {
    let plan = query::plan(&track.title, &track.artist);
    let queries = match query.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => vec![q.to_string()],
        None => plan.queries.clone(),
    };
    let duration_ms = track.duration_ms as u64;
    let req = providers::Req {
        track_id: track.id,
        title: plan.title.clone(),
        artist: plan.artists.first().cloned().unwrap_or_default(),
        album: track.album.clone(),
        duration_ms,
        queries,
        source_url: track.source_url.clone(),
    };
    (req, query::Target::from_plan(&plan, duration_ms))
}

/// One provider with timeout; candidates come back scored.
async fn run_scored(name: &str, req: &providers::Req, target: &query::Target) -> AppResult<Vec<LyricsCandidate>> {
    let limit = Duration::from_secs(providers::timeout_secs(name));
    let mut v = tokio::time::timeout(limit, providers::run(name, req))
        .await
        .map_err(|_| AppError::Other(format!("lyrics provider {name} timed out")))??;
    for c in &mut v {
        c.score = query::score(target, c);
        if c.source == "youtube" {
            c.score *= 0.95; // a same-title self match must not outrank a real database hit
        }
    }
    Ok(v)
}

fn has_synced(c: &LyricsCandidate) -> bool {
    c.synced_lrc.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
}

/// Best candidate >= threshold; a synced one wins unless it is clearly worse (0.1) than the best.
fn pick_best(cands: &[LyricsCandidate]) -> Option<&LyricsCandidate> {
    let usable = |c: &&LyricsCandidate| c.score >= MIN_SCORE && (has_synced(c) || c.plain.is_some() || c.instrumental);
    let best = cands.iter().filter(usable).max_by(|a, b| a.score.total_cmp(&b.score))?;
    if has_synced(best) {
        return Some(best);
    }
    cands.iter().filter(usable).filter(|c| has_synced(c) && c.score >= best.score - 0.1).max_by(|a, b| a.score.total_cmp(&b.score)).or(Some(best))
}

fn store_candidate(db: &Db, id: TrackId, c: &LyricsCandidate) -> AppResult<()> {
    let synced = c.synced_lrc.as_deref().map(str::trim).filter(|s| !s.is_empty() && looks_like_lrc(s));
    let plain = c.plain.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).or_else(|| synced.map(strip_lrc));
    if !c.instrumental && synced.is_none() && plain.is_none() {
        return Err(AppError::Invalid("lyrics candidate has no text".into()));
    }
    let source = Some(c.source.trim()).filter(|s| !s.is_empty() && *s != "none").unwrap_or("manual");
    store(db, id, synced, plain.as_deref(), c.instrumental, source)
}

/// SHARED (download: embedding lyrics into tags). Return cached lyrics, embedded lyrics, or
/// search the providers from `settings.lyrics_providers` in order (best candidate with score
/// >= 0.6, synced preferred), cache and return. "Not found" is cached for 3 days (and dropped
/// when the provider list changes) unless `force`. Tracks over 12 minutes (medleys) are skipped
/// unless `force`.
pub async fn get_or_fetch(db: &Db, track: &Track, force: bool) -> AppResult<Option<Lyrics>> {
    let providers = provider_list(db);
    if !force {
        let since = none_epoch(db, &providers);
        if let Some(r) = load_row(db, track.id)? {
            if r.source != "none" {
                return Ok(to_lyrics(track.id, r));
            }
            if r.fetched_at >= since && now_ms() - r.fetched_at < NONE_TTL_MS {
                return Ok(None);
            }
        }
        if let Some(l) = read_embedded(db, track).await? {
            return Ok(Some(l));
        }
        if track.duration_ms as u64 > MAX_AUTO_MS {
            return Ok(None);
        }
    }
    let (req, target) = prepare(track, None);
    let mut all: Vec<LyricsCandidate> = Vec::new();
    let mut errors = 0usize;
    for p in &providers {
        match run_scored(p, &req, &target).await {
            Ok(v) => all.extend(v),
            Err(e) => {
                errors += 1;
                log::warn!("lyrics provider {p} failed for track {}: {e}", track.id);
            }
        }
        if pick_best(&all).map(|b| has_synced(b) && b.score >= GOOD_ENOUGH).unwrap_or(false) {
            break;
        }
    }
    match pick_best(&all) {
        Some(best) => store_candidate(db, track.id, best)?,
        None if errors == 0 => store(db, track.id, None, None, false, "none")?,
        None => {} // network trouble: do not cache a negative result
    }
    Ok(load_row(db, track.id)?.and_then(|r| to_lyrics(track.id, r)))
}

/// Search all enabled providers concurrently (per-provider timeouts), merged, deduped by
/// text, sorted by score, at most 20. `query` overrides the search text.
pub async fn search_all(db: &Db, track: &Track, query: Option<&str>) -> Vec<LyricsCandidate> {
    let providers = provider_list(db);
    let (req, target) = prepare(track, query);
    let results = futures_util::future::join_all(providers.iter().map(|p| run_scored(p, &req, &target))).await;
    let mut all: Vec<LyricsCandidate> = Vec::new();
    for (p, r) in providers.iter().zip(results) {
        match r {
            Ok(v) => all.extend(v),
            Err(e) => log::warn!("lyrics search: provider {p} failed: {e}"),
        }
    }
    all.sort_by(|a, b| b.score.total_cmp(&a.score).then(has_synced(b).cmp(&has_synced(a))));
    let mut seen: HashSet<String> = HashSet::new();
    all.retain(|c| {
        let text = c.plain.clone().or_else(|| c.synced_lrc.as_deref().map(strip_lrc)).unwrap_or_default();
        let key = if text.is_empty() { format!("inst:{}:{}", c.source, query::norm(&c.title)) } else { query::norm(&text) };
        seen.insert(key)
    });
    all.truncate(20);
    all
}

/// Store a chosen candidate as the track's lyrics (offset reset to 0).
pub fn apply_candidate(db: &Db, id: TrackId, c: &LyricsCandidate) -> AppResult<Lyrics> {
    store_candidate(db, id, c)?;
    set_offset(db, id, 0)?;
    load_row(db, id)?.and_then(|r| to_lyrics(id, r)).ok_or_else(|| AppError::Other("lyrics not saved".into()))
}


/// Save manual lyrics (LRC with timestamps -> synced + plain, otherwise plain only).
pub fn save_manual(db: &Db, id: TrackId, text: &str) -> AppResult<Lyrics> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::Invalid("lyrics text is empty".into()));
    }
    if looks_like_lrc(text) {
        store(db, id, Some(text), Some(&strip_lrc(text)), false, "manual")?;
    } else {
        store(db, id, None, Some(text), false, "manual")?;
    }
    load_row(db, id)?.and_then(|r| to_lyrics(id, r)).ok_or_else(|| AppError::Other("lyrics not saved".into()))
}

pub fn set_offset(db: &Db, id: TrackId, offset_ms: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO lyrics (track_id, source, offset_ms, fetched_at) VALUES (?1, 'none', ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET offset_ms = excluded.offset_ms",
            params![id, offset_ms, now_ms()],
        )?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_parsing() {
        let l = parse_lrc("[ar:Someone]\n[00:12.50]Hello\n[00:05.00][00:30.5] Repeat \n[01:02]Late\nno tag\n");
        let v: Vec<(u64, &str)> = l.iter().map(|x| (x.time_ms, x.text.as_str())).collect();
        assert_eq!(v, vec![(5000, "Repeat"), (12500, "Hello"), (30500, "Repeat"), (62000, "Late")]);
    }

    #[test]
    fn lrc_offset_and_word_tags() {
        let l = parse_lrc("[offset:+500]\n[00:10.00]<00:10.00>Hi <00:10.50>there\n");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].time_ms, 9500);
        assert_eq!(l[0].text, "Hi there");
    }

    #[test]
    fn strip_and_detect() {
        let t = "[ti:X]\n[00:01.00]One\n[00:02.00]Two";
        assert_eq!(strip_lrc(t), "One\nTwo");
        assert!(looks_like_lrc(t));
        assert!(!looks_like_lrc("just words"));
    }

    #[test]
    fn manual_save_and_offset() {
        use crate::library::tracks;
        let db = Db::open_in_memory().unwrap();
        let id = tracks::insert(&db, &crate::models::NewTrack { title: "T".into(), artist: "A".into(), path: "p".into(), format: "mp3".into(), ..Default::default() }).unwrap();
        let l = save_manual(&db, id, "[00:01.00]a\n[00:02.00]b").unwrap();
        assert_eq!(l.synced.unwrap().len(), 2);
        set_offset(&db, id, -250).unwrap();
        let r = load_row(&db, id).unwrap().unwrap();
        assert_eq!(r.offset_ms, -250);
        assert_eq!(r.source, "manual");
    }

    /// Live check against the real services: `cargo test --lib lyrics_live -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn lyrics_live() {
        use crate::library::tracks;
        let songs: [(&str, &str, u64); 7] = [
            ("ただ君に晴れ", "ヨルシカ / n-buna", 199_000),
            ("うっせぇわ", "Ado", 203_000),
            ("夜に駆ける（OFFICIAL VIDEO）", "YOASOBI", 261_000),
            ("No Roots", "Alice Merton", 236_000),
            ("Lemon", "米津玄師", 255_000),
            ("[Ado]エンゼルシーク", "Ado", 0),
            ("ピースサイン , Kenshi Yonezu - Peace Sign", "米津玄師", 0),
        ];
        for (title, artist, dur) in songs {
            let db = Db::open_in_memory().unwrap();
            let id = tracks::insert(&db, &crate::models::NewTrack { title: title.into(), artist: artist.into(), path: "p".into(), format: "mp3".into(), ..Default::default() }).unwrap();
            let mut t = tracks::get(&db, id).unwrap();
            t.duration_ms = dur;
            let started = std::time::Instant::now();
            let l = get_or_fetch(&db, &t, false).await.unwrap();
            let all = search_all(&db, &t, None).await;
            let top: Vec<String> = all.iter().take(4).map(|c| format!("{}:{:.2}{}", c.source, c.score, if c.synced_lrc.is_some() { "/synced" } else { "" })).collect();
            match l {
                Some(l) => println!("LIVE {title} | {artist} => source={} synced={} lines={} ({:?}) top: {}", l.source, l.synced.is_some(), l.synced.as_ref().map(|s| s.len()).unwrap_or(0), started.elapsed(), top.join(", ")),
                None => println!("LIVE {title} | {artist} => NONE ({:?}) top: {}", started.elapsed(), top.join(", ")),
            }
        }
    }
}
