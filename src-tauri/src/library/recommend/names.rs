//! Artist-string splitting and genre normalisation for the recommendation engine.

use std::sync::LazyLock;

use regex::Regex;

use crate::library::tracks::normalize_text;

static TOPIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*[-–]\s*topic\s*$").unwrap());
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[\(\[][^\)\]]*[\)\]]").unwrap());
/// Separators between credited artists. A slash only counts when it has spaces around it
/// (so "AC/DC" survives), "and"/"x"/"with" only as whole words.
static SPLIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(?:[,;&＆、×]|\s/\s|\bfeat\b\.?|\bft\b\.?|\bfeaturing\b|\bwith\b|\bx\b|\band\b)\s*").unwrap()
});

/// Names that contain a separator but are a single act.
const PROTECTED: &[&str] = &[
    "ac/dc",
    "earth, wind & fire",
    "earth, wind and fire",
    "simon & garfunkel",
    "simon and garfunkel",
    "tyler, the creator",
    "hall & oates",
    "mumford & sons",
    "florence + the machine",
    "florence & the machine",
    "belle and sebastian",
    "of monsters and men",
    "years & years",
    "brooks & dunn",
    "crosby, stills & nash",
    "crosby, stills, nash & young",
];

/// Display name of the primary artist: "ヨルシカ / n-buna" -> "ヨルシカ",
/// "A feat. B" -> "A", "A x B" -> "A", "Artist - Topic" -> "Artist".
pub fn primary_display(s: &str) -> String {
    let s = TOPIC.replace(s.trim(), "");
    let lower = s.to_lowercase();
    for p in PROTECTED {
        if lower == *p || lower.starts_with(&format!("{p} ")) {
            if let Some(head) = s.get(..p.len()) {
                return head.trim().to_string();
            }
        }
    }
    let s = BRACKETS.replace_all(&s, "");
    for part in SPLIT.split(&s) {
        let t = part.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    s.trim().to_string()
}

/// Normalised key of the primary artist (case / diacritics / punctuation insensitive).
pub fn artist_key(s: &str) -> String {
    normalize_text(&primary_display(s))
}

/// Canonical display names for a raw genre tag (may hold several: "Rock; J-Pop").
pub fn canonical_genres(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([';', '/', ',', '|']) {
        let part = part.trim();
        let key: String = part.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect();
        if key.is_empty() || key.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let name: String = match key.as_str() {
            "other" | "unknown" | "genre" | "none" | "misc" | "various" => continue,
            "jpop" | "japanesepop" => "J-Pop".into(),
            "jrock" | "japaneserock" => "J-Rock".into(),
            "kpop" | "koreanpop" => "K-Pop".into(),
            "cpop" | "mandopop" | "cantopop" => "C-Pop".into(),
            "hiphop" | "rap" | "hiphoprap" | "raphiphop" | "trap" => "Hip-Hop".into(),
            "rb" | "rnb" | "randb" | "rhythmandblues" | "rbsoul" | "contemporaryrnb" => "R&B".into(),
            "electronic" | "electronica" | "edm" | "electro" | "electronicdance" => "Electronic".into(),
            "alternative" | "alt" | "altrock" | "alternativerock" | "alternativeindie" => "Alternative".into(),
            "indie" | "indierock" | "indiepop" => "Indie".into(),
            "pop" | "popmusic" | "popsynthpop" => "Pop".into(),
            "dnb" | "drumandbass" | "drumnbass" => "Drum & Bass".into(),
            "lofi" | "lofihiphop" => "Lo-Fi".into(),
            "soundtrack" | "ost" | "anime" | "animesoundtrack" | "filmsgames" | "score" | "videogame" => "Soundtrack".into(),
            "hardrock" | "classicrock" | "rock" | "rockroll" | "rocknroll" => "Rock".into(),
            "metal" | "heavymetal" | "blackmetal" | "deathmetal" => "Metal".into(),
            "classical" | "classic" => "Classical".into(),
            "jazz" => "Jazz".into(),
            "folk" | "singersongwriter" => "Folk".into(),
            _ => title_case(part),
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deezer genre id (for `/chart/{id}/tracks`) that best matches a canonical genre.
pub fn deezer_genre_id(genre: &str) -> Option<u32> {
    Some(match genre {
        "Pop" => 132,
        "J-Pop" | "J-Rock" | "K-Pop" | "C-Pop" => 16,
        "Hip-Hop" => 116,
        "Rock" => 152,
        "Electronic" | "Lo-Fi" | "Drum & Bass" => 106,
        "Dance" => 113,
        "R&B" => 165,
        "Alternative" | "Indie" => 85,
        "Folk" => 466,
        "Reggae" => 144,
        "Jazz" => 129,
        "Classical" => 98,
        "Soundtrack" => 173,
        "Metal" => 464,
        "Soul" | "Funk" => 169,
        "Blues" => 153,
        "Latin" => 197,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_messy_artist_strings() {
        assert_eq!(primary_display("ヨルシカ / n-buna"), "ヨルシカ");
        assert_eq!(primary_display("Aimer feat. milet"), "Aimer");
        assert_eq!(primary_display("A, B"), "A");
        assert_eq!(primary_display("Ado x Kenshi Yonezu"), "Ado");
        assert_eq!(primary_display("YOASOBI & Ayase"), "YOASOBI");
        assert_eq!(primary_display("Radiohead - Topic"), "Radiohead");
        assert_eq!(primary_display("AC/DC"), "AC/DC");
        assert_eq!(primary_display("Earth, Wind & Fire"), "Earth, Wind & Fire");
        assert_eq!(primary_display("Tyler, The Creator feat. Frank Ocean"), "Tyler, The Creator");
        assert_eq!(primary_display("The Weeknd (Official)"), "The Weeknd");
        assert_eq!(artist_key("The  WEEKND"), artist_key("the weeknd feat. Daft Punk"));
    }

    #[test]
    fn normalises_genres() {
        assert_eq!(canonical_genres("J-Pop"), vec!["J-Pop"]);
        assert_eq!(canonical_genres("jpop"), vec!["J-Pop"]);
        assert_eq!(canonical_genres("J Pop"), vec!["J-Pop"]);
        assert_eq!(canonical_genres("Hip Hop; rap"), vec!["Hip-Hop"]);
        assert_eq!(canonical_genres("R&B"), vec!["R&B"]);
        assert_eq!(canonical_genres("(17)").len(), 0);
        assert_eq!(canonical_genres("Other").len(), 0);
        assert_eq!(canonical_genres("shoegaze"), vec!["Shoegaze"]);
    }
}
