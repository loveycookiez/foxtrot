//! Candidate search + scoring. Accuracy over speed: every candidate gets an explicit,
//! explainable score; wrong versions (live, covers, sped up, wrong duration...) are penalized.
use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::metadata::{clean_channel, is_topic_channel, norm, norm_title, split_artists, strip_noise};
use super::ytdlp::{self, Entry};
use super::Ctx;
use crate::error::AppResult;
use crate::models::MatchCandidate;

/// What we are looking for.
#[derive(Debug, Clone, Default)]
pub struct SourceInfo {
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
}

/// A raw search hit before scoring.
#[derive(Debug, Clone, Default)]
pub struct RawCandidate {
    pub url: String,
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration_ms: Option<u64>,
    pub thumbnail: Option<String>,
    /// Came from a YT Music "songs" search.
    pub ytm_song: bool,
    /// Top hit of an ISRC search on YT Music.
    pub isrc_hit: bool,
}

static REMASTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d{4} )?remaster(?:ed)?(?: \d{4})?\b|\b(?:single|album|radio|original|mono|stereo) version\b|\bdeluxe(?: edition)?\b").unwrap());

/// Variant keywords: (label, regex over normalized text).
static VARIANTS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    let list: &[(&str, &str)] = &[
        ("live", r"\blive\b"),
        ("cover", r"\bcovers?\b|\bcovered by\b"),
        ("remix", r"\bremix(?:ed)?\b|\brmx\b|\bbootleg\b|\bflip\b"),
        ("sped up", r"\bsped up\b|\bspeed up\b|\bspeedup\b|\bsped\b"),
        ("slowed", r"\bslowed\b|\bslow version\b"),
        ("nightcore", r"\bnightcore\b"),
        ("8d audio", r"\b8d\b|\b16d\b"),
        ("karaoke", r"\bkaraoke\b|\bbacking track\b|\bsing along\b"),
        ("instrumental", r"\binstrumental\b"),
        ("acoustic", r"\bacoustic\b|\bunplugged\b"),
        ("reverb", r"\breverb\b"),
        ("extended", r"\bextended\b"),
        ("mashup", r"\bmash ?up\b"),
        ("reaction", r"\breaction\b|\breacts?\b"),
        ("long loop", r"\b\d+ ?(?:hours?|hrs?)\b|\bloop(?:ed)?\b"),
        ("bass boosted", r"\bbass boosted\b|\bbass boost\b"),
        ("tutorial", r"\btutorial\b|\bhow to play\b|\blesson\b"),
        ("piano/guitar version", r"\bpiano (?:version|cover)\b|\bguitar (?:version|cover|lesson)\b"),
        ("reversed", r"\breversed\b"),
        ("demo", r"\bdemo\b"),
    ];
    list.iter().map(|(n, p)| (*n, Regex::new(p).unwrap())).collect()
});

fn dice(a: &str, b: &str) -> f64 {
    let ta: Vec<&str> = a.split_whitespace().collect();
    let tb: Vec<&str> = b.split_whitespace().collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let sb: HashSet<&str> = tb.iter().copied().collect();
    let sa: HashSet<&str> = ta.iter().copied().collect();
    let inter = sa.intersection(&sb).count();
    2.0 * inter as f64 / (sa.len() + sb.len()) as f64
}

pub fn title_similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    0.5 * dice(a, b) + 0.5 * strsim::jaro_winkler(a, b)
}

fn contains_loose(hay: &str, needle: &str) -> bool {
    if needle.len() < 2 {
        return false;
    }
    let h = format!(" {hay} ");
    if h.contains(&format!(" {needle} ")) {
        return true;
    }
    let hs: String = hay.split_whitespace().collect();
    let ns: String = needle.split_whitespace().collect();
    ns.len() >= 4 && hs.contains(&ns)
}

/// Strip a leading "Artist - " from a candidate title when it names one of the artists.
fn strip_artist_prefix(title: &str, artists_n: &[String]) -> String {
    for sep in [" - ", " – ", " — ", ": "] {
        if let Some((l, r)) = title.split_once(sep) {
            let ln = norm(l);
            if artists_n.iter().any(|a| contains_loose(&ln, a) || contains_loose(a, &ln)) && !ln.is_empty() {
                return r.to_string();
            }
        }
    }
    title.to_string()
}

fn clean_cmp_title(s: &str) -> String {
    let n = norm_title(s);
    REMASTER.replace_all(&n, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Score one candidate against the source. Returns a MatchCandidate (0..1) with reasons.
pub fn score(src: &SourceInfo, c: &RawCandidate) -> MatchCandidate {
    let mut reasons: Vec<String> = Vec::new();
    let artists: Vec<String> = split_artists(&src.artist).iter().map(|a| norm(a)).filter(|a| !a.is_empty()).collect();
    let chan_clean = clean_channel(&c.channel);
    let chan_n = norm(&chan_clean);
    let cand_title_raw = strip_noise(&c.title);
    let cand_title_n_full = norm(&c.title);
    let src_title_n_full = norm(&src.title);

    // ---- title ----
    let cand_core = strip_artist_prefix(&cand_title_raw, &artists);
    let a = clean_cmp_title(&src.title);
    let b = clean_cmp_title(&cand_core);
    let sim = title_similarity(&a, &b);
    reasons.push(format!("title match {:.0}%", sim * 100.0));

    // ---- artist ----
    let topic = is_topic_channel(&c.channel);
    let artist_score = if artists.is_empty() {
        reasons.push("source artist unknown".into());
        0.6
    } else {
        let main = &artists[0];
        let in_chan = contains_loose(&chan_n, main) || contains_loose(main, &chan_n) && chan_n.len() >= 3;
        let in_title = contains_loose(&cand_title_n_full, main);
        let other = artists.iter().skip(1).any(|x| contains_loose(&chan_n, x) || contains_loose(&cand_title_n_full, x));
        let fuzzy = !chan_n.is_empty() && strsim::jaro_winkler(&chan_n, main) > 0.9;
        if in_chan {
            reasons.push(format!("artist in channel ({chan_clean})"));
            1.0
        } else if in_title {
            reasons.push("artist in title (not channel)".into());
            0.75
        } else if other {
            reasons.push("secondary artist found".into());
            0.7
        } else if fuzzy {
            reasons.push(format!("channel ~ artist ({chan_clean})"));
            0.8
        } else {
            reasons.push(format!("artist not found (channel: {chan_clean})"));
            0.0
        }
    };

    // ---- duration ----
    let mut rejected = false;
    let mut penalty = 0.0f64;
    let dur_score = match (src.duration_ms, c.duration_ms) {
        (Some(s), Some(d)) => {
            let diff = (s as i64 - d as i64).abs() as f64 / 1000.0;
            if diff <= 3.0 {
                reasons.push(format!("duration {:+.0}s", (d as f64 - s as f64) / 1000.0));
                1.0
            } else if diff <= 7.0 {
                reasons.push(format!("duration {:+.0}s (ok)", (d as f64 - s as f64) / 1000.0));
                0.6
            } else if diff <= 20.0 {
                reasons.push(format!("penalty: duration off by {diff:.0}s"));
                penalty += 0.15;
                0.0
            } else {
                reasons.push(format!("rejected: duration off by {diff:.0}s"));
                rejected = true;
                0.0
            }
        }
        (Some(_), None) => {
            reasons.push("candidate duration unknown".into());
            0.3
        }
        (None, _) => {
            reasons.push("source duration unknown".into());
            0.6
        }
    };

    // ---- unwanted variants ----
    let hay = format!("{} {}", cand_title_n_full, if matches!(c.channel.as_str(), "") { String::new() } else { norm(&c.channel) });
    let mut vpen = 0.0;
    for (label, re) in VARIANTS.iter() {
        if re.is_match(&hay) && !re.is_match(&src_title_n_full) && !re.is_match(&norm(&src.artist)) {
            reasons.push(format!("penalty: {label}"));
            vpen += 0.35;
        }
    }
    penalty += f64::min(vpen, 0.6);
    // third-party "lyrics" uploads are acceptable but never preferred over the artist's own audio
    if artist_score < 1.0 && cand_title_n_full.contains(" lyrics") && !src_title_n_full.contains("lyrics") {
        reasons.push("penalty: third-party lyrics upload".into());
        penalty += 0.08;
    }

    // ---- bonuses ----
    let mut bonus = 0.0;
    if artist_score >= 0.8 {
        if topic {
            bonus += 0.06;
            reasons.push("auto-generated Topic channel".into());
        } else if c.channel.to_lowercase().contains("vevo") || norm(&c.channel).contains("official") || cand_title_n_full.contains("official audio") || cand_title_n_full.contains("official video") {
            bonus += 0.04;
            reasons.push("official channel/upload".into());
        }
    }
    if c.ytm_song {
        bonus += 0.05;
        reasons.push("YT Music song".into());
    }
    if c.isrc_hit && sim >= 0.6 {
        bonus += 0.08;
        reasons.push("ISRC search hit".into());
    }

    if artist_score < 0.3 && !artists.is_empty() {
        penalty += 0.15;
    }
    if sim < 0.5 {
        penalty += 0.2;
    }

    let mut total = 0.45 * sim + 0.30 * artist_score + 0.25 * dur_score + bonus - penalty;
    total = total.clamp(0.0, 1.0);
    if rejected {
        total = total.min(0.2);
    }
    MatchCandidate {
        url: c.url.clone(),
        title: c.title.clone(),
        channel: c.channel.clone(),
        duration_ms: c.duration_ms,
        thumbnail_url: c.thumbnail.clone(),
        score: total as f32,
        reasons,
    }
}

pub fn watch_url(e: &Entry) -> String {
    if !e.id.is_empty() && e.id.len() == 11 && (e.url.contains("youtube.com") || e.url.contains("youtu.be")) {
        format!("https://www.youtube.com/watch?v={}", e.id)
    } else {
        e.url.clone()
    }
}

fn to_raw(e: Entry, ytm: bool, isrc_hit: bool) -> RawCandidate {
    RawCandidate {
        url: watch_url(&e),
        id: e.id,
        title: e.title,
        channel: e.channel,
        duration_ms: e.duration_ms,
        thumbnail: e.thumbnail,
        ytm_song: ytm,
        isrc_hit,
    }
}

async fn hydrate(ctx: &Ctx, mut e: Entry) -> Entry {
    let url = watch_url(&e);
    if let Ok(v) = ytdlp::run_json(ctx, &["-J", "--no-playlist", "--skip-download", &url], 40).await {
        if let Some(full) = ytdlp::parse_entry(&v) {
            if e.channel.is_empty() {
                let artist = ytdlp::jstr(&v, "artist");
                e.channel = if full.channel.is_empty() { artist.unwrap_or_default() } else { full.channel };
            }
            if e.duration_ms.is_none() {
                e.duration_ms = full.duration_ms;
            }
            if e.thumbnail.is_none() {
                e.thumbnail = full.thumbnail;
            }
        }
    }
    e
}

async fn ytm_search(ctx: &Ctx, query: &str, isrc: bool) -> Vec<RawCandidate> {
    let url = ytdlp::ytm_search_url(query);
    match ytdlp::flat(ctx, &url, 45).await {
        Ok(v) => {
            let entries: Vec<Entry> = ytdlp::parse_entries(&v).into_iter().take(8).collect();
            // flat YT Music results carry no channel/duration: hydrate the top ones
            let hydrated = futures_util::future::join_all(entries.into_iter().enumerate().map(|(i, e)| async move {
                if i < 5 && (e.channel.is_empty() || e.duration_ms.is_none()) {
                    hydrate(ctx, e).await
                } else {
                    e
                }
            }))
            .await;
            hydrated.into_iter().enumerate().map(|(i, e)| to_raw(e, true, isrc && i < 2)).collect()
        }
        Err(e) => {
            log::warn!("ytm search failed for {query:?}: {e}");
            vec![]
        }
    }
}

async fn yt_search(ctx: &Ctx, query: &str) -> Vec<RawCandidate> {
    let target = format!("ytsearch8:{query}");
    match ytdlp::flat(ctx, &target, 45).await {
        Ok(v) => ytdlp::parse_entries(&v).into_iter().map(|e| to_raw(e, false, false)).collect(),
        Err(e) => {
            log::warn!("youtube search failed for {query:?}: {e}");
            vec![]
        }
    }
}

fn rank(src: &SourceInfo, raws: Vec<RawCandidate>) -> Vec<MatchCandidate> {
    let mut seen = HashSet::new();
    let mut out: Vec<MatchCandidate> = raws
        .into_iter()
        .filter(|r| seen.insert(if r.id.is_empty() { r.url.clone() } else { r.id.clone() }))
        .map(|r| score(src, &r))
        .collect();
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(8);
    out
}

/// Find and rank candidates for a source track.
pub async fn find(ctx: &Ctx, src: &SourceInfo, prefer_ytm: bool, auto_accept: f32) -> AppResult<Vec<MatchCandidate>> {
    let q = format!("{} {}", src.artist, src.title).trim().to_string();
    let mut raws: Vec<RawCandidate> = Vec::new();
    if prefer_ytm {
        let isrc_fut = async {
            match &src.isrc {
                Some(i) if !i.is_empty() => ytm_search(ctx, i, true).await,
                _ => vec![],
            }
        };
        let (a, b) = tokio::join!(isrc_fut, ytm_search(ctx, &q, false));
        raws.extend(a);
        raws.extend(b);
        let ranked = rank(src, raws.clone());
        if ranked.first().map(|c| c.score >= auto_accept.max(0.85)).unwrap_or(false) {
            return Ok(ranked);
        }
    }
    let yt_q = if src.artist.is_empty() { src.title.clone() } else { format!("{} - {}", src.artist, src.title) };
    raws.extend(yt_search(ctx, &yt_q).await);
    Ok(rank(src, raws))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Accept,
    Review,
    Fail,
}

pub fn decide(cands: &[MatchCandidate], auto_accept: f32, min_score: f32) -> Decision {
    match cands.first() {
        Some(c) if c.score >= auto_accept => Decision::Accept,
        Some(c) if c.score >= min_score => Decision::Review,
        _ => Decision::Fail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bl() -> SourceInfo {
        SourceInfo {
            title: "Blinding Lights".into(),
            artist: "The Weeknd".into(),
            duration_ms: Some(200_040),
            isrc: Some("USUG11904206".into()),
        }
    }
    fn cand(title: &str, channel: &str, dur_s: u64) -> RawCandidate {
        RawCandidate {
            url: format!("https://youtube.com/watch?v={title}"),
            id: title.into(),
            title: title.into(),
            channel: channel.into(),
            duration_ms: Some(dur_s * 1000),
            ..Default::default()
        }
    }

    #[test]
    fn topic_channel_exact_is_top() {
        let s = score(&bl(), &cand("Blinding Lights", "The Weeknd - Topic", 200));
        assert!(s.score >= 0.95, "{s:?}");
    }

    #[test]
    fn official_video_ok_when_duration_close() {
        let s = score(&bl(), &cand("The Weeknd - Blinding Lights (Official Video)", "TheWeekndVEVO", 203));
        assert!(s.score >= 0.85, "{s:?}");
    }

    #[test]
    fn official_video_with_intro_rejected_by_duration() {
        let s = score(&bl(), &cand("The Weeknd - Blinding Lights (Official Video)", "TheWeekndVEVO", 262));
        assert!(s.score < 0.3, "{s:?}");
    }

    #[test]
    fn live_version_below_auto_accept() {
        let s = score(&bl(), &cand("The Weeknd - Blinding Lights (Live)", "The Weeknd", 201));
        assert!(s.score < 0.78, "{s:?}");
        assert!(s.reasons.iter().any(|r| r.contains("live")));
    }

    #[test]
    fn sped_up_penalized() {
        let s = score(&bl(), &cand("Blinding Lights (Sped Up)", "The Weeknd", 199));
        assert!(s.score < 0.78, "{s:?}");
        let s2 = score(&bl(), &cand("The Weeknd - Blinding Lights (Slowed + Reverb)", "Some Channel", 245));
        assert!(s2.score < 0.4, "{s2:?}");
    }

    #[test]
    fn wrong_artist_cover() {
        let s = score(&bl(), &cand("Blinding Lights", "Random Guy", 200));
        assert!(s.score < 0.78, "{s:?}");
        let s = score(&bl(), &cand("Blinding Lights (Cover)", "Random Guy", 200));
        assert!(s.score < 0.5, "{s:?}");
    }

    #[test]
    fn duration_mismatch_rejected() {
        let s = score(&bl(), &cand("Blinding Lights", "The Weeknd - Topic", 232));
        assert!(s.score <= 0.2, "{s:?}");
    }

    #[test]
    fn different_song_same_artist() {
        let s = score(&bl(), &cand("The Weeknd - Starboy", "The Weeknd - Topic", 230));
        assert!(s.score < 0.5, "{s:?}");
    }

    #[test]
    fn source_with_remix_keeps_remix() {
        let src = SourceInfo { title: "Levitating (Remix)".into(), artist: "Dua Lipa".into(), duration_ms: Some(203_000), isrc: None };
        let s = score(&src, &cand("Levitating (Remix)", "Dua Lipa - Topic", 203));
        assert!(s.score >= 0.9, "{s:?}");
    }

    #[test]
    fn remastered_suffix_in_source() {
        let src = SourceInfo { title: "Bohemian Rhapsody - Remastered 2011".into(), artist: "Queen".into(), duration_ms: Some(354_000), isrc: None };
        let s = score(&src, &cand("Bohemian Rhapsody", "Queen Official", 355));
        assert!(s.score >= 0.9, "{s:?}");
    }

    #[test]
    fn ranking_order_and_decision() {
        let raws = vec![
            cand("Blinding Lights (Live)", "The Weeknd", 201),
            cand("Blinding Lights", "The Weeknd - Topic", 200),
            cand("Blinding Lights", "Random Guy", 200),
        ];
        let r = rank(&bl(), raws);
        assert_eq!(r[0].channel, "The Weeknd - Topic");
        assert_eq!(decide(&r, 0.78, 0.45), Decision::Accept);
        assert_eq!(decide(&r[1..], 0.78, 0.45), Decision::Review);
        assert_eq!(decide(&[], 0.78, 0.45), Decision::Fail);
    }
}
