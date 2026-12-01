//! Lyrics providers: LRCLIB, NetEase, Kugou and YouTube subtitles. Each returns unscored
//! candidates with full text; the caller scores them against the track.
//!
//! Endpoints verified live: LRCLIB `/api/get` + `/api/search`, NetEase `/api/search/get` +
//! `/api/song/lyric`, Kugou `mobilecdn` search (plain http: its https cert is mismatched) ->
//! `krcs` search -> `lyrics.kugou.com/download` (base64 LRC).

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::{strip_lrc, META_TAG, TIME_TAG};
use crate::error::{AppError, AppResult};
use crate::models::LyricsCandidate;

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";
const APP_UA: &str = "Foxtrot/0.1 (local music player)";

/// What a provider needs to know about the track.
#[derive(Debug, Clone)]
pub struct Req {
    pub track_id: i64,
    /// Cleaned title.
    pub title: String,
    /// Primary artist (may be empty).
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    /// Search strings, best first.
    pub queries: Vec<String>,
    pub source_url: Option<String>,
}

pub const KNOWN: &[&str] = &["lrclib", "netease", "kugou", "youtube"];

pub fn http(ua: &str) -> AppResult<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent(ua).timeout(Duration::from_secs(10)).build()?)
}

/// Run one provider by id.
pub async fn run(name: &str, req: &Req) -> AppResult<Vec<LyricsCandidate>> {
    match name {
        "lrclib" => lrclib(req).await,
        "netease" => netease(req).await,
        "kugou" => kugou(req).await,
        "youtube" => youtube(req).await,
        other => Err(AppError::Invalid(format!("unknown lyrics provider {other}"))),
    }
}

/// Per-provider timeout in seconds.
pub fn timeout_secs(name: &str) -> u64 {
    if name == "youtube" {
        25
    } else {
        8
    }
}

fn candidate(source: &str, title: &str, artist: &str, album: Option<String>, duration_ms: Option<u64>, text: &str) -> Option<LyricsCandidate> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (synced, plain) = if super::looks_like_lrc(text) {
        let cleaned = clean_lrc(text);
        let plain = strip_lrc(&cleaned);
        (Some(cleaned), plain)
    } else {
        (None, text.to_string())
    };
    Some(LyricsCandidate {
        source: source.into(),
        title: title.into(),
        artist: artist.into(),
        album: album.filter(|a| !a.trim().is_empty()),
        duration_ms: duration_ms.filter(|d| *d > 0),
        synced_lrc: synced,
        plain: Some(plain).filter(|p| !p.is_empty()),
        instrumental: false,
        score: 0.0,
    })
}

static CREDIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:作词|作曲|编曲|作詞|編曲|词|曲|制作人|制作|监制|混音|录音|母带|歌手|演唱|Lyrics by|Composed by|Arranged by|Composer|Lyricist|Arranger|Producer)\s*[:：]").unwrap()
});

/// Normalise provider LRC: drop metadata tags (except `offset`), credit lines and CRLFs.
pub fn clean_lrc(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(m) = META_TAG.captures(line) {
            if m[1].eq_ignore_ascii_case("offset") {
                out.push(line.to_string());
            }
            continue;
        }
        let body = TIME_TAG.replace_all(line, "");
        if CREDIT.is_match(&body) {
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

// ───────────────────────── LRCLIB ─────────────────────────

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct LrcLibItem {
    track_name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    duration: Option<f64>,
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

fn parse_lrclib(items: Vec<LrcLibItem>) -> Vec<LyricsCandidate> {
    items
        .into_iter()
        .filter_map(|it| {
            let dur = it.duration.map(|d| (d * 1000.0).round() as u64);
            let title = it.track_name.unwrap_or_default();
            let artist = it.artist_name.unwrap_or_default();
            let text = it.synced_lyrics.filter(|s| !s.trim().is_empty()).or(it.plain_lyrics.filter(|s| !s.trim().is_empty()));
            match text {
                Some(t) => candidate("lrclib", &title, &artist, it.album_name, dur, &t).map(|mut c| {
                    c.instrumental = it.instrumental;
                    c
                }),
                None if it.instrumental => Some(LyricsCandidate {
                    source: "lrclib".into(),
                    title,
                    artist,
                    album: it.album_name,
                    duration_ms: dur,
                    synced_lrc: None,
                    plain: None,
                    instrumental: true,
                    score: 0.0,
                }),
                None => None,
            }
        })
        .collect()
}

async fn lrclib_get(c: &reqwest::Client, req: &Req) -> AppResult<Vec<LrcLibItem>> {
    let mut q: Vec<(&str, String)> = vec![("track_name", req.title.clone()), ("artist_name", req.artist.clone())];
    if let Some(a) = req.album.as_ref().filter(|a| !a.is_empty()) {
        q.push(("album_name", a.clone()));
    }
    let secs = (req.duration_ms as f64 / 1000.0).round() as i64;
    if secs <= 0 || req.artist.is_empty() {
        return Ok(vec![]);
    }
    q.push(("duration", secs.to_string()));
    let resp = c.get("https://lrclib.net/api/get").query(&q).send().await?;
    if resp.status().as_u16() == 404 {
        return Ok(vec![]);
    }
    if !resp.status().is_success() {
        return Err(AppError::Other(format!("lrclib status {}", resp.status())));
    }
    Ok(vec![resp.json().await?])
}

async fn lrclib_search(c: &reqwest::Client, q: &str) -> AppResult<Vec<LrcLibItem>> {
    let resp = c.get("https://lrclib.net/api/search").query(&[("q", q)]).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::Other(format!("lrclib search status {}", resp.status())));
    }
    Ok(resp.json().await?)
}

pub async fn lrclib(req: &Req) -> AppResult<Vec<LyricsCandidate>> {
    let c = http(APP_UA)?;
    let mut futs = vec![];
    for q in req.queries.iter().take(2) {
        futs.push(lrclib_search(&c, q));
    }
    let (exact, searches) = futures_util::future::join(lrclib_get(&c, req), futures_util::future::join_all(futs)).await;
    let mut results = vec![exact];
    results.extend(searches);
    let mut items = Vec::new();
    let mut first_err = None;
    let mut any_ok = false;
    for r in results {
        match r {
            Ok(v) => {
                any_ok = true;
                items.extend(v);
            }
            Err(e) => first_err = first_err.or(Some(e)),
        }
    }
    if !any_ok {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    Ok(parse_lrclib(items))
}

// ───────────────────────── NetEase ─────────────────────────

#[derive(Debug, Clone, PartialEq)]
struct NeteaseHit {
    id: i64,
    name: String,
    artist: String,
    album: Option<String>,
    duration_ms: u64,
}

fn parse_netease_search(v: &Value) -> Vec<NeteaseHit> {
    v.pointer("/result/songs")
        .and_then(|s| s.as_array())
        .map(|songs| {
            songs
                .iter()
                .filter_map(|s| {
                    let artists: Vec<&str> = s.get("artists")?.as_array()?.iter().filter_map(|a| a.get("name")?.as_str()).filter(|n| !n.is_empty()).collect();
                    Some(NeteaseHit {
                        id: s.get("id")?.as_i64()?,
                        name: s.get("name")?.as_str()?.to_string(),
                        artist: artists.join(" / "),
                        album: s.pointer("/album/name").and_then(|a| a.as_str()).map(str::to_string),
                        duration_ms: s.get("duration").and_then(|d| d.as_u64()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// LRC text of a `/api/song/lyric` response; None for empty, "pure music" or uncollected.
fn parse_netease_lyric(v: &Value) -> Option<String> {
    let l = v.pointer("/lrc/lyric")?.as_str()?.trim();
    if l.is_empty() || l.contains("纯音乐，请欣赏") || l.contains("純音楽") && l.lines().count() < 3 {
        return None;
    }
    Some(l.to_string())
}

pub async fn netease(req: &Req) -> AppResult<Vec<LyricsCandidate>> {
    let c = http(BROWSER_UA)?;
    let get = |url: String, q: Vec<(&'static str, String)>| {
        let c = c.clone();
        async move {
            let r = c.get(url).header("Referer", "https://music.163.com/").query(&q).send().await?;
            if !r.status().is_success() {
                return Err(AppError::Other(format!("netease status {}", r.status())));
            }
            Ok::<Value, AppError>(r.json().await?)
        }
    };
    let searches = futures_util::future::join_all(req.queries.iter().take(2).map(|q| {
        get("https://music.163.com/api/search/get".into(), vec![("s", q.clone()), ("type", "1".into()), ("limit", "6".into())])
    }))
    .await;
    let mut hits: Vec<NeteaseHit> = Vec::new();
    let mut first_err = None;
    let mut any_ok = false;
    for r in searches {
        match r {
            Ok(v) => {
                any_ok = true;
                for h in parse_netease_search(&v).into_iter().take(5) {
                    if !hits.iter().any(|x| x.id == h.id) {
                        hits.push(h);
                    }
                }
            }
            Err(e) => first_err = first_err.or(Some(e)),
        }
    }
    if !any_ok {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    hits.truncate(6);
    let lyrics = futures_util::future::join_all(hits.iter().map(|h| {
        get("https://music.163.com/api/song/lyric".into(), vec![("id", h.id.to_string()), ("lv", "1".into()), ("kv", "1".into()), ("tv", "-1".into())])
    }))
    .await;
    Ok(hits
        .iter()
        .zip(lyrics)
        .filter_map(|(h, l)| {
            let text = parse_netease_lyric(&l.ok()?)?;
            candidate("netease", &h.name, &h.artist, h.album.clone(), Some(h.duration_ms), &text)
        })
        .collect())
}

// ───────────────────────── Kugou ─────────────────────────

#[derive(Debug, Clone, PartialEq)]
struct KugouHit {
    hash: String,
    song: String,
    singer: String,
    album: Option<String>,
    duration_ms: u64,
}

fn parse_kugou_search(v: &Value) -> Vec<KugouHit> {
    v.pointer("/data/info")
        .and_then(|i| i.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some(KugouHit {
                        hash: s.get("hash")?.as_str()?.to_string(),
                        song: s.get("songname")?.as_str()?.to_string(),
                        singer: s.get("singername").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        album: s.get("album_name").and_then(|x| x.as_str()).map(str::to_string),
                        duration_ms: s.get("duration").and_then(|d| d.as_u64()).unwrap_or(0) * 1000,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// First krcs candidate: (id, accesskey).
fn parse_krcs(v: &Value) -> Option<(String, String)> {
    let c = v.get("candidates")?.as_array()?.first()?;
    let id = match c.get("id")? {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    Some((id, c.get("accesskey")?.as_str()?.to_string()))
}

/// Decode standard base64 (padding and whitespace tolerated).
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for ch in s.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// LRC text of a `lyrics.kugou.com/download` response.
fn parse_kugou_download(v: &Value) -> Option<String> {
    let bytes = base64_decode(v.get("content")?.as_str()?)?;
    let t = String::from_utf8(bytes).ok()?;
    let t = t.trim_start_matches('\u{feff}').trim().to_string();
    Some(t).filter(|t| !t.is_empty())
}

async fn kugou_lyrics(c: &reqwest::Client, hit: &KugouHit) -> AppResult<Option<LyricsCandidate>> {
    let keyword = if hit.singer.is_empty() { hit.song.clone() } else { format!("{} - {}", hit.singer, hit.song) };
    let r: Value = c
        .get("https://krcs.kugou.com/search")
        .query(&[("ver", "1"), ("man", "yes"), ("client", "mobi"), ("keyword", &keyword), ("duration", &hit.duration_ms.to_string()), ("hash", &hit.hash)])
        .send()
        .await?
        .json()
        .await?;
    let Some((id, key)) = parse_krcs(&r) else { return Ok(None) };
    let d: Value = c
        .get("https://lyrics.kugou.com/download")
        .query(&[("ver", "1"), ("client", "pc"), ("id", &id), ("accesskey", &key), ("fmt", "lrc"), ("charset", "utf8")])
        .send()
        .await?
        .json()
        .await?;
    Ok(parse_kugou_download(&d).and_then(|t| candidate("kugou", &hit.song, &hit.singer, hit.album.clone(), Some(hit.duration_ms), &t)))
}

pub async fn kugou(req: &Req) -> AppResult<Vec<LyricsCandidate>> {
    let c = http(BROWSER_UA)?;
    let searches = futures_util::future::join_all(req.queries.iter().take(2).map(|q| {
        let c = c.clone();
        let q = q.clone();
        async move {
            // plain http on purpose: the https certificate of mobilecdn.kugou.com does not match
            let r = c
                .get("http://mobilecdn.kugou.com/api/v3/search/song")
                .query(&[("keyword", q.as_str()), ("page", "1"), ("pagesize", "6")])
                .send()
                .await?;
            Ok::<Value, AppError>(r.json().await?)
        }
    }))
    .await;
    let mut hits: Vec<KugouHit> = Vec::new();
    let mut first_err = None;
    let mut any_ok = false;
    for r in searches {
        match r {
            Ok(v) => {
                any_ok = true;
                for h in parse_kugou_search(&v).into_iter().take(4) {
                    if !hits.iter().any(|x| x.hash == h.hash) {
                        hits.push(h);
                    }
                }
            }
            Err(e) => first_err = first_err.or(Some(e)),
        }
    }
    if !any_ok {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    hits.truncate(6);
    let res = futures_util::future::join_all(hits.iter().map(|h| kugou_lyrics(&c, h))).await;
    Ok(res.into_iter().filter_map(|r| r.ok().flatten()).collect())
}

// ───────────────────────── YouTube subtitles ─────────────────────────

static VTT_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());

fn vtt_time_ms(s: &str) -> Option<u64> {
    let s = s.trim().replace(',', ".");
    let (hms, frac) = s.split_once('.').unwrap_or((&s, "0"));
    let nums: Vec<u64> = hms.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let secs = match nums.as_slice() {
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => return None,
    };
    let frac_ms: u64 = format!("{:0<3}", frac).chars().take(3).collect::<String>().parse().ok()?;
    Some(secs * 1000 + frac_ms)
}

/// Convert WebVTT cues to LRC (one `[mm:ss.xx]` line per cue, consecutive duplicates removed).
pub fn vtt_to_lrc(vtt: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut last_text = String::new();
    let mut lines = vtt.trim_start_matches('\u{feff}').lines().peekable();
    while let Some(line) = lines.next() {
        let Some((start, _)) = line.split_once("-->") else { continue };
        let Some(ms) = vtt_time_ms(start) else { continue };
        let mut parts: Vec<String> = Vec::new();
        while let Some(t) = lines.peek() {
            if t.trim().is_empty() {
                break;
            }
            let t = lines.next().unwrap_or_default();
            let t = VTT_TAG.replace_all(t, "");
            let t = t.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&quot;", "\"").replace("&#39;", "'");
            let t = t.trim();
            if !t.is_empty() {
                parts.push(t.to_string());
            }
        }
        let text = parts.join(" ");
        if text.is_empty() || text == last_text {
            continue;
        }
        last_text = text.clone();
        let cs = (ms % 1000) / 10;
        out.push(format!("[{:02}:{:02}.{:02}]{}", ms / 60000, (ms / 1000) % 60, cs, text));
    }
    out.join("\n")
}

fn is_youtube_url(u: &str) -> bool {
    url::Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.to_lowercase())).map(|h| h == "youtu.be" || h == "youtube.com" || h.ends_with(".youtube.com")).unwrap_or(false)
}

/// Manual subtitles through yt-dlp (auto-generated captions are deliberately not requested).
pub async fn youtube(req: &Req) -> AppResult<Vec<LyricsCandidate>> {
    let Some(url) = req.source_url.as_deref().filter(|u| is_youtube_url(u) && crate::download::is_http_url(u)) else { return Ok(vec![]) };
    let exe = crate::download::tools::tool_in(&super::tools_dir(), crate::download::tools::YTDLP_EXE);
    if !exe.exists() {
        return Ok(vec![]);
    }
    let dir = std::env::temp_dir().join(format!("foxtrot-lyrics-{}-{}", std::process::id(), req.track_id));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let mut cmd = crate::download::tools::command(&exe);
    cmd.arg("--ignore-config")
        .args(["--no-warnings", "--no-playlist", "--skip-download", "--write-subs", "--sub-langs", "ja,en,.*", "--sub-format", "vtt", "--socket-timeout", "15"])
        .arg("-o")
        .arg(dir.join("s.%(ext)s"))
        .arg("--")
        .arg(url);
    let run = tokio::time::timeout(Duration::from_secs(timeout_secs("youtube") - 2), cmd.output()).await;
    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(Ok(_)) = &run {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(lang) = name.strip_prefix("s.").and_then(|n| n.strip_suffix(".vtt")) {
                    if let Ok(t) = std::fs::read_to_string(e.path()) {
                        files.push((lang.to_string(), t));
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    run.map_err(|_| AppError::Other("yt-dlp subtitle fetch timed out".into()))??;
    // Prefer the language of the title: Japanese titles first look for ja, others for en.
    let japanese = req.title.chars().any(|c| matches!(c as u32, 0x3040..=0x30ff | 0x4e00..=0x9fff));
    let rank = |lang: &str| -> usize {
        let l = lang.to_lowercase();
        let (first, second) = if japanese { ("ja", "en") } else { ("en", "ja") };
        if l.starts_with(first) {
            0
        } else if l.starts_with(second) {
            1
        } else {
            2
        }
    };
    files.sort_by_key(|(l, _)| rank(l));
    Ok(files
        .into_iter()
        .take(3)
        .filter_map(|(lang, vtt)| {
            let lrc = vtt_to_lrc(&vtt);
            candidate("youtube", &req.title, &req.artist, Some(format!("YouTube subtitles ({lang})")), Some(req.duration_ms), &lrc)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn vtt_conversion() {
        let vtt = "WEBVTT\nKind: captions\nLanguage: ja\n\nNOTE x\n\n1\n00:00:01.500 --> 00:00:03.000 align:start\n夜に<c.colorFFFFFF>浮かんでいた</c>\n\n00:00:03.500 --> 00:00:05.000\n海月の&amp;月\nが爆ぜた\n\n00:00:05.100 --> 00:00:06.000\n海月の&amp;月 が爆ぜた\n\n01:02:03.040 --> 01:02:04.000\nLate\n";
        let lrc = vtt_to_lrc(vtt);
        assert_eq!(lrc, "[00:01.50]夜に浮かんでいた\n[00:03.50]海月の&月 が爆ぜた\n[62:03.04]Late");
        assert!(super::super::looks_like_lrc(&lrc));
        // mm:ss.mmm form
        assert_eq!(vtt_to_lrc("WEBVTT\n\n00:07.250 --> 00:08.000\nHi\n"), "[00:07.25]Hi");
    }

    #[test]
    fn base64() {
        assert_eq!(base64_decode("W3RpOuOBnw==").unwrap(), "[ti:た".as_bytes());
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode("aGVs\r\nbG8").unwrap(), b"hello");
        assert!(base64_decode("a$b").is_none());
    }

    #[test]
    fn kugou_parsing() {
        let search = json!({"status":1,"data":{"info":[{"hash":"8ac03ddfdef6f98fbe83ff703886857b","songname":"ただ君に晴れ","singername":"ヨルシカ","album_name":"負け犬にアンコールはいらない","duration":199}]}});
        let hits = parse_kugou_search(&search);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].duration_ms, 199_000);
        assert_eq!(hits[0].singer, "ヨルシカ");
        let krcs = json!({"status":200,"candidates":[{"id":"437680962","accesskey":"300DE59EBC060DD8A35033CD62D28008","song":"ただ君に晴れ","duration":199000}]});
        assert_eq!(parse_krcs(&krcs), Some(("437680962".into(), "300DE59EBC060DD8A35033CD62D28008".into())));
        assert_eq!(parse_krcs(&json!({"candidates":[]})), None);
        // "[ti:ただ君に晴れ]\r\n[kana:1x]\r\n[00:01.00]夜に"
        let content = "W3RpOuOBn+OBoOWQm+OBq+aZtOOCjF0NCltrYW5hOjF4XQ0KWzAwOjAxLjAwXeWknOOBqw==";
        let t = parse_kugou_download(&json!({"status":200,"content":content})).unwrap();
        assert!(t.starts_with("[ti:ただ君に晴れ]"), "{t}");
        let c = candidate("kugou", "x", "y", None, Some(1000), &t).unwrap();
        assert_eq!(c.synced_lrc.as_deref(), Some("[00:01.00]夜に"));
        assert_eq!(c.plain.as_deref(), Some("夜に"));
    }

    #[test]
    fn netease_parsing() {
        let search = json!({"result":{"songCount":2,"songs":[
            {"id":557579321,"name":"ただ君に晴れ","artists":[{"id":1,"name":"ヨルシカ"}],"album":{"id":2,"name":"負け犬にアンコールはいらない"},"duration":198973},
            {"id":1987827375,"name":"ただ君に晴れ calkyon","artists":[{"name":"Calkyon"},{"name":"n-buna"}],"album":{"name":"x"},"duration":203423}]}});
        let hits = parse_netease_search(&search);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0], NeteaseHit { id: 557579321, name: "ただ君に晴れ".into(), artist: "ヨルシカ".into(), album: Some("負け犬にアンコールはいらない".into()), duration_ms: 198973 });
        assert_eq!(hits[1].artist, "Calkyon / n-buna");
        assert!(parse_netease_search(&json!({"result":{}})).is_empty());

        let lyric = json!({"code":200,"lrc":{"version":1,"lyric":"[00:00.000] 作词 : n-buna\n[00:00.110] 作曲 : n-buna\n[00:00.330]夜に浮かんでいた\n[00:03.860]海月（くらげ)のような月が爆(は)ぜた\n"},"tlyric":{"lyric":"[00:00.330]浮游在夜晚中的"}});
        let text = parse_netease_lyric(&lyric).unwrap();
        let c = candidate("netease", "t", "a", None, None, &text).unwrap();
        let lrc = c.synced_lrc.unwrap();
        assert!(!lrc.contains("作词") && !lrc.contains("作曲"));
        assert!(lrc.starts_with("[00:00.330]夜に"));
        assert_eq!(c.plain.unwrap(), "夜に浮かんでいた\n海月（くらげ)のような月が爆(は)ぜた");
        assert_eq!(parse_netease_lyric(&json!({"lrc":{"lyric":""}})), None);
        assert_eq!(parse_netease_lyric(&json!({"lrc":{"lyric":"[00:00.00]纯音乐，请欣赏"}})), None);
    }

    #[test]
    fn lrclib_parsing() {
        let items: Vec<LrcLibItem> = serde_json::from_value(json!([
            {"id":1,"trackName":"ただ君に晴れ","artistName":"ヨルシカ","albumName":"A","duration":197,"instrumental":false,"plainLyrics":"夜に\n海月","syncedLyrics":"[00:00.04] 夜に\n[00:03.50] 海月"},
            {"id":2,"trackName":"Plain","artistName":"X","duration":100.5,"instrumental":false,"plainLyrics":"only plain","syncedLyrics":null},
            {"id":3,"trackName":"Inst","artistName":"X","duration":100,"instrumental":true,"plainLyrics":null,"syncedLyrics":null},
            {"id":4,"trackName":"Empty","artistName":"X","duration":100,"instrumental":false,"plainLyrics":null,"syncedLyrics":null}
        ]))
        .unwrap();
        let c = parse_lrclib(items);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].duration_ms, Some(197_000));
        assert!(c[0].synced_lrc.is_some());
        assert!(c[1].synced_lrc.is_none() && c[1].plain.as_deref() == Some("only plain"));
        assert!(c[2].instrumental);
    }

    #[test]
    fn youtube_url_detection() {
        assert!(is_youtube_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://youtu.be/abc"));
        assert!(!is_youtube_url("https://soundcloud.com/a/b"));
        assert!(!is_youtube_url("https://notyoutube.com/x"));
    }
}
