//! CONTRACT (orchestrator): which file extensions count as audio.
//!
//! `NATIVE` formats are decoded by symphonia inside the app. `FFMPEG` formats are detected and
//! added to the library, but playing them needs ffmpeg (the audio engine falls back to it; the
//! same fallback is used for any native-extension file whose codec symphonia cannot decode,
//! e.g. HE-AAC in .m4a).
use std::path::Path;

pub const NATIVE: &[&str] = &[
    "mp3", "mp2", "flac", "m4a", "m4b", "mp4a", "aac", "alac", "ogg", "oga", "opus", "wav", "wave", "aif", "aiff",
    "aifc", "caf", "webm", "mka",
];
pub const FFMPEG: &[&str] = &["wma", "asf", "ape", "wv", "mpc", "tta", "ac3", "dsf", "dff", "tak", "spx"];

fn ext_of(p: &Path) -> Option<String> {
    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase())
}

pub fn is_audio(p: &Path) -> bool {
    ext_of(p).is_some_and(|e| NATIVE.contains(&e.as_str()) || FFMPEG.contains(&e.as_str()))
}

/// True for formats only ffmpeg can decode.
pub fn needs_ffmpeg(p: &Path) -> bool {
    ext_of(p).is_some_and(|e| FFMPEG.contains(&e.as_str()))
}

/// Lowercase extension used as `Track.format` / `TrackFile.format`.
pub fn format_of(p: &Path) -> String {
    ext_of(p).unwrap_or_default()
}

/// Lossless formats rank above lossy ones when choosing a track's primary file.
pub fn is_lossless_format(fmt: &str) -> bool {
    matches!(fmt, "flac" | "wav" | "wave" | "aif" | "aiff" | "aifc" | "alac" | "ape" | "wv" | "tta" | "tak" | "dsf" | "dff")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects() {
        assert!(is_audio(Path::new("a/B.FLAC")));
        assert!(is_audio(Path::new("x.wma")));
        assert!(needs_ffmpeg(Path::new("x.WMA")));
        assert!(!needs_ffmpeg(Path::new("x.m4a")));
        assert!(!is_audio(Path::new("cover.jpg")));
        assert!(!is_audio(Path::new("video.mp4")));
        assert!(!is_audio(Path::new("noext")));
    }
}
