//! Pure text helpers: title/artist parsing, ISO-8601 durations, the music filter, UC->UU, PKCE.
use std::sync::LazyLock;

use base64::Engine;
use regex::Regex;
use sha2::{Digest, Sha256};

const NOISE: &str = r"official|lyrics?|lyric\s+video|audio|visuali[sz]er|video|videoclip|music\s+video|hd|hq|4k|8k|m/?v|clip";

/// A bracketed segment made only of noise words, e.g. "(Official Video)", "[4K]", "(Official Audio HD)".
static BRACKET_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)\s*[\(\[][^\)\]]*\b(?:{NOISE})\b[^\)\]]*[\)\]]"
    ))
    .expect("bracket noise regex")
});
/// A trailing " | Official Video" style suffix.
static PIPE_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?i)\s*\|\s*(?:official\b.*|(?:{NOISE})\b.*)$")).expect("pipe noise regex")
});
static VEVO_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*vevo$").expect("vevo regex"));
static OFFICIAL_AFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:\s+official$|^official\s+)").expect("official regex"));

pub fn is_topic(channel_title: &str) -> bool {
    channel_title.trim_end().ends_with(" - Topic")
}

pub fn is_vevo(channel_title: &str) -> bool {
    channel_title.to_ascii_lowercase().contains("vevo")
}

/// A video counts as music when it is in the Music category (id "10") or comes from a Topic/VEVO channel.
pub fn is_music(category_id: Option<&str>, channel_title: &str) -> bool {
    category_id == Some("10") || is_topic(channel_title) || is_vevo(channel_title)
}

/// Strips trailing noise such as "(Official Video)", "[Lyrics]", "| Official Audio", "[4K]".
pub fn clean_title(title: &str) -> String {
    let t = PIPE_NOISE.replace(title.trim(), "");
    let t = BRACKET_NOISE.replace_all(&t, "");
    t.trim().trim_matches(|c: char| c == '-' || c == '|' || c.is_whitespace()).to_string()
}

fn clean_channel(channel_title: &str) -> String {
    let c = channel_title.trim();
    let c = VEVO_SUFFIX.replace(c, "");
    let c = OFFICIAL_AFFIX.replace(&c, "");
    c.trim().to_string()
}

/// Splits at the first " - ", " – ", " — " or " | " (with the spaces).
fn split_artist_title(s: &str) -> Option<(String, String)> {
    let seps = [" - ", " \u{2013} ", " \u{2014} ", " | "];
    let (pos, len) = seps.iter().filter_map(|sep| s.find(sep).map(|p| (p, sep.len()))).min_by_key(|(p, _)| *p)?;
    let a = s[..pos].trim();
    let t = s[pos + len..].trim();
    if a.is_empty() || t.is_empty() {
        None
    } else {
        Some((a.to_string(), t.to_string()))
    }
}

/// Best guess of (artist, track title) for a video.
pub fn parse_title(video_title: &str, channel_title: &str) -> (String, String) {
    let cleaned = clean_title(video_title);
    if is_topic(channel_title) {
        let artist = channel_title.trim_end().trim_end_matches(" - Topic").trim().to_string();
        return (artist, cleaned);
    }
    if let Some((a, t)) = split_artist_title(&cleaned) {
        let t = clean_title(&t);
        if !t.is_empty() {
            return (a, t);
        }
    }
    (clean_channel(channel_title), cleaned)
}

/// ISO-8601 duration ("PT3M45S", "PT1H2M", "P1DT2H", "P0D") to milliseconds.
pub fn parse_iso_duration(s: &str) -> Option<u64> {
    let rest = s.strip_prefix('P')?;
    let mut total: f64 = 0.0;
    let mut in_time = false;
    let mut num = String::new();
    let mut any = false;
    for ch in rest.chars() {
        match ch {
            'T' => in_time = true,
            '0'..='9' | '.' => num.push(ch),
            unit => {
                let n: f64 = num.parse().ok()?;
                num.clear();
                let secs = match (unit, in_time) {
                    ('W', false) => 604_800.0,
                    ('D', false) => 86_400.0,
                    ('H', true) => 3_600.0,
                    ('M', true) => 60.0,
                    ('S', true) => 1.0,
                    _ => return None,
                };
                total += n * secs;
                any = true;
            }
        }
    }
    if !num.is_empty() || !any {
        return None;
    }
    Some((total * 1000.0).round() as u64)
}

/// The uploads playlist of a channel: its id with the leading "UC" replaced by "UU".
pub fn uploads_playlist_id(channel_id: &str) -> Option<String> {
    channel_id.strip_prefix("UC").map(|rest| format!("UU{rest}"))
}

/// PKCE S256: base64url(sha256(verifier)), no padding.
pub fn pkce_challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// `n` random bytes as base64url (no padding).
pub fn random_token(n: usize) -> String {
    let mut buf = vec![0u8; n];
    rand::fill(&mut buf[..]);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_dash_title() {
        assert_eq!(parse_title("Daft Punk - One More Time (Official Video)", "Daft Punk"), ("Daft Punk".into(), "One More Time".into()));
        assert_eq!(parse_title("Artist \u{2013} Song [Official Music Video]", "Some Label"), ("Artist".into(), "Song".into()));
        assert_eq!(parse_title("Artist \u{2014} Song (Lyrics)", "X"), ("Artist".into(), "Song".into()));
        assert_eq!(parse_title("Artist | Song (Audio)", "X"), ("Artist".into(), "Song".into()));
        assert_eq!(parse_title("Artist - Song [4K]", "X"), ("Artist".into(), "Song".into()));
        assert_eq!(parse_title("Artist - Song (Visualizer)", "X"), ("Artist".into(), "Song".into()));
    }

    #[test]
    fn keeps_meaningful_brackets() {
        assert_eq!(parse_title("Artist - Song (feat. Other)", "X").1, "Song (feat. Other)");
        assert_eq!(parse_title("Artist - Song (Remix)", "X").1, "Song (Remix)");
    }

    #[test]
    fn pipe_suffix_noise() {
        assert_eq!(parse_title("Artist - Song | Official Video", "X"), ("Artist".into(), "Song".into()));
    }

    #[test]
    fn topic_channel() {
        assert_eq!(parse_title("Nightcall", "Kavinsky - Topic"), ("Kavinsky".into(), "Nightcall".into()));
    }

    #[test]
    fn channel_fallback() {
        assert_eq!(parse_title("Blinding Lights (Official Video)", "TheWeekndVEVO"), ("TheWeeknd".into(), "Blinding Lights".into()));
        assert_eq!(parse_title("Hello", "Adele Official"), ("Adele".into(), "Hello".into()));
        assert_eq!(parse_title("My Song", "Some Band"), ("Some Band".into(), "My Song".into()));
    }

    #[test]
    fn durations() {
        assert_eq!(parse_iso_duration("PT3M45S"), Some(225_000));
        assert_eq!(parse_iso_duration("PT1H2M"), Some(3_720_000));
        assert_eq!(parse_iso_duration("PT45S"), Some(45_000));
        assert_eq!(parse_iso_duration("P0D"), Some(0));
        assert_eq!(parse_iso_duration("P1DT1H"), Some(90_000_000));
        assert_eq!(parse_iso_duration("PT"), None);
        assert_eq!(parse_iso_duration("3M"), None);
        assert_eq!(parse_iso_duration("PT3"), None);
    }

    #[test]
    fn music_filter() {
        assert!(is_music(Some("10"), "Anyone"));
        assert!(is_music(Some("24"), "Foo - Topic"));
        assert!(is_music(None, "AdeleVEVO"));
        assert!(!is_music(Some("20"), "Gamer"));
        assert!(!is_music(None, "Gamer"));
    }

    #[test]
    fn uc_to_uu() {
        assert_eq!(uploads_playlist_id("UCabc123"), Some("UUabc123".into()));
        assert_eq!(uploads_playlist_id("XYabc"), None);
    }

    #[test]
    fn pkce_rfc7636_vector() {
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn random_tokens_differ() {
        let a = random_token(32);
        assert_eq!(a.len(), 43);
        assert_ne!(a, random_token(32));
    }
}
