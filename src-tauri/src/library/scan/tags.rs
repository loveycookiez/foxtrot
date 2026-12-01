//! Read-only metadata extraction: lofty for most formats, the built-in ASF parser for WMA,
//! symphonia for anything else, then the file name. NEVER writes to the file.
use std::fs::File;
use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::prelude::*;
use lofty::probe::Probe;

use super::filename::Derived;
use super::{asf, formats};

/// What the file itself says (nothing guessed, nothing defaulted).
#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub isrc: Option<String>,
    pub duration_ms: u64,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub loudness_lufs: Option<f32>,
    /// Embedded front cover, raw bytes.
    pub cover: Option<Vec<u8>>,
}

/// Fields ready to store: tags first, then the file name / folders, then defaults.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub isrc: Option<String>,
    pub duration_ms: u64,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub loudness_lufs: Option<f32>,
    pub cover_path: Option<String>,
    pub format: String,
    pub file_size: u64,
    pub mtime_ms: i64,
}

fn clean(s: Option<impl AsRef<str>>) -> Option<String> {
    s.map(|v| v.as_ref().trim().trim_matches('\0').trim().to_string()).filter(|v| !v.is_empty())
}

/// "-6.54 dB" -> -6.54
fn parse_gain(s: &str) -> Option<f32> {
    let t = s.trim().trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    t.trim().parse::<f32>().ok().filter(|g| g.is_finite() && g.abs() < 40.0)
}

/// ReplayGain track gain (dB, relative to -18 LUFS) to an approximate integrated loudness.
pub fn lufs_from_gain(gain_db: f32) -> f32 {
    -18.0 - gain_db
}

fn read_lofty(path: &Path) -> Result<Raw, String> {
    let probe = Probe::open(path).map_err(|e| e.to_string())?.options(ParseOptions::new());
    let tf = probe.guess_file_type().map_err(|e| e.to_string())?.read().map_err(|e| e.to_string())?;
    let mut raw = Raw::default();
    let p = tf.properties();
    raw.duration_ms = p.duration().as_millis() as u64;
    raw.bitrate_kbps = p.audio_bitrate().filter(|b| *b > 0);
    raw.sample_rate = p.sample_rate().filter(|b| *b > 0);
    raw.bit_depth = p.bit_depth().filter(|b| *b > 0).map(u32::from);

    let mut tags: Vec<&lofty::tag::Tag> = Vec::new();
    if let Some(t) = tf.primary_tag() {
        tags.push(t);
    }
    for t in tf.tags() {
        if !tags.iter().any(|x| std::ptr::eq(*x, t)) {
            tags.push(t);
        }
    }
    for t in &tags {
        if raw.title.is_none() {
            raw.title = clean(t.title());
        }
        if raw.artist.is_none() {
            raw.artist = clean(t.artist());
        }
        if raw.album.is_none() {
            raw.album = clean(t.album());
        }
        if raw.album_artist.is_none() {
            raw.album_artist = clean(t.get_string(ItemKey::AlbumArtist));
        }
        if raw.genre.is_none() {
            raw.genre = clean(t.genre());
        }
        if raw.year.is_none() {
            raw.year = t
                .date()
                .map(|d| d.year as i32)
                .or_else(|| t.get_string(ItemKey::Year).and_then(|y| y.trim().get(..4)).and_then(|y| y.parse().ok()))
                .filter(|y| *y > 0);
        }
        if raw.track_no.is_none() {
            raw.track_no = t.track().filter(|n| *n > 0);
        }
        if raw.isrc.is_none() {
            raw.isrc = clean(t.get_string(ItemKey::Isrc)).map(|s| s.replace('-', "").to_uppercase());
        }
        if raw.loudness_lufs.is_none() {
            raw.loudness_lufs =
                t.get_string(ItemKey::ReplayGainTrackGain).and_then(parse_gain).map(lufs_from_gain);
        }
        if raw.cover.is_none() {
            let pic = t
                .pictures()
                .iter()
                .find(|p| p.pic_type() == PictureType::CoverFront)
                .or_else(|| t.pictures().first());
            raw.cover = pic.map(|p| p.data().to_vec()).filter(|d| !d.is_empty());
        }
    }
    Ok(raw)
}

fn from_asf(i: asf::AsfInfo) -> Raw {
    Raw {
        title: i.title,
        artist: i.artist,
        album: i.album,
        album_artist: i.album_artist,
        genre: i.genre,
        year: i.year,
        track_no: i.track_no,
        isrc: i.isrc,
        duration_ms: i.duration_ms,
        bitrate_kbps: i.bitrate_kbps,
        sample_rate: i.sample_rate,
        bit_depth: i.bit_depth,
        loudness_lufs: None,
        cover: i.cover,
    }
}

/// Duration / sample rate from symphonia, for files lofty cannot parse (webm, mka, ...).
fn read_symphonia(path: &Path) -> Option<Raw> {
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;

    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .ok()?;
    let track = format.default_track(TrackType::Audio)?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio());
    let sample_rate = params.and_then(|p| p.sample_rate);
    let mut duration_ms = 0u64;
    if let (Some(tb), Some(d)) = (track.time_base, track.duration) {
        if let Some(t) = tb.calc_duration(d) {
            duration_ms = (t.as_secs_f64() * 1000.0) as u64;
        }
    }
    if duration_ms == 0 {
        let mi = format.media_info();
        if let (Some(tb), Some(d)) = (mi.time_base, mi.duration) {
            if let Some(t) = tb.calc_duration(d) {
                duration_ms = (t.as_secs_f64() * 1000.0) as u64;
            }
        }
    }
    if duration_ms == 0 {
        if let (Some(n), Some(sr)) = (track.num_frames, sample_rate) {
            if sr > 0 {
                duration_ms = n * 1000 / sr as u64;
            }
        }
    }
    Some(Raw { duration_ms, sample_rate, bit_depth: params.and_then(|p| p.bits_per_sample), ..Default::default() })
}

/// Read what the file says about itself. For formats only ffmpeg can play (wma, ape, ...) a
/// file that no reader understands is still returned (empty) so it is added by file name.
pub fn read_raw(path: &Path, file_size: u64) -> Result<Raw, String> {
    let ext = formats::format_of(path);
    let mut raw = if ext == "wma" || ext == "asf" {
        match asf::read(path) {
            Some(i) => from_asf(i),
            None => read_lofty(path).or_else(|e| fallback(path, e))?,
        }
    } else {
        match read_lofty(path) {
            Ok(r) => r,
            Err(e) => fallback(path, e)?,
        }
    };
    if raw.bitrate_kbps.is_none() && raw.duration_ms > 0 && file_size > 0 {
        let kbps = file_size.saturating_mul(8) / raw.duration_ms;
        if kbps > 0 {
            raw.bitrate_kbps = Some(kbps.min(u32::MAX as u64) as u32);
        }
    }
    Ok(raw)
}

fn fallback(path: &Path, lofty_err: String) -> Result<Raw, String> {
    if let Some(r) = read_symphonia(path) {
        return Ok(r);
    }
    if formats::needs_ffmpeg(path) {
        return Ok(Raw::default());
    }
    Err(lofty_err)
}

/// Combine tags with the file-name guess and defaults.
pub fn resolve(raw: Raw, d: &Derived) -> (Meta, Option<Vec<u8>>) {
    let artist = raw
        .artist
        .clone()
        .or_else(|| d.artist.clone())
        .or_else(|| raw.album_artist.clone())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let m = Meta {
        title: raw.title.clone().unwrap_or_else(|| d.title.clone()),
        artist,
        album: raw.album.clone().or_else(|| d.album.clone()),
        album_artist: raw.album_artist.clone(),
        genre: raw.genre.clone(),
        year: raw.year,
        track_no: raw.track_no.or(d.track_no),
        isrc: raw.isrc.clone(),
        duration_ms: raw.duration_ms,
        bitrate_kbps: raw.bitrate_kbps,
        sample_rate: raw.sample_rate,
        bit_depth: raw.bit_depth,
        loudness_lufs: raw.loudness_lufs,
        ..Default::default()
    };
    (m, raw.cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_parsing() {
        assert_eq!(parse_gain("-6.54 dB"), Some(-6.54));
        assert_eq!(parse_gain("+3.00 dB"), Some(3.0));
        assert_eq!(parse_gain("1.5"), Some(1.5));
        assert_eq!(parse_gain("loud"), None);
        assert!((lufs_from_gain(-6.0) - -12.0).abs() < 1e-6);
    }

    #[test]
    fn resolve_prefers_tags_then_name() {
        let d = Derived { title: "From Name".into(), artist: Some("Name Artist".into()), album: None, track_no: Some(4) };
        let (m, _) = resolve(Raw { title: Some("Tagged".into()), ..Default::default() }, &d);
        assert_eq!((m.title.as_str(), m.artist.as_str(), m.track_no), ("Tagged", "Name Artist", Some(4)));
        let (m, _) = resolve(Raw::default(), &Derived { title: "T".into(), ..Default::default() });
        assert_eq!(m.artist, "Unknown Artist");
    }
}
