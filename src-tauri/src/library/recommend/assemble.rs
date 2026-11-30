//! Scoring, filtering, de-duplication and section assembly. Pure functions (no IO) so the
//! whole pipeline is deterministic and unit-testable with fixtures.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::deezer::DzTrack;
use super::feedback::Feedback;
use super::names::{artist_key, primary_display};
use super::taste::LibTrack;
use crate::library::tracks::normalize_title;
use crate::models::{RecSection, Recommendation, TrackId};

pub const MAX_ITEMS: usize = 10;
pub const MIN_ITEMS: usize = 4;
pub const MAX_SECTIONS: usize = 6;
pub const PER_ARTIST_CAP: usize = 2;

static VARIANT_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:remix|rmx|karaoke|instrumental|sped[ -]?up|slowed|nightcore|reverb|mashup|bootleg|8d audio|tribute to|originally performed|made famous)\b",
    )
    .unwrap()
});
static VARIANT_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[(\[\-–—]\s*(?:live|acoustic|cover|demo|unplugged|stripped|session|piano version)\b").unwrap()
});
static VARIANT_LIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\blive (?:at|from|in|on|version|session|recording)\b").unwrap());
static JUNK_ARTIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)karaoke|tribute|lullaby|lullabies|nightcore|sped up|\b8d\b|originally performed|backing track|made famous")
        .unwrap()
});

/// Live / remix / karaoke / instrumental / sped-up style variants.
pub fn is_variant_title(title: &str) -> bool {
    VARIANT_WORDS.is_match(title) || VARIANT_SUFFIX.is_match(title) || VARIANT_LIVE.is_match(title)
}

pub fn is_junk_artist(name: &str) -> bool {
    JUNK_ARTIST.is_match(name)
}

#[derive(Debug, Clone)]
pub struct SectionSpec {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub subtitle: Option<String>,
    /// Lower comes first.
    pub priority: u32,
    pub min_items: usize,
}

#[derive(Debug, Clone)]
pub struct Cand {
    pub track: DzTrack,
    pub album_title: Option<String>,
    pub cover: Option<String>,
    pub section: String,
    /// Position in the source list (0 = best), used for rank-based dampening.
    pub pos: usize,
    /// Affinity of the seed (0..1).
    pub affinity: f32,
    pub source_w: f32,
    pub bonus: f32,
    pub reason: String,
    pub seed_track_id: Option<TrackId>,
    pub seed_artist: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Gathered {
    pub sections: Vec<SectionSpec>,
    pub cands: Vec<Cand>,
}

/// Snapshot of the library for "already have it" checks.
#[derive(Debug, Default)]
pub struct LibIndex {
    isrcs: HashMap<String, TrackId>,
    keys: HashMap<(String, String), TrackId>,
    artists: HashSet<String>,
    /// normalised title -> artist keys of library tracks with that title (fuzzy artist match)
    by_title: HashMap<String, Vec<(String, TrackId)>>,
}

fn non_ascii(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic() && !c.is_ascii())
}

/// Same act written differently ("Yorushika" / "ヨルシカ", "Mr. Children" / "Mr.Children").
fn artists_alike(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if strsim::jaro_winkler(a, b) >= 0.92 {
        return true;
    }
    // one romanised, the other native script: the title match carries the decision
    non_ascii(a) != non_ascii(b)
}

impl LibIndex {
    pub fn new(tracks: &[LibTrack]) -> Self {
        let mut ix = LibIndex::default();
        for t in tracks {
            if let Some(i) = t.isrc.as_deref().map(str::trim).filter(|i| !i.is_empty()) {
                ix.isrcs.entry(i.to_uppercase()).or_insert(t.id);
            }
            let ak = artist_key(&t.artist);
            ix.artists.insert(ak.clone());
            let nt = normalize_title(&t.title);
            ix.by_title.entry(nt.clone()).or_default().push((ak.clone(), t.id));
            ix.keys.entry((nt, ak)).or_insert(t.id);
        }
        ix
    }

    pub fn find(&self, title: &str, short_title: &str, artist: &str, isrc: Option<&str>) -> Option<TrackId> {
        if let Some(i) = isrc.map(str::trim).filter(|i| !i.is_empty()) {
            if let Some(id) = self.isrcs.get(&i.to_uppercase()) {
                return Some(*id);
            }
        }
        let ak = artist_key(artist);
        for t in [title, short_title] {
            let nt = normalize_title(t);
            if !nt.is_empty() {
                if let Some(id) = self.keys.get(&(nt.clone(), ak.clone())) {
                    return Some(*id);
                }
                // fuzzy artist: only for distinctive titles (not "Intro" / "Home")
                if nt.chars().count() >= 5 || non_ascii(&nt) {
                    if let Some(list) = self.by_title.get(&nt) {
                        if let Some((_, id)) = list.iter().find(|(l, _)| artists_alike(l, &ak)) {
                            return Some(*id);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn has_artist(&self, key: &str) -> bool {
        self.artists.contains(key)
    }
}

pub struct Ctx<'a> {
    pub lib: &'a LibIndex,
    pub feedback: &'a Feedback,
    pub allow_variants: bool,
}

/// score = affinity * source weight * rank dampening (+ novelty / freshness bonus).
pub fn score(affinity: f32, source_w: f32, pos: usize, deezer_rank: Option<u64>, bonus: f32) -> f32 {
    let damp = 1.0 / (1.0 + 0.06 * pos as f32);
    // chart-topping megahits are probably already known: nudge them down
    let mega = if deezer_rank.unwrap_or(0) >= 700_000 { 0.9 } else { 1.0 };
    affinity.clamp(0.05, 1.0) * source_w * damp * mega + bonus
}

struct Item {
    rec: Recommendation,
    akey: String,
    tkey: String,
    sec: usize,
}

pub fn assemble(g: Gathered, ctx: &Ctx) -> Vec<RecSection> {
    let sec_index: HashMap<&str, usize> = g.sections.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    let mut items: Vec<Item> = Vec::new();

    for c in &g.cands {
        let Some(&sec) = sec_index.get(c.section.as_str()) else { continue };
        let t = &c.track;
        let Some(artist) = t.artist.as_ref().map(|a| a.name.trim().to_string()).filter(|n| !n.is_empty()) else {
            continue;
        };
        let full_title = t.full_title();
        if t.id <= 0 || full_title.trim().is_empty() {
            continue;
        }
        let id = format!("deezer:{}", t.id);
        if ctx.feedback.blocks(&id, &artist) || is_junk_artist(&artist) {
            continue;
        }
        if !ctx.allow_variants && is_variant_title(&full_title) {
            continue;
        }
        let short = t.title_short.clone().unwrap_or_default();
        let isrc = t.isrc.clone().filter(|i| !i.is_empty());
        // Already in the library: not a recommendation.
        if ctx.lib.find(&full_title, &short, &artist, isrc.as_deref()).is_some() {
            continue;
        }
        let akey = artist_key(&artist);
        let novelty = if ctx.lib.has_artist(&akey) { 0.0 } else { 0.08 };
        let album = c.album_title.clone().or_else(|| t.album.as_ref().and_then(|a| a.title.clone()));
        let cover = c
            .cover
            .clone()
            .or_else(|| t.album.as_ref().and_then(|a| a.cover_xl.clone().or_else(|| a.cover_big.clone())))
            .filter(|u| !u.is_empty());
        let tkey = format!("{}|{}", normalize_title(&full_title), akey);
        items.push(Item {
            rec: Recommendation {
                id,
                title: full_title,
                artist,
                album,
                duration_ms: t.duration.filter(|d| *d > 0).map(|d| d * 1000),
                cover_url: cover,
                isrc,
                preview_url: t.preview.clone().filter(|p| p.starts_with("https://")),
                reason: c.reason.clone(),
                seed_track_id: c.seed_track_id,
                seed_artist: c.seed_artist.clone(),
                score: score(c.affinity, c.source_w, c.pos, t.rank, c.bonus + novelty),
                library_track_id: None,
            },
            akey,
            tkey,
            sec,
        });
    }

    // Global dedupe: keep the best-scoring occurrence of an id or of a (title, artist) pair.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&items[a], &items[b]);
        y.rec
            .score
            .partial_cmp(&x.rec.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(g.sections[x.sec].priority.cmp(&g.sections[y.sec].priority))
            .then(x.rec.id.cmp(&y.rec.id))
    });
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_titles: HashSet<String> = HashSet::new();
    let mut per_section: Vec<Vec<usize>> = vec![vec![]; g.sections.len()];
    let mut artist_count: HashMap<(usize, String), usize> = HashMap::new();
    for i in order {
        let it = &items[i];
        if seen_ids.contains(&it.rec.id) || seen_titles.contains(&it.tkey) {
            continue;
        }
        let n = artist_count.entry((it.sec, it.akey.clone())).or_default();
        if *n >= PER_ARTIST_CAP || per_section[it.sec].len() >= MAX_ITEMS {
            continue;
        }
        *n += 1;
        seen_ids.insert(it.rec.id.clone());
        seen_titles.insert(it.tkey.clone());
        per_section[it.sec].push(i);
    }

    // Drop thin sections, then choose up to MAX_SECTIONS favouring one section per kind.
    let mut ready: Vec<usize> = (0..g.sections.len()).filter(|&s| per_section[s].len() >= g.sections[s].min_items).collect();
    ready.sort_by_key(|&s| (g.sections[s].priority, g.sections[s].id.clone()));
    let mut chosen: Vec<usize> = Vec::new();
    let mut kinds: HashSet<&str> = HashSet::new();
    for &s in &ready {
        if kinds.insert(g.sections[s].kind) {
            chosen.push(s);
        }
    }
    for &s in &ready {
        if chosen.len() >= MAX_SECTIONS {
            break;
        }
        if !chosen.contains(&s) {
            chosen.push(s);
        }
    }
    chosen.truncate(MAX_SECTIONS);
    chosen.sort_by_key(|&s| (g.sections[s].priority, g.sections[s].id.clone()));

    chosen
        .into_iter()
        .map(|s| {
            let spec = &g.sections[s];
            let mut recs: Vec<Recommendation> = per_section[s].iter().map(|&i| items[i].rec.clone()).collect();
            recs.sort_by(|a, b| {
                b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then(a.id.cmp(&b.id))
            });
            RecSection {
                id: spec.id.clone(),
                title: spec.title.clone(),
                subtitle: spec.subtitle.clone(),
                kind: spec.kind.to_string(),
                items: recs,
            }
        })
        .collect()
}

/// Re-apply feedback and the current library to an already built feed (cached feeds go stale
/// when the user downloads or dismisses something). Sections left empty are dropped.
pub fn refilter(sections: Vec<RecSection>, ctx: &Ctx) -> Vec<RecSection> {
    sections
        .into_iter()
        .filter_map(|mut s| {
            s.items.retain(|r| {
                !ctx.feedback.blocks(&r.id, &primary_display(&r.artist))
                    && ctx.lib.find(&r.title, "", &r.artist, r.isrc.as_deref()).is_none()
            });
            (!s.items.is_empty()).then_some(s)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::recommend::deezer::{parse_page, DzArtist, DzAlbum};
    use serde_json::Value;

    fn fixture(s: &str) -> Vec<DzTrack> {
        parse_page(&serde_json::from_str::<Value>(s).unwrap())
    }

    fn mk(id: i64, title: &str, artist: &str) -> DzTrack {
        DzTrack {
            id,
            title: title.into(),
            duration: Some(200),
            preview: Some("https://example.com/p.mp3".into()),
            artist: Some(DzArtist { id: 1, name: artist.into(), nb_fan: None }),
            album: Some(DzAlbum { title: Some("Alb".into()), cover_xl: Some("https://example.com/c.jpg".into()), ..Default::default() }),
            ..Default::default()
        }
    }

    fn cand(t: DzTrack, section: &str, pos: usize, aff: f32) -> Cand {
        Cand {
            track: t,
            album_title: None,
            cover: None,
            section: section.into(),
            pos,
            affinity: aff,
            source_w: 1.0,
            bonus: 0.0,
            reason: "Because".into(),
            seed_track_id: Some(1),
            seed_artist: None,
        }
    }

    fn spec(id: &str, kind: &'static str, priority: u32) -> SectionSpec {
        SectionSpec { id: id.into(), kind, title: id.into(), subtitle: None, priority, min_items: MIN_ITEMS }
    }

    fn run(g: Gathered, lib: &[LibTrack], fb: &Feedback, allow_variants: bool) -> Vec<RecSection> {
        let ix = LibIndex::new(lib);
        assemble(g, &Ctx { lib: &ix, feedback: fb, allow_variants })
    }

    fn lib_track(id: i64, title: &str, artist: &str, isrc: Option<&str>) -> LibTrack {
        LibTrack {
            id,
            title: title.into(),
            artist: artist.into(),
            album: None,
            genre: None,
            isrc: isrc.map(Into::into),
            favorite: false,
            duration_ms: 0,
            added_at: 0,
        }
    }

    fn fixture_gathered() -> Gathered {
        let mut g = Gathered { sections: vec![spec("a", "becauseTrack", 10), spec("b", "moreFrom", 20)], cands: vec![] };
        for (i, t) in fixture(include_str!("fixtures/radio.json")).into_iter().enumerate() {
            g.cands.push(cand(t, "a", i, 0.9));
        }
        for (i, t) in fixture(include_str!("fixtures/chart.json")).into_iter().enumerate() {
            g.cands.push(cand(t, "b", i, 0.5));
        }
        g
    }

    #[test]
    fn variant_detection() {
        for v in ["Song (Live at Budokan)", "Song - Live", "Song (Sped Up)", "Song (Remix)", "Song (Acoustic)", "Karaoke Version", "Song [Instrumental]", "Song - Slowed + Reverb"] {
            assert!(is_variant_title(v), "{v}");
        }
        for v in ["Live Forever", "Alive", "Remastered Hits", "Dracula (with JENNIE)", "Lemon", "Song - 2011 Remaster"] {
            assert!(!is_variant_title(v), "{v}");
        }
        assert!(is_junk_artist("Karaoke Hits Band"));
        assert!(!is_junk_artist("Ado"));
    }

    #[test]
    fn library_tracks_are_excluded() {
        let radio = fixture(include_str!("fixtures/radio.json"));
        let first = &radio[0];
        let lib = vec![lib_track(7, &first.title, &first.artist.as_ref().unwrap().name, None)];
        let out = run(fixture_gathered(), &lib, &Feedback::default(), false);
        let all: Vec<&Recommendation> = out.iter().flat_map(|s| s.items.iter()).collect();
        assert!(!all.is_empty());
        assert!(all.iter().all(|r| r.id != format!("deezer:{}", first.id)));
        assert!(all.iter().all(|r| r.library_track_id.is_none()));
    }

    #[test]
    fn library_match_by_isrc_and_feat_insensitive_title() {
        let mut g = Gathered { sections: vec![spec("a", "moreFrom", 1)], cands: vec![] };
        let mut t = mk(1, "Lemon (feat. Someone)", "Kenshi Yonezu");
        t.isrc = Some("JPAB01234567".into());
        g.cands.push(cand(t, "a", 0, 0.9));
        g.cands.push(cand(mk(2, "Other Song", "Kenshi Yonezu"), "a", 1, 0.9));
        for i in 3..8 {
            g.cands.push(cand(mk(i, &format!("Song {i}"), &format!("Artist {i}")), "a", i as usize, 0.9));
        }
        // library has it under a different title but the same ISRC
        let lib = vec![lib_track(1, "Totally different", "Whoever", Some("jpab01234567"))];
        let out = run(g.clone(), &lib, &Feedback::default(), false);
        assert!(out[0].items.iter().all(|r| r.id != "deezer:1"));
        // library has it by normalised title + primary artist
        let lib = vec![lib_track(2, "lemon", "Kenshi Yonezu / Hikaru Utada", None)];
        let out = run(g, &lib, &Feedback::default(), false);
        assert!(out[0].items.iter().all(|r| r.id != "deezer:1"));
        assert!(out[0].items.iter().any(|r| r.id == "deezer:2"));
    }

    #[test]
    fn feedback_and_disliked_artists_are_excluded() {
        let radio = fixture(include_str!("fixtures/radio.json"));
        let mut fb = Feedback::default();
        fb.apply(&format!("deezer:{}", radio[0].id), "x", "notInterested").unwrap();
        let disliked = radio[1].artist.as_ref().unwrap().name.clone();
        fb.apply("deezer:0", &disliked, "dislikeArtist").unwrap();
        let out = run(fixture_gathered(), &[], &fb, false);
        for r in out.iter().flat_map(|s| s.items.iter()) {
            assert_ne!(r.id, format!("deezer:{}", radio[0].id));
            assert_ne!(artist_key(&r.artist), artist_key(&disliked));
        }
    }

    #[test]
    fn variants_filtered_unless_listened_to() {
        let mut g = Gathered { sections: vec![spec("a", "moreFrom", 1)], cands: vec![] };
        g.cands.push(cand(mk(1, "Song (Live at X)", "A1"), "a", 0, 0.9));
        g.cands.push(cand(mk(2, "Song (Sped Up)", "A2"), "a", 1, 0.9));
        for i in 3..8 {
            g.cands.push(cand(mk(i, &format!("Song {i}"), &format!("Artist {i}")), "a", i as usize, 0.9));
        }
        let out = run(g.clone(), &[], &Feedback::default(), false);
        assert_eq!(out[0].items.len(), 5);
        let out = run(g, &[], &Feedback::default(), true);
        assert_eq!(out[0].items.len(), 7);
    }

    #[test]
    fn dedupe_keeps_best_and_caps_two_per_artist() {
        let mut g = Gathered { sections: vec![spec("a", "becauseTrack", 1), spec("b", "moreFrom", 2)], cands: vec![] };
        // same track in both sections; section b scores higher
        g.cands.push(cand(mk(1, "Dup", "Same"), "a", 5, 0.2));
        g.cands.push(cand(mk(1, "Dup", "Same"), "b", 0, 0.9));
        // same normalised title under another id (e.g. single vs album version)
        g.cands.push(cand(mk(99, "Dup (feat. X)", "Same"), "a", 6, 0.2));
        for i in 2..8 {
            g.cands.push(cand(mk(i, &format!("Song {i}"), "Same"), "a", i as usize, 0.8));
        }
        for i in 10..16 {
            g.cands.push(cand(mk(i, &format!("Other {i}"), &format!("Artist {i}")), "a", i as usize, 0.7));
            g.cands.push(cand(mk(i + 100, &format!("Third {i}"), &format!("Band {i}")), "b", i as usize, 0.6));
        }
        let out = run(g, &[], &Feedback::default(), false);
        let a = out.iter().find(|s| s.id == "a").unwrap();
        let b = out.iter().find(|s| s.id == "b").unwrap();
        assert!(b.items.iter().any(|r| r.id == "deezer:1"));
        assert!(a.items.iter().all(|r| r.id != "deezer:1" && r.id != "deezer:99"));
        assert!(a.items.iter().filter(|r| r.artist == "Same").count() <= PER_ARTIST_CAP);
        assert!(a.items.len() <= MAX_ITEMS && b.items.len() <= MAX_ITEMS);
        let mut ids: Vec<&str> = out.iter().flat_map(|s| s.items.iter().map(|r| r.id.as_str())).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "ids unique across sections");
    }

    #[test]
    fn thin_sections_dropped_and_sections_capped_with_kind_diversity() {
        let kinds = ["becauseTrack", "becauseTrack", "becauseTrack", "similarArtists", "moreFrom", "fresh", "genre", "deepCuts"];
        let mut g = Gathered::default();
        for (i, k) in kinds.iter().enumerate() {
            g.sections.push(spec(&format!("s{i}"), k, i as u32));
            for j in 0..6 {
                let id = (i * 100 + j) as i64 + 1;
                g.cands.push(cand(mk(id, &format!("T{id}"), &format!("A{id}")), &format!("s{i}"), j, 0.8));
            }
        }
        g.sections.push(spec("thin", "fresh", 0));
        g.cands.push(cand(mk(9999, "Lonely", "Solo"), "thin", 0, 1.0));
        let out = run(g, &[], &Feedback::default(), false);
        assert_eq!(out.len(), MAX_SECTIONS);
        assert!(out.iter().all(|s| s.id != "thin"));
        let kinds_out: HashSet<&str> = out.iter().map(|s| s.kind.as_str()).collect();
        assert_eq!(kinds_out.len(), 6, "every distinct kind is present: {kinds_out:?}");
    }

    #[test]
    fn scoring_is_deterministic_and_order_independent() {
        let g1 = fixture_gathered();
        let mut g2 = g1.clone();
        g2.cands.reverse();
        let ser = |o: Vec<RecSection>| serde_json::to_string(&o).unwrap();
        let a = ser(run(g1.clone(), &[], &Feedback::default(), false));
        let b = ser(run(g1, &[], &Feedback::default(), false));
        let c = ser(run(g2, &[], &Feedback::default(), false));
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert!(a.contains("deezer:"));
    }

    #[test]
    fn score_formula() {
        assert!((score(1.0, 1.0, 0, None, 0.0) - 1.0).abs() < 1e-6);
        assert!(score(1.0, 1.0, 10, None, 0.0) < score(1.0, 1.0, 1, None, 0.0));
        assert!(score(1.0, 1.0, 0, Some(900_000), 0.0) < score(1.0, 1.0, 0, Some(1_000), 0.0));
        assert!(score(0.5, 0.9, 3, None, 0.1) > score(0.5, 0.9, 3, None, 0.0));
    }

    #[test]
    fn fixture_items_carry_preview_cover_and_ids() {
        let out = run(fixture_gathered(), &[], &Feedback::default(), false);
        let r = &out[0].items[0];
        assert!(r.id.starts_with("deezer:"));
        assert!(r.preview_url.as_deref().unwrap_or("").starts_with("https://"));
        assert!(r.cover_url.is_some());
        assert!(r.duration_ms.unwrap_or(0) > 0);
    }

    #[test]
    fn refilter_drops_newly_owned_and_dismissed() {
        let sections = run(fixture_gathered(), &[], &Feedback::default(), false);
        let first = sections[0].items[0].clone();
        let lib = vec![lib_track(1, &first.title, &first.artist, None)];
        let ix = LibIndex::new(&lib);
        let out = refilter(sections, &Ctx { lib: &ix, feedback: &Feedback::default(), allow_variants: false });
        assert!(out.iter().flat_map(|s| s.items.iter()).all(|r| r.id != first.id));
    }
}

#[cfg(test)]
mod owned_tests {
    use super::*;

    fn lt(id: i64, title: &str, artist: &str) -> LibTrack {
        LibTrack { id, title: title.into(), artist: artist.into(), album: None, genre: None, isrc: None, favorite: false, duration_ms: 0, added_at: 0 }
    }

    #[test]
    fn owned_detection_cjk_feat_and_cross_script() {
        let ix = LibIndex::new(&[
            lt(1, "ただ君に晴れ", "ヨルシカ / n-buna"),
            lt(2, "Starboy (feat. Daft Punk)", "The Weeknd"),
            lt(3, "Lemon", "Yorushika"),
            lt(4, "Intro", "Someone"),
        ]);
        assert_eq!(ix.find("ただ君に晴れ", "", "ヨルシカ", None), Some(1));
        assert_eq!(ix.find("Starboy", "", "The Weeknd", None), Some(2));
        assert_eq!(ix.find("Starboy", "", "The Weeknd feat. Daft Punk", None), Some(2));
        assert_eq!(ix.find("Lemon", "", "ヨルシカ", None), Some(3));
        assert_eq!(ix.find("Intro", "", "Other Band", None), None);
        assert_eq!(ix.find("Lemon", "", "Kenshi Yonezu", None), None);
    }

    #[test]
    fn undo_of_other_item_keeps_artist_dislike() {
        let mut f = Feedback::default();
        f.apply("deezer:1", "Ado", "dislikeArtist").unwrap();
        f.apply("deezer:2", "Ado", "notInterested").unwrap();
        f.apply("deezer:2", "Ado", "undo").unwrap();
        assert!(f.blocks("deezer:9", "Ado"));
        f.apply("deezer:1", "Ado", "undo").unwrap();
        assert!(!f.blocks("deezer:9", "Ado"));
    }
}
