//! Query cleaning and candidate scoring for lyrics search. Pure functions, no IO.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::models::LyricsCandidate;

/// Short ASCII tokens that mark a bracketed segment as noise (whole-token match).
const NOISE_TOKENS: &[&str] = &["hd", "hq", "4k", "8k", "mv", "pv", "ost", "cc", "feat", "ft", "featuring", "prod", "audio", "video", "official", "topic"];
/// Longer phrases that mark a segment as noise (substring match on lowercase NFKC text).
const NOISE_PHRASES: &[&str] = &[
    "official", "music video", "lyric", "歌詞", "広告", "visualizer", "visualiser", "full version", "full ver", "tvアニメ", "アニメ", "主題歌",
    "オープニング", "エンディング", "公式", "オフィシャル", "ミュージックビデオ", "teaser", "trailer", "remaster", "歌ってみた", "字幕", "高画質",
    "高音質", "m/v", "prod.", "prod by",
];

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]*\)|\[[^\[\]]*\]|【[^】]*】|〖[^〗]*〗|『[^』]*』").unwrap());
static CORNER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"「([^」]*)」").unwrap());
static LEAD_BRACKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:\[([^\]]+)\]|【([^】]+)】)\s*(.+)$").unwrap());
static FEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[\s(\[]*\b(?:feat|ft|featuring)\b\.?.*$").unwrap());
static DASH_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[-–—−‐]\s+|\s*\|\s*").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static ARTIST_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+/\s+|[、;；]|,\s+|\s+(?:feat|ft)\.?\s+|\s+[x×]\s+").unwrap());

fn nfkc(s: &str) -> String {
    s.nfkc().collect()
}

/// True when the text is empty or only video/promo noise.
fn is_noise(inner: &str) -> bool {
    let l = inner.trim().to_lowercase();
    if l.is_empty() {
        return true;
    }
    if NOISE_PHRASES.iter().any(|w| l.contains(w)) {
        return true;
    }
    l.split(|c: char| !c.is_alphanumeric()).any(|t| NOISE_TOKENS.contains(&t))
}

fn squash(s: &str) -> String {
    SPACES
        .replace_all(s, " ")
        .trim()
        .trim_matches(|c: char| matches!(c, '-' | '–' | '—' | '|' | ',' | '/' | ':' | '・'))
        .trim()
        .to_string()
}

/// Remove noisy bracket groups repeatedly (handles nesting). Non-noise brackets are kept.
fn strip_noise_brackets(s: &str) -> String {
    let mut cur = s.to_string();
    loop {
        let next = BRACKETS
            .replace_all(&cur, |c: &regex::Captures| {
                let m = &c[0];
                let inner: String = m.chars().skip(1).take(m.chars().count().saturating_sub(2)).collect();
                if is_noise(&inner) {
                    String::new()
                } else {
                    m.to_string()
                }
            })
            .into_owned();
        if next == cur {
            return cur;
        }
        cur = next;
    }
}

/// Result of cleaning a raw (YouTube-style) title.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CleanTitle {
    pub title: String,
    /// Artist found inside the title ("[Artist]Title", "Artist - Title", "Title , Artist - ...").
    pub artist: Option<String>,
}

/// Clean a noisy title. `known_artist` (the track's artist tag) helps decide the order in "A - B".
pub fn clean_title(raw: &str, known_artist: &str) -> CleanTitle {
    let mut s = nfkc(raw);
    let mut artist: Option<String> = None;

    // "[Artist]Title" prefix
    if let Some(c) = LEAD_BRACKET.captures(&s) {
        let inner = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
        let rest = c[3].to_string();
        if !is_noise(&inner) && !rest.trim().is_empty() {
            artist = Some(inner);
            s = rest;
        }
    }

    s = strip_noise_brackets(&s);
    s = FEAT.replace(&s, "").into_owned();

    // 「Title」: keep the content when it is the real title (the last one wins).
    if let Some(inner) = CORNER.captures_iter(&s).last().map(|c| c[1].trim().to_string()) {
        let outside = strip_noise_brackets(&squash(&CORNER.replace_all(&s, " ")));
        if inner.is_empty() {
            s = outside;
        } else if is_noise(&outside) {
            s = inner;
        } else {
            // "Artist「Title」": the outside is the artist, the inside is the title.
            if artist.is_none() {
                artist = Some(squash(&outside));
            }
            s = inner;
        }
    }

    // "Artist - Title" / "Title , Artist - ...": ignore noise parts such as "Remastered 2011".
    let parts: Vec<String> = DASH_SPLIT.split(&s).map(squash).filter(|p| !p.is_empty() && !is_noise(p)).collect();
    if parts.len() >= 2 {
        let (a, b) = (parts[0].clone(), parts[1].clone());
        if let Some((t, ar)) = a.split_once(" , ") {
            s = t.trim().to_string();
            artist = artist.or_else(|| Some(ar.trim().to_string()));
        } else if known_artist.trim().is_empty() || similarity(&a, known_artist) >= similarity(&b, known_artist) {
            artist = artist.or(Some(a));
            s = b;
        } else {
            artist = artist.or(Some(b));
            s = a;
        }
    } else if parts.len() == 1 {
        s = parts[0].clone();
        if let Some((t, ar)) = s.clone().split_once(" , ") {
            s = t.to_string();
            artist = artist.or(Some(ar.to_string()));
        }
    }

    s = strip_noise_brackets(&s);
    s = FEAT.replace(&s, "").into_owned();
    CleanTitle { title: squash(&s), artist: artist.map(|a| squash(&a)).filter(|a| !a.is_empty()) }
}

/// "ヨルシカ / n-buna" -> ["ヨルシカ", "n-buna"]. `AC/DC` stays intact (needs spaces around `/`).
pub fn split_artists(raw: &str) -> Vec<String> {
    let s = nfkc(raw);
    let v: Vec<String> = ARTIST_SEP.split(&s).map(squash).filter(|a| !a.is_empty()).collect();
    if v.is_empty() {
        Some(squash(&s)).filter(|a| !a.is_empty()).into_iter().collect()
    } else {
        v
    }
}

#[cfg(test)]
pub fn primary_artist(raw: &str) -> String {
    split_artists(raw).into_iter().next().unwrap_or_default()
}

/// Everything needed to search and score for one track.
#[derive(Debug, Clone)]
pub struct Plan {
    pub title: String,
    /// Possible artists, primary first (tag artist parts, then the one found in the title).
    pub artists: Vec<String>,
    pub queries: Vec<String>,
}

pub fn plan(raw_title: &str, raw_artist: &str) -> Plan {
    let ct = clean_title(raw_title, raw_artist);
    let mut artists = split_artists(raw_artist);
    if let Some(a) = &ct.artist {
        for p in split_artists(a) {
            if !artists.iter().any(|x| norm(x) == norm(&p)) {
                artists.push(p);
            }
        }
    }
    let title = if ct.title.is_empty() { squash(&nfkc(raw_title)) } else { ct.title };
    let mut queries: Vec<String> = Vec::new();
    let mut push = |q: String| {
        let q = squash(&q);
        if !q.is_empty() && !queries.contains(&q) {
            queries.push(q);
        }
    };
    if let Some(a) = artists.first() {
        push(format!("{title} {a}"));
    }
    push(title.clone());
    if let Some(a) = ct.artist.as_ref().filter(|a| artists.first().map(|f| norm(f) != norm(a)).unwrap_or(true)) {
        push(format!("{title} {a}"));
    }
    Plan { title, artists, queries }
}

// ───────────────────────── scoring ─────────────────────────

/// NFKC + lowercase, alphanumerics only (spaces and punctuation removed).
pub fn norm(s: &str) -> String {
    s.nfkc().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// 0..1 similarity of two strings; CJK-aware (character bigram Dice) and punctuation-insensitive.
pub fn similarity(a: &str, b: &str) -> f64 {
    let (na, nb) = (norm(a), norm(b));
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (na.chars().collect(), nb.chars().collect());
    let (short, long) = if ca.len() <= cb.len() { (&na, &nb) } else { (&nb, &na) };
    let contain = if short.chars().count() >= 2 && long.contains(short.as_str()) {
        0.8 + 0.15 * short.chars().count() as f64 / long.chars().count() as f64
    } else {
        0.0
    };
    let base = dice(&ca, &cb);
    base.max(contain)
}

fn dice(a: &[char], b: &[char]) -> f64 {
    if a.len() < 2 || b.len() < 2 {
        return if a == b { 1.0 } else { 0.0 };
    }
    let ga: Vec<(char, char)> = a.windows(2).map(|w| (w[0], w[1])).collect();
    let mut gb: Vec<(char, char)> = b.windows(2).map(|w| (w[0], w[1])).collect();
    let mut hit = 0usize;
    for g in &ga {
        if let Some(i) = gb.iter().position(|x| x == g) {
            gb.swap_remove(i);
            hit += 1;
        }
    }
    2.0 * hit as f64 / (a.len() - 1 + b.len() - 1) as f64
}

/// Target the candidates are scored against.
#[derive(Debug, Clone)]
pub struct Target {
    pub title: String,
    pub artists: Vec<String>,
    pub duration_ms: u64,
}

impl Target {
    pub fn from_plan(p: &Plan, duration_ms: u64) -> Self {
        Self { title: p.title.clone(), artists: p.artists.clone(), duration_ms }
    }
}

/// (closeness 0..1, penalty to subtract)
fn duration_score(target_ms: u64, cand_ms: Option<u64>) -> (f64, f64) {
    match (target_ms, cand_ms) {
        (t, Some(c)) if t > 0 && c > 0 => {
            let d = (t as f64 - c as f64).abs() / 1000.0;
            if d <= 3.0 {
                (1.0, 0.0)
            } else if d <= 10.0 {
                (1.0 - (d - 3.0) / 7.0 * 0.6, 0.0)
            } else {
                (0.0, if d > 20.0 { 0.3 } else { 0.2 })
            }
        }
        _ => (0.5, 0.0),
    }
}

/// Score 0..1 for a candidate against the target.
pub fn score(t: &Target, c: &LyricsCandidate) -> f32 {
    let ct = clean_title(&c.title, &t.artists.join(" "));
    let title_sim = similarity(&t.title, &c.title).max(if ct.title.is_empty() { 0.0 } else { similarity(&t.title, &ct.title) });
    let cand_artists: Vec<String> = split_artists(&c.artist).into_iter().chain(ct.artist).collect();
    let artist_sim = if t.artists.is_empty() || cand_artists.is_empty() {
        0.5
    } else {
        t.artists.iter().flat_map(|a| cand_artists.iter().map(move |b| similarity(a, b))).fold(0.0, f64::max)
    };
    let (dur, penalty) = duration_score(t.duration_ms, c.duration_ms);
    let synced = c.synced_lrc.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let mut s = 0.55 * title_sim + 0.2 * artist_sim + 0.2 * dur + if synced { 0.05 } else { 0.0 } - penalty;
    if title_sim < 0.6 {
        s *= 0.6;
    }
    s.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ct(raw: &str, artist: &str) -> (String, Option<String>) {
        let c = clean_title(raw, artist);
        (c.title, c.artist)
    }

    #[test]
    fn prefix_artist() {
        assert_eq!(ct("[Ado]エンゼルシーク", "Ado"), ("エンゼルシーク".into(), Some("Ado".into())));
    }

    #[test]
    fn fullwidth_noise() {
        assert_eq!(ct("あぶく（OFFICIAL VIDEO）", "ヨルシカ").0, "あぶく");
        assert_eq!(ct("夜に駆ける【Official Music Video】", "YOASOBI").0, "夜に駆ける");
        assert_eq!(ct("Lemon (Lyrics)", "米津玄師").0, "Lemon");
        assert_eq!(ct("花に嵐 【歌詞付き】", "x").0, "花に嵐");
        // real parenthesised content survives
        assert_eq!(ct("Song (Acoustic)", "x").0, "Song (Acoustic)");
    }

    #[test]
    fn ad_free_prefix_dropped() {
        let (t, a) = ct("[広告なし]ヨルシカ メドレー", "ヨルシカ");
        assert_eq!(t, "ヨルシカ メドレー");
        assert_eq!(a, None);
    }

    #[test]
    fn corner_brackets() {
        assert_eq!(ct("「ただ君に晴れ」", "ヨルシカ").0, "ただ君に晴れ");
        assert_eq!(ct("TVアニメ「推しの子」OP 「アイドル」", "YOASOBI").0, "アイドル");
        assert_eq!(ct("ヨルシカ「ただ君に晴れ」", "ヨルシカ"), ("ただ君に晴れ".into(), Some("ヨルシカ".into())));
    }

    #[test]
    fn feat_removed() {
        assert_eq!(ct("Song Name (feat. Someone)", "A").0, "Song Name");
        assert_eq!(ct("Song Name ft. Someone Else", "A").0, "Song Name");
    }

    #[test]
    fn dash_split() {
        assert_eq!(ct("Alice Merton - No Roots (Official Video)", "Alice Merton"), ("No Roots".into(), Some("Alice Merton".into())));
        assert_eq!(ct("No Roots - Alice Merton", "Alice Merton"), ("No Roots".into(), Some("Alice Merton".into())));
        assert_eq!(ct("Yesterday - Remastered 2009", "The Beatles").0, "Yesterday");
    }

    #[test]
    fn comma_artist_shape() {
        let (t, a) = ct("ピースサイン , Kenshi Yonezu - Peace Sign (Official Video)", "米津玄師");
        assert_eq!(t, "ピースサイン");
        assert_eq!(a, Some("Kenshi Yonezu".into()));
    }

    #[test]
    fn artist_split() {
        assert_eq!(primary_artist("ヨルシカ / n-buna"), "ヨルシカ");
        assert_eq!(split_artists("AC/DC"), vec!["AC/DC"]);
        assert_eq!(split_artists("A, B feat. C"), vec!["A", "B", "C"]);
    }

    #[test]
    fn plan_variants() {
        let p = plan("[Ado]エンゼルシーク", "Ado");
        assert_eq!(p.title, "エンゼルシーク");
        assert_eq!(p.queries, vec!["エンゼルシーク Ado", "エンゼルシーク"]);
        let p = plan("あぶく（OFFICIAL VIDEO）", "ヨルシカ / n-buna");
        assert_eq!(p.queries, vec!["あぶく ヨルシカ", "あぶく"]);
        assert_eq!(p.artists, vec!["ヨルシカ", "n-buna"]);
    }

    fn cand(title: &str, artist: &str, dur: Option<u64>, synced: bool) -> LyricsCandidate {
        LyricsCandidate {
            source: "t".into(),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: dur,
            synced_lrc: synced.then(|| "[00:01.00]a".to_string()),
            plain: Some("a".into()),
            instrumental: false,
            score: 0.0,
        }
    }

    #[test]
    fn similarity_cjk_and_punct() {
        assert_eq!(similarity("ただ君に晴れ", "ただ君に晴れ"), 1.0);
        assert_eq!(similarity("No Roots!", "no  roots"), 1.0);
        assert_eq!(similarity("ＬＥＭＯＮ", "lemon"), 1.0);
        assert!(similarity("ただ君に晴れ", "晴る") < 0.5);
        assert!(similarity("ただ君に晴れ", "ただ君に晴れ calkyon") > 0.8);
    }

    #[test]
    fn scoring_orders_sensibly() {
        let p = plan("No Roots", "Alice Merton");
        let t = Target::from_plan(&p, 236_000);
        let good = score(&t, &cand("No Roots", "Alice Merton", Some(236_000), true));
        let good_plain = score(&t, &cand("No Roots", "Alice Merton", Some(237_000), false));
        let far = score(&t, &cand("No Roots", "Alice Merton", Some(300_000), true));
        let wrong = score(&t, &cand("Roots Bloody Roots", "Sepultura", Some(236_000), true));
        let prefixed = score(&t, &cand("Alice Merton - No Roots", "Alice Merton", Some(236_000), true));
        assert!(good > 0.95, "{good}");
        assert!(good > good_plain);
        assert!(far < 0.6, "{far}");
        assert!(wrong < 0.6, "{wrong}");
        assert!(prefixed > 0.9, "{prefixed}");
    }
}
