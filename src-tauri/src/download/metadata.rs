//! Title/artist cleaning and normalization helpers.
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

static NOISE_BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\(\[\{]\s*(?:official\s*)?(?:(?:music|lyric|lyrics|audio|video|visuali[sz]er|hd|hq|4k|1080p|720p|explicit|clean|full|animated|vertical|performance|album|single)\b[\s,/&+-]*)+(?:version|video|audio|track|edit|clip|mv|m/v|song|stream)?\s*[\)\]\}]",
    )
    .unwrap()
});
static NOISE_SIMPLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\(\[\{]\s*(?:official(?:\s+\w+){0,3}|lyrics?(?:\s+video)?|with\s+lyrics|audio|hd|hq|4k|explicit|clean|visuali[sz]er|music\s+video|m/?v|video\s+oficial|videoclip|clip\s+officiel|official\s+video\s+hd|prod\.?[^\)\]]*|HD\s*\+?\s*lyrics?|hd/hq|full\s+(?:song|audio|video)|new\s+song|out\s+now)\s*[\)\]\}]",
    )
    .unwrap()
});
static TRAILING_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*[-|:–—]?\s*(?:official\s+(?:music\s+|lyric\s+)?(?:video|audio)|lyric\s+video|lyrics?|music\s+video|audio|visuali[sz]er)\s*$").unwrap()
});
static FEAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:featuring|feat\.?|ft\.?|w/)\s+").unwrap()
});
static PAREN_FEAT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[\(\[]\s*(?:featuring|feat\.?|ft\.?|with)\s+[^\)\]]*[\)\]]").unwrap());
static MULTISPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static PIPE_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\|.*$").unwrap());

/// "ft." / "featuring" / "feat" -> "feat."
pub fn normalize_feat(s: &str) -> String {
    FEAT.replace_all(s, "feat. ").to_string()
}

fn squash(s: &str) -> String {
    MULTISPACE.replace_all(s.trim(), " ").trim().to_string()
}

/// Remove marketing noise from a video title, keep "(feat. X)" normalized.
pub fn strip_noise(title: &str) -> String {
    // Normalize full-width (CJK) brackets/space so "（OFFICIAL VIDEO）" / "【MV】" are caught too.
    let mut t: String = title
        .chars()
        .map(|c| match c {
            '（' => '(',
            '）' => ')',
            '【' | '［' => '[',
            '】' | '］' => ']',
            '\u{3000}' => ' ',
            c => c,
        })
        .collect();
    t = PIPE_TAIL.replace(&t, "").to_string();
    for _ in 0..3 {
        t = NOISE_BRACKETS.replace_all(&t, "").to_string();
        t = NOISE_SIMPLE.replace_all(&t, "").to_string();
    }
    t = TRAILING_NOISE.replace(&t, "").to_string();
    t = normalize_feat(&t);
    t = t.replace("( ", "(").replace(" )", ")");
    squash(&t).trim_matches(|c| c == '-' || c == '|' || c == ' ').to_string()
}

/// Strip " - Topic" from auto-generated channels, "VEVO" suffix and "Official" decorations.
pub fn clean_channel(ch: &str) -> String {
    let mut c = ch.trim().to_string();
    for suf in [" - Topic", "- Topic"] {
        if let Some(x) = c.strip_suffix(suf) {
            c = x.trim().to_string();
        }
    }
    let lower = c.to_lowercase();
    if lower.ends_with("vevo") && c.len() > 4 {
        c.truncate(c.len() - 4);
        c = c.trim().to_string();
    }
    for suf in [" Official", " official", "Official"] {
        if let Some(x) = c.strip_suffix(suf) {
            if !x.trim().is_empty() {
                c = x.trim().to_string();
            }
        }
    }
    c
}

pub fn is_topic_channel(ch: &str) -> bool {
    ch.trim().ends_with("- Topic")
}

/// Clean a video title + channel into (artist, title). Handles "Artist - Title",
/// "- Topic" channels, feat normalization and noise removal.
pub fn clean_video_title(title: &str, channel: &str) -> (String, String) {
    let t = strip_noise(title);
    let chan = clean_channel(channel);
    // Split on first " - " (also en/em dash).
    let parts: Vec<&str> = t.splitn(2, |c| c == '-' || c == '–' || c == '—').collect();
    if parts.len() == 2 && parts[0].ends_with(' ') && parts[1].starts_with(' ') {
        let a = squash(parts[0]);
        let b = squash(parts[1]);
        if !a.is_empty() && !b.is_empty() {
            return (normalize_feat(&a), b);
        }
    }
    // "Artist: Title" is too ambiguous; rely on the channel.
    // Strip a leading "Artist - " is handled above; also strip a duplicated channel name prefix.
    (chan, t)
}

/// Split "A, B & C" / "A feat. B" into primary artist list.
pub fn split_artists(artist: &str) -> Vec<String> {
    let a = normalize_feat(artist);
    let a = a.replace(" feat. ", ",").replace(" x ", ",").replace(" & ", ",").replace(" and ", ",");
    a.split([',', ';', '/'])
        .map(|s| squash(s))
        .filter(|s| !s.is_empty())
        .collect()
}

/// Lowercase, NFKD, strip diacritics + punctuation + "feat. xxx" parentheticals, collapse whitespace.
pub fn norm(s: &str) -> String {
    let no_feat = PAREN_FEAT.replace_all(s, " ");
    let mut out = String::with_capacity(no_feat.len());
    for c in no_feat.nfkd() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c.is_alphanumeric() {
            // non-latin letters (cyrillic, cjk...) kept as-is
            for l in c.to_lowercase() {
                out.push(l);
            }
        } else if c == '&' {
            out.push_str(" and ");
        } else if (c as u32) >= 0x300 && (c as u32) < 0x370 {
            // combining mark
        } else {
            out.push(' ');
        }
    }
    squash(&out)
}

/// Normalization that also drops a trailing " feat xxx" (non-parenthesized).
pub fn norm_title(s: &str) -> String {
    let n = norm(s);
    let n = match n.find(" feat ") {
        Some(i) => n[..i].to_string(),
        None => n,
    };
    let n = match n.find(" ft ") {
        Some(i) => n[..i].to_string(),
        None => n,
    };
    n
}

pub fn tokens(s: &str) -> Vec<String> {
    s.split_whitespace().map(|t| t.to_string()).collect()
}

/// Remove characters Windows forbids in file names, trim dots/spaces, cap length.
pub fn sanitize_filename(s: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 32 => '_',
            c => c,
        })
        .collect();
    out = squash(&out);
    let out = out.trim_matches(|c| c == '.' || c == ' ').to_string();
    let out: String = out.chars().take(120).collect();
    let mut out = out.trim_matches(|c| c == '.' || c == ' ').to_string();
    // Windows device names are reserved even with an extension ("NUL.opus", "con.x.opus").
    let stem = out.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        out.insert(0, '_');
    }
    if out.is_empty() {
        out = "track".into();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_official_video() {
        let (a, t) = clean_video_title("The Weeknd - Blinding Lights (Official Video)", "TheWeekndVEVO");
        assert_eq!(a, "The Weeknd");
        assert_eq!(t, "Blinding Lights");
    }

    #[test]
    fn cleans_fullwidth_brackets() {
        let (a, t) = clean_video_title("あぶく（OFFICIAL VIDEO）", "ヨルシカ / n-buna Official");
        assert_eq!(t, "あぶく");
        assert!(a.starts_with("ヨルシカ"), "artist was {a}");
        let (_, t) = clean_video_title("ヨルシカ - だから僕は音楽を辞めた【MV】", "x");
        assert_eq!(t, "だから僕は音楽を辞めた");
    }

    #[test]
    fn cleans_brackets_and_pipe() {
        let (_, t) = clean_video_title("Daft Punk - One More Time [HD] | Daft Punk", "Daft Punk");
        assert_eq!(t, "One More Time");
        let (_, t) = clean_video_title("Artist - Song (Lyrics)", "x");
        assert_eq!(t, "Song");
        let (_, t) = clean_video_title("Artist - Song [Official Music Video]", "x");
        assert_eq!(t, "Song");
        let (_, t) = clean_video_title("Artist - Song (Official Lyric Video)", "x");
        assert_eq!(t, "Song");
    }

    #[test]
    fn topic_channel() {
        let (a, t) = clean_video_title("Blinding Lights", "The Weeknd - Topic");
        assert_eq!(a, "The Weeknd");
        assert_eq!(t, "Blinding Lights");
    }

    #[test]
    fn feat_normalized() {
        let (a, t) = clean_video_title("Calvin Harris ft. Rihanna - This Is What You Came For", "x");
        assert_eq!(a, "Calvin Harris feat. Rihanna");
        assert_eq!(t, "This Is What You Came For");
    }

    #[test]
    fn keeps_live_keyword() {
        let (_, t) = clean_video_title("Artist - Song (Live at Wembley)", "x");
        assert_eq!(t, "Song (Live at Wembley)");
    }

    #[test]
    fn norm_strips() {
        assert_eq!(norm("Beyoncé – Halo (feat. X)"), "beyonce halo");
        assert_eq!(norm_title("Song feat. Someone"), "song");
    }

    #[test]
    fn filename() {
        assert_eq!(sanitize_filename("AC/DC - Who Made Who?"), "AC_DC - Who Made Who_");
    }
}
