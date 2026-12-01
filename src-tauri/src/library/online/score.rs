//! Pure scoring and the "never force a match" decision rule. No IO here.
//!
//! A candidate is applied automatically only when ALL of these hold (see [`decide`]):
//! title similarity >= 0.9, artist similarity >= 0.85, same variant words (live / remix / ...),
//! duration within 3 s when both are known (more than 5 s apart is rejected outright),
//! overall score >= 0.85, and a clear margin (>= 0.05) over the next distinct candidate
//! (candidates that are the same recording, e.g. equal ISRC, do not compete).
//! A candidate with the same ISRC as the file is always confident.
//! Tracks without a real artist or with a generic title ("Track 01") are never auto-matched.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::library::tracks::{normalize_text, normalize_title, primary_artist};
use crate::models::{OnlineMatch, Track};

pub const TITLE_MIN: f32 = 0.90;
pub const ARTIST_MIN: f32 = 0.85;
pub const SCORE_MIN: f32 = 0.85;
pub const MARGIN: f32 = 0.05;
/// Both durations known: more than this apart is never auto-applied.
pub const DUR_AUTO_MS: u64 = 3_000;
/// More than this apart is rejected outright (score capped, never plausible).
pub const DUR_REJECT_MS: u64 = 5_000;

/// What we know about the song in the file.
#[derive(Debug, Clone, Default)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub isrc: Option<String>,
}

impl Query {
    pub fn from_track(t: &Track) -> Self {
        Query {
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone().filter(|a| !a.trim().is_empty()),
            duration_ms: t.duration_ms,
            isrc: t.isrc.clone().filter(|i| !i.trim().is_empty()),
        }
    }
}

/// Detailed comparison of one candidate against the query.
#[derive(Debug, Clone, Default)]
pub struct Scored {
    pub score: f32,
    pub title_sim: f32,
    pub artist_sim: f32,
    pub dur_diff_ms: Option<u64>,
    pub variant_ok: bool,
    pub isrc_eq: bool,
}

impl Scored {
    /// Passes the per-field thresholds (not the margin rule): good enough to be worth
    /// fetching details for and to stop searching further providers.
    pub fn plausible(&self) -> bool {
        self.isrc_eq
            || (self.variant_ok
                && self.title_sim >= TITLE_MIN
                && self.artist_sim >= ARTIST_MIN
                && self.dur_diff_ms.is_none_or(|d| d <= DUR_AUTO_MS))
    }
}

// ───────────────────────── text helpers ─────────────────────────

static EDIT_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s-\s*(single version|album version|radio edit|radio version|mono version|stereo version|mono|stereo|remaster(ed)?( version)?|\d{4} remaster(ed)?( version)?|explicit|clean)\s*$").unwrap()
});
static GENERIC_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(track|audio|song|untitled|unknown|no title|piste|pista|titel|title|recording|voice|sound|new recording|audiotrack|audio track)( \d+)?$").unwrap()
});
static ARTIST_PARTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(,|;|&|/|\+|\bfeat\b\.?|\bft\b\.?|\bfeaturing\b|\bwith\b|\bx\b|\band\b)\s*").unwrap()
});
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\(\[\{][^\)\]\}]*[\)\]\}]").unwrap());

/// Comparable title: no "(Remastered)", "feat. X" or "- Radio Edit" noise; variant brackets stay.
pub fn title_key(s: &str) -> String {
    let t = EDIT_SUFFIX.replace(s.trim(), "");
    normalize_title(&t)
}

/// Variant words that change which recording it is. They must be equal on both sides.
pub fn variants(raw: &str) -> BTreeSet<&'static str> {
    let n = normalize_text(raw);
    let toks: Vec<&str> = n.split(' ').collect();
    let mut out = BTreeSet::new();
    for (i, t) in toks.iter().enumerate() {
        let v = match *t {
            "live" => "live",
            "remix" | "remixed" | "rmx" => "remix",
            "acoustic" => "acoustic",
            "instrumental" => "instrumental",
            "karaoke" => "karaoke",
            "cover" => "cover",
            "demo" => "demo",
            "sped" => "sped",
            "slowed" => "slowed",
            "nightcore" => "nightcore",
            "reverb" => "reverb",
            "extended" => "extended",
            "mashup" => "mashup",
            "8d" => "8d",
            "unplugged" => "unplugged",
            "drumless" => "drumless",
            "stripped" => "stripped",
            "piano" => "piano",
            "orchestral" => "orchestral",
            "a" if toks.get(i + 1) == Some(&"cappella") => "acapella",
            "acapella" | "cappella" => "acapella",
            _ => continue,
        };
        out.insert(v);
    }
    out
}

fn lev(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    strsim::normalized_levenshtein(a, b) as f32
}

fn token_sorted(s: &str) -> String {
    let mut t: Vec<&str> = s.split(' ').filter(|x| !x.is_empty()).collect();
    t.sort_unstable();
    t.join(" ")
}

/// Strict similarity of two already-normalized strings (0..1).
pub fn sim(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    lev(a, b).max(lev(&token_sorted(a), &token_sorted(b)))
}

fn strip_the(s: &str) -> &str {
    s.strip_prefix("the ").unwrap_or(s)
}

fn artist_parts(raw: &str) -> Vec<String> {
    let s = BRACKETS.replace_all(raw, "");
    ARTIST_PARTS
        .split(&s)
        .map(|p| normalize_text(p))
        .map(|p| strip_the(&p).to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Artist similarity: the best match between the primary artists, or 1.0 when the two credit
/// lists share an artist ("A feat. B" vs "A").
pub fn artist_sim(a: &str, b: &str) -> f32 {
    let (pa, pb) = (primary_artist(a), primary_artist(b));
    let mut best = sim(strip_the(&pa), strip_the(&pb));
    let (la, lb) = (artist_parts(a), artist_parts(b));
    // Only the lead artists are compared, so a featured "B" alone does not match "A feat. B".
    if let (Some(fa), Some(fb)) = (la.first(), lb.first()) {
        if fa == fb {
            best = 1.0;
        } else {
            best = best.max(sim(fa, fb));
        }
    }
    best
}

/// "Unknown Artist", empty, "Various Artists" and similar are not real artists.
pub fn has_real_artist(artist: &str) -> bool {
    let n = normalize_text(artist);
    !matches!(
        n.as_str(),
        "" | "unknown" | "unknown artist" | "artist" | "various" | "various artists" | "va" | "n a" | "none" | "no artist" | "inconnu"
    ) && !n.starts_with("unknown artist")
}

/// "Track 01", "Audio", "12", single characters... carry no information to search with.
pub fn is_generic_title(title: &str) -> bool {
    let n = normalize_text(title);
    n.chars().count() < 2 || n.chars().all(|c| c.is_ascii_digit() || c == ' ') || GENERIC_TITLE.is_match(&n)
}

/// ISRC compared without dashes/spaces, upper case.
pub fn isrc_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase()
}

// ───────────────────────── scoring ─────────────────────────

fn dur_score(diff_ms: u64) -> f32 {
    match diff_ms {
        0..=1_000 => 1.0,
        1_001..=3_000 => 1.0 - 0.2 * (diff_ms - 1_000) as f32 / 2_000.0,
        3_001..=5_000 => 0.8 - 0.4 * (diff_ms - 3_000) as f32 / 2_000.0,
        _ => 0.0,
    }
}

pub fn evaluate(q: &Query, c: &OnlineMatch) -> Scored {
    let variant_ok = variants(&q.title) == variants(&c.title);
    let title_sim = if variant_ok { sim(&title_key(&q.title), &title_key(&c.title)) } else { 0.0 };
    let artist = artist_sim(&q.artist, &c.artist);
    let dur_diff_ms = match (q.duration_ms, c.duration_ms) {
        (a, Some(b)) if a > 0 && b > 0 => Some(a.abs_diff(b)),
        _ => None,
    };
    let album = match (q.album.as_deref(), c.album.as_deref()) {
        (Some(a), Some(b)) if !a.trim().is_empty() && !b.trim().is_empty() => {
            Some(sim(&title_key(a), &title_key(b)))
        }
        _ => None,
    };
    let isrc_eq = matches!((&q.isrc, &c.isrc), (Some(a), Some(b)) if !isrc_key(a).is_empty() && isrc_key(a) == isrc_key(b));

    let (mut sum, mut wsum) = (0.45 * title_sim + 0.30 * artist, 0.75);
    if let Some(d) = dur_diff_ms {
        sum += 0.15 * dur_score(d);
        wsum += 0.15;
    }
    if let Some(a) = album {
        sum += 0.10 * a;
        wsum += 0.10;
    }
    let mut score = sum / wsum;
    if !variant_ok {
        score = score.min(0.4);
    }
    if dur_diff_ms.is_some_and(|d| d > DUR_REJECT_MS) {
        score = score.min(0.5);
    }
    if isrc_eq {
        score = score.max(0.98);
    }
    Scored { score: score.clamp(0.0, 1.0), title_sim, artist_sim: artist, dur_diff_ms, variant_ok, isrc_eq }
}

/// Score every candidate (writing `score`), drop exact duplicates, best first.
pub fn rank(q: &Query, cands: Vec<OnlineMatch>) -> Vec<(OnlineMatch, Scored)> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<(OnlineMatch, Scored)> = cands
        .into_iter()
        .filter(|c| seen.insert(c.id.clone()))
        .map(|mut c| {
            let s = evaluate(q, &c);
            c.score = s.score;
            (c, s)
        })
        .collect();
    out.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    out
}

/// Same recording? Equal ISRC, or (no ISRC on either) same title, artist and length.
fn same_recording(a: &OnlineMatch, b: &OnlineMatch) -> bool {
    match (&a.isrc, &b.isrc) {
        (Some(x), Some(y)) if !isrc_key(x).is_empty() && !isrc_key(y).is_empty() => isrc_key(x) == isrc_key(y),
        (None, None) => {
            title_key(&a.title) == title_key(&b.title)
                && variants(&a.title) == variants(&b.title)
                && artist_sim(&a.artist, &b.artist) >= 0.99
                && matches!((a.duration_ms, b.duration_ms), (Some(x), Some(y)) if x.abs_diff(y) <= 1_000)
        }
        _ => false,
    }
}

/// The never-force rule. `ranked` must come from [`rank`]. Returns the index of the candidate to
/// apply (always 0) or `None`.
pub fn decide(q: &Query, ranked: &[(OnlineMatch, Scored)]) -> Option<usize> {
    let (top, s) = ranked.first()?;
    if s.isrc_eq {
        return Some(0);
    }
    if !has_real_artist(&q.artist) || is_generic_title(&q.title) {
        return None;
    }
    if !s.variant_ok || s.title_sim < TITLE_MIN || s.artist_sim < ARTIST_MIN || s.score < SCORE_MIN {
        return None;
    }
    if s.dur_diff_ms.is_some_and(|d| d > DUR_AUTO_MS) {
        return None;
    }
    // Margin over the closest candidate that is a different recording.
    for (c, cs) in &ranked[1..] {
        if same_recording(top, c) {
            continue;
        }
        if s.score - cs.score < MARGIN {
            return None;
        }
        break;
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(title: &str, artist: &str, secs: u64) -> Query {
        Query { title: title.into(), artist: artist.into(), duration_ms: secs * 1000, ..Default::default() }
    }

    fn c(id: &str, title: &str, artist: &str, secs: u64) -> OnlineMatch {
        OnlineMatch {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            duration_ms: if secs > 0 { Some(secs * 1000) } else { None },
            ..Default::default()
        }
    }

    fn run(q: &Query, cands: Vec<OnlineMatch>) -> Option<String> {
        let r = rank(q, cands);
        decide(q, &r).map(|i| r[i].0.id.clone())
    }

    #[test]
    fn exact_match_accepts() {
        let query = q("Get Lucky", "Daft Punk", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 367)]), Some("deezer:1".into()));
    }

    #[test]
    fn remastered_suffix_is_ignored() {
        let query = q("Under Pressure", "Queen", 248);
        let cands = vec![c("deezer:1", "Under Pressure (Remastered 2011)", "Queen", 248)];
        assert_eq!(run(&query, cands), Some("deezer:1".into()));
        let query = q("Under Pressure - 2011 Remaster", "Queen", 248);
        let cands = vec![c("deezer:1", "Under Pressure", "Queen", 249)];
        assert_eq!(run(&query, cands), Some("deezer:1".into()));
    }

    #[test]
    fn live_vs_studio_rejected_both_ways() {
        let query = q("Hotel California", "Eagles", 391);
        assert_eq!(run(&query, vec![c("deezer:1", "Hotel California (Live)", "Eagles", 391)]), None);
        let query = q("Hotel California (Live)", "Eagles", 391);
        assert_eq!(run(&query, vec![c("deezer:1", "Hotel California", "Eagles", 391)]), None);
        let query = q("Hotel California - Live at the Forum", "Eagles", 391);
        assert_eq!(run(&query, vec![c("deezer:1", "Hotel California", "Eagles", 391)]), None);
    }

    #[test]
    fn live_vs_live_accepts() {
        let query = q("Hotel California (Live)", "Eagles", 391);
        assert_eq!(run(&query, vec![c("deezer:1", "Hotel California (Live)", "Eagles", 392)]), Some("deezer:1".into()));
    }

    #[test]
    fn remix_vs_original_rejected() {
        let query = q("Cola", "Camelphat", 200);
        assert_eq!(run(&query, vec![c("deezer:1", "Cola (Club Remix)", "Camelphat", 200)]), None);
        let query = q("Cola (Remix)", "Camelphat", 200);
        assert_eq!(run(&query, vec![c("deezer:1", "Cola", "Camelphat", 200)]), None);
    }

    #[test]
    fn other_arrangements_rejected() {
        let query = q("Get Lucky", "Daft Punk", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky (Drumless Edition)", "Daft Punk", 367)]), None);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky (Piano Version)", "Daft Punk", 367)]), None);
    }

    #[test]
    fn sped_up_and_slowed_rejected() {
        let query = q("Blinding Lights", "The Weeknd", 200);
        assert_eq!(run(&query, vec![c("deezer:1", "Blinding Lights (Sped Up)", "The Weeknd", 200)]), None);
        assert_eq!(run(&query, vec![c("deezer:1", "Blinding Lights - Slowed + Reverb", "The Weeknd", 200)]), None);
    }

    #[test]
    fn wrong_artist_same_title_rejected() {
        let query = q("Hurt", "Nine Inch Nails", 373);
        assert_eq!(run(&query, vec![c("deezer:1", "Hurt", "Johnny Cash", 218)]), None);
        // even with a matching duration
        let query = q("Hurt", "Nine Inch Nails", 218);
        assert_eq!(run(&query, vec![c("deezer:1", "Hurt", "Johnny Cash", 218)]), None);
    }

    #[test]
    fn duration_off_by_eight_seconds_rejected() {
        let query = q("Get Lucky", "Daft Punk", 367);
        let r = rank(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 375)]);
        assert!(r[0].1.score <= 0.5);
        assert_eq!(decide(&query, &r), None);
    }

    #[test]
    fn duration_off_by_four_seconds_not_auto() {
        let query = q("Get Lucky", "Daft Punk", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 371)]), None);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 369)]), Some("deezer:1".into()));
    }

    #[test]
    fn unknown_artist_and_generic_titles_rejected() {
        for artist in ["Unknown Artist", "", "unknown", "Various Artists"] {
            let query = q("Get Lucky", artist, 367);
            assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 367)]), None, "{artist}");
        }
        for title in ["Track 01", "Audio", "01", "12345", "Untitled", "Track", "x"] {
            let query = q(title, "Daft Punk", 367);
            assert_eq!(run(&query, vec![c("deezer:1", title, "Daft Punk", 367)]), None, "{title}");
        }
        assert!(is_generic_title("Track 01") && is_generic_title("Audio") && !is_generic_title("Audio Bullys"));
        assert!(has_real_artist("Daft Punk") && !has_real_artist("Unknown Artist"));
    }

    #[test]
    fn feat_variations_accept() {
        let query = q("Get Lucky (feat. Pharrell Williams)", "Daft Punk", 367);
        let cands = vec![c("deezer:1", "Get Lucky (feat. Pharrell Williams and Nile Rodgers)", "Daft Punk", 367)];
        assert_eq!(run(&query, cands), Some("deezer:1".into()));
        let query = q("Get Lucky", "Daft Punk feat. Pharrell Williams", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 367)]), Some("deezer:1".into()));
        let query = q("Get Lucky", "Daft Punk, Pharrell Williams & Nile Rodgers", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 367)]), Some("deezer:1".into()));
        let query = q("Get Lucky ft. Pharrell", "Daft Punk", 367);
        assert_eq!(run(&query, vec![c("itunes:1", "Get Lucky", "Daft Punk, Pharrell Williams", 369)]), Some("itunes:1".into()));
    }

    #[test]
    fn the_prefix_and_accents_do_not_matter() {
        let query = q("Beyoncé Song", "The Beatles", 200);
        assert_eq!(run(&query, vec![c("deezer:1", "Beyonce Song", "Beatles", 200)]), Some("deezer:1".into()));
    }

    #[test]
    fn featured_artist_alone_is_not_the_artist() {
        let query = q("Get Lucky", "Pharrell Williams", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk, Pharrell Williams", 367)]), None);
    }

    #[test]
    fn isrc_equality_accepts_even_with_poor_tags() {
        let mut query = q("track 01", "Unknown Artist", 100);
        query.isrc = Some("US-QX9-13-00108".into());
        let mut cand = c("deezer:1", "Get Lucky", "Daft Punk", 367);
        cand.isrc = Some("USQX91300108".into());
        assert_eq!(run(&query, vec![cand.clone()]), Some("deezer:1".into()));
        // different ISRC does not help
        cand.isrc = Some("USQX91300999".into());
        assert_eq!(run(&query, vec![cand]), None);
    }

    #[test]
    fn near_identical_candidates_without_margin_rejected() {
        let query = q("Home", "Phillip Phillips", 240);
        let mut a = c("deezer:1", "Home", "Phillip Phillips", 240);
        let mut b = c("deezer:2", "Home", "Phillip Phillips", 242);
        a.isrc = Some("USUM71200001".into());
        b.isrc = Some("USUM71200002".into());
        assert_eq!(run(&query, vec![a.clone(), b.clone()]), None);
        // same ISRC: the candidates agree, so the best one is accepted
        b.isrc = a.isrc.clone();
        assert!(run(&query, vec![a, b]).is_some());
    }

    #[test]
    fn same_song_on_two_albums_without_isrc_agrees() {
        let query = q("Home", "Phillip Phillips", 240);
        let a = c("itunes:1", "Home", "Phillip Phillips", 240);
        let b = c("itunes:2", "Home", "Phillip Phillips", 240);
        assert!(run(&query, vec![a, b]).is_some());
    }

    #[test]
    fn clear_winner_over_weaker_candidates_accepts() {
        let query = q("Home", "Phillip Phillips", 240);
        let cands = vec![
            c("deezer:2", "Home Sweet Home", "Phillip Phillips", 240),
            c("deezer:1", "Home", "Phillip Phillips", 241),
            c("deezer:3", "Home", "Phillip Phillips Tribute Band", 240),
        ];
        assert_eq!(run(&query, cands), Some("deezer:1".into()));
    }

    #[test]
    fn album_breaks_ties() {
        let mut query = q("Home", "Phillip Phillips", 240);
        query.album = Some("The World from the Side of the Moon".into());
        let mut a = c("deezer:1", "Home", "Phillip Phillips", 240);
        a.album = Some("The World from the Side of the Moon".into());
        let mut b = c("deezer:2", "Home", "Phillip Phillips", 243);
        b.album = Some("Now That's What I Call Music".into());
        a.isrc = Some("USUM71200001".into());
        b.isrc = Some("USUM71200002".into());
        assert_eq!(run(&query, vec![b, a]), Some("deezer:1".into()));
    }

    #[test]
    fn unrelated_title_rejected() {
        let query = q("Get Lucky", "Daft Punk", 367);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky Charm", "Daft Punk", 367)]), None);
        assert_eq!(run(&query, vec![]), None);
    }

    #[test]
    fn unknown_duration_still_requires_title_and_artist() {
        let mut query = q("Get Lucky", "Daft Punk", 0);
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 0)]), Some("deezer:1".into()));
        query.artist = "Dave Punk".into();
        assert_eq!(run(&query, vec![c("deezer:1", "Get Lucky", "Daft Punk", 0)]), None);
    }
}
