//! File decoding: symphonia (+ pure-Rust Opus decoder) -> stereo f32 -> rubato FFT
//! resampler -> interleaved stereo at the output device rate.

use std::fs::File;
use super::ffdec::{self, FfDecoder};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

const RS_CHUNK: usize = 1024;
const MAX_CONSECUTIVE_DECODE_ERRORS: u32 = 64;

fn codecs() -> &'static CodecRegistry {
    static REG: OnceLock<CodecRegistry> = OnceLock::new();
    REG.get_or_init(|| {
        let mut reg = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut reg);
        // Opus is not part of symphonia 0.6: pure-Rust decoder registered as a fallback.
        reg.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
        reg
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fill {
    /// More audio was appended to the output vector (possibly zero frames; call again).
    Data,
    /// End of stream; nothing further will be produced.
    Eof,
}

struct NativeDecoder {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    src_rate: u32,
    src_channels: usize,
    out_rate: u32,
    time_base: Option<symphonia::core::units::TimeBase>,
    resampler: Option<Fft<f32>>,
    /// Stereo interleaved at the source rate, waiting for the resampler.
    stage: Vec<f32>,
    scratch: Vec<f32>,
    rs_out: Vec<f32>,
    /// Output frames still to drop (resampler start-up delay).
    delay_left: usize,
    /// Source frames to discard after an accurate seek.
    skip_frames: u64,
    /// Source frames fed in / output frames produced since the last (re)start.
    in_frames: u64,
    out_frames: u64,
    eof: bool,
    errors: u32,
    pub duration_ms: Option<u64>,
}

impl NativeDecoder {
    pub fn open(path: &Path, out_rate: u32) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("cannot open file: {e}"))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("unsupported or corrupt file: {e}"))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| "no audio track".to_string())?;
        let track_id = track.id;
        let time_base = track.time_base;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| "track has no audio parameters".to_string())?
            .clone();
        let mut duration_ms = None;
        if let (Some(tb), Some(d)) = (time_base, track.duration) {
            if let Some(t) = tb.calc_duration(d) {
                duration_ms = Some((t.as_secs_f64() * 1000.0) as u64);
            }
        }
        if duration_ms.is_none() {
            if let (Some(n), Some(sr)) = (track.num_frames, params.sample_rate) {
                if sr > 0 {
                    duration_ms = Some(n * 1000 / sr as u64);
                }
            }
        }
        let decoder = codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| format!("unsupported codec: {e}"))?;
        let src_rate = params.sample_rate.unwrap_or(0);
        let src_channels = params.channels.as_ref().map(|c| c.count()).unwrap_or(0);
        let mut me = Self {
            path: path.to_path_buf(),
            format,
            decoder,
            track_id,
            src_rate,
            src_channels,
            out_rate: out_rate.max(1),
            time_base,
            resampler: None,
            stage: Vec::new(),
            scratch: Vec::new(),
            rs_out: Vec::new(),
            delay_left: 0,
            skip_frames: 0,
            in_frames: 0,
            out_frames: 0,
            eof: false,
            errors: 0,
            duration_ms,
        };
        if src_rate > 0 {
            me.setup_resampler(src_rate)?;
        }
        Ok(me)
    }

    fn setup_resampler(&mut self, src_rate: u32) -> Result<(), String> {
        self.src_rate = src_rate;
        if src_rate == self.out_rate {
            self.resampler = None;
            return Ok(());
        }
        let rs = Fft::<f32>::new(src_rate as usize, self.out_rate as usize, RS_CHUNK, 2, FixedSync::Input)
            .map_err(|e| format!("resampler init failed: {e}"))?;
        self.rs_out = vec![0.0; rs.output_frames_max() * 2];
        self.delay_left = rs.output_delay();
        self.resampler = Some(rs);
        Ok(())
    }

    /// Decode some more audio, appending stereo f32 at the output rate to `out`.
    pub fn fill(&mut self, out: &mut Vec<f32>) -> Result<Fill, String> {
        if self.eof {
            return Ok(self.flush(out));
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => {
                    self.eof = true;
                    return Ok(self.flush(out));
                }
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    self.eof = true;
                    return Ok(self.flush(out));
                }
                Err(SymError::ResetRequired) => {
                    self.eof = true;
                    return Ok(self.flush(out));
                }
                Err(SymError::DecodeError(_)) => {
                    self.errors += 1;
                    if self.errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        return Err("too many corrupt packets".into());
                    }
                    continue;
                }
                Err(e) => return Err(format!("read error: {e}")),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let buf = match self.decoder.decode(&packet) {
                Ok(b) => b,
                Err(SymError::DecodeError(_)) | Err(SymError::IoError(_)) => {
                    self.errors += 1;
                    if self.errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        return Err("too many corrupt packets".into());
                    }
                    continue;
                }
                Err(e) => return Err(format!("decode error: {e}")),
            };
            self.errors = 0;
            let rate = buf.spec().rate();
            let ch = buf.spec().channels().count();
            let frames = buf.frames();
            if frames == 0 {
                continue;
            }
            buf.copy_to_vec_interleaved::<f32>(&mut self.scratch);
            if rate != self.src_rate && rate > 0 {
                // Decoder reported a rate different from the container (rare).
                self.setup_resampler(rate)?;
            }
            self.src_channels = ch;
            self.append_stereo(frames, ch);
            let before = out.len();
            self.drain_stage(out, false);
            if out.len() > before {
                return Ok(Fill::Data);
            }
        }
    }

    /// Convert `self.scratch` (interleaved, `ch` channels) to stereo and append to `stage`.
    fn append_stereo(&mut self, frames: usize, ch: usize) {
        let mut skip = 0usize;
        if self.skip_frames > 0 {
            skip = (self.skip_frames as usize).min(frames);
            self.skip_frames -= skip as u64;
        }
        let src = &self.scratch;
        let n = frames.min(src.len() / ch.max(1));
        self.stage.reserve((n - skip.min(n)) * 2);
        for f in skip..n {
            let s = &src[f * ch..f * ch + ch];
            let (l, r) = match ch {
                1 => (s[0], s[0]),
                2 => (s[0], s[1]),
                _ => {
                    // Rough downmix: front pair + 0.707 * centre, rear pair folded in.
                    let c = s.get(2).copied().unwrap_or(0.0) * 0.707;
                    let (rl, rr) = if ch >= 6 { (s[4], s[5]) } else if ch >= 5 { (s[3], s[4]) } else { (0.0, 0.0) };
                    ((s[0] + c + rl * 0.707) * 0.6, (s[1] + c + rr * 0.707) * 0.6)
                }
            };
            self.stage.push(l);
            self.stage.push(r);
        }
        self.in_frames += (n - skip.min(n)) as u64;
    }

    /// Move staged audio to `out`, resampling when needed. With `flush`, feeds zero-padded
    /// chunks until the expected number of output frames has been produced.
    fn drain_stage(&mut self, out: &mut Vec<f32>, flush: bool) {
        let Some(rs) = self.resampler.as_mut() else {
            out.extend_from_slice(&self.stage);
            self.out_frames += (self.stage.len() / 2) as u64;
            self.stage.clear();
            return;
        };
        let ratio = self.out_rate as f64 / self.src_rate.max(1) as f64;
        let expected = |inf: u64| (inf as f64 * ratio).ceil() as u64;
        let mut consumed = 0usize; // in samples
        loop {
            let need = rs.input_frames_next();
            let have = (self.stage.len() - consumed) / 2;
            let mut partial = None;
            if have < need {
                if !flush {
                    break;
                }
                // Zero-pad the tail so the resampler can flush its delay line.
                partial = Some(have);
                self.stage.resize(consumed + need * 2, 0.0);
            }
            let (Ok(inp), Ok(mut outp)) = (
                InterleavedSlice::new(&self.stage[consumed..], 2, need),
                InterleavedSlice::new_mut(&mut self.rs_out[..], 2, rs.output_frames_max()),
            ) else {
                break;
            };
            let indexing = partial.map(|n| rubato::Indexing { partial_len: Some(n), ..Default::default() });
            let Ok((nin, nout)) = rs.process_into_buffer(&inp, &mut outp, indexing.as_ref()) else {
                break;
            };
            consumed += nin * 2;
            let mut start = 0usize;
            if self.delay_left > 0 {
                let d = self.delay_left.min(nout);
                self.delay_left -= d;
                start = d;
            }
            let mut count = nout - start;
            if flush {
                let room = expected(self.in_frames).saturating_sub(self.out_frames) as usize;
                count = count.min(room);
            }
            out.extend_from_slice(&self.rs_out[start * 2..(start + count) * 2]);
            self.out_frames += count as u64;
            if partial.is_some() {
                consumed = self.stage.len();
                if count == 0 || self.out_frames >= expected(self.in_frames) {
                    break;
                }
                // Keep feeding silence until the expected number of frames is out.
                self.stage.clear();
                consumed = 0;
            }
        }
        let c = consumed.min(self.stage.len());
        self.stage.drain(..c);
    }

    fn flush(&mut self, out: &mut Vec<f32>) -> Fill {
        let before = out.len();
        if self.resampler.is_some() {
            // Bounded: delay / chunk + a few iterations.
            for _ in 0..8 {
                let n = out.len();
                self.drain_stage(out, true);
                let expected = (self.in_frames as f64 * self.out_rate as f64 / self.src_rate.max(1) as f64).ceil() as u64;
                if out.len() == n || self.out_frames >= expected {
                    break;
                }
            }
            self.resampler = None; // nothing more will come out
        } else {
            self.drain_stage(out, true);
        }
        if out.len() > before { Fill::Data } else { Fill::Eof }
    }

    /// Seek to `ms` (accurate: decodes forward to the exact frame).
    pub fn seek(&mut self, ms: u64) -> Result<(), String> {
        if self.eof {
            // Some readers (isomp4) stay at end-of-stream after seeking once they hit EOF:
            // start over with a fresh reader instead.
            let file = File::open(&self.path).map_err(|e| format!("cannot reopen file: {e}"))?;
            let mss = MediaSourceStream::new(Box::new(file), Default::default());
            let mut hint = Hint::new();
            if let Some(ext) = self.path.extension().and_then(|e| e.to_str()) {
                hint.with_extension(ext);
            }
            self.format = symphonia::default::get_probe()
                .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
                .map_err(|e| format!("unsupported or corrupt file: {e}"))?;
        }
        let target = Time::from_millis_u64(ms);
        let seeked = self
            .format
            .seek(SeekMode::Accurate, SeekTo::Time { time: target, track_id: Some(self.track_id) })
            .map_err(|e| format!("seek failed: {e}"))?;
        self.decoder.reset();
        self.stage.clear();
        self.eof = false;
        self.errors = 0;
        self.in_frames = 0;
        self.out_frames = 0;
        self.skip_frames = 0;
        if let Some(tb) = self.time_base {
            if let (Some(req), Some(act)) = (tb.calc_time(seeked.required_ts), tb.calc_time(seeked.actual_ts)) {
                let diff = req.as_secs_f64() - act.as_secs_f64();
                if diff > 0.0 {
                    self.skip_frames = (diff * self.src_rate as f64) as u64;
                }
            }
        }
        // Fresh resampler state (re-created so the start-up delay is trimmed again).
        let r = self.src_rate;
        if self.resampler.is_some() || self.src_rate != self.out_rate {
            self.setup_resampler(r)?;
        }
        Ok(())
    }
}


enum Inner {
    Native(Box<NativeDecoder>),
    Ff(Box<FfDecoder>),
}

/// Decoder used by the engine: symphonia first, ffmpeg when symphonia cannot open the file or
/// cannot decode anything from it.
pub struct TrackDecoder {
    inner: Inner,
    path: PathBuf,
    out_rate: u32,
    /// Position of the last (re)start, used when switching to ffmpeg mid-open.
    start_ms: u64,
    produced: bool,
    pub duration_ms: Option<u64>,
}

impl TrackDecoder {
    pub fn open(path: &Path, out_rate: u32) -> Result<Self, String> {
        match NativeDecoder::open(path, out_rate) {
            Ok(d) => {
                let duration_ms = d.duration_ms;
                Ok(Self {
                    inner: Inner::Native(Box::new(d)),
                    path: path.to_path_buf(),
                    out_rate: out_rate.max(1),
                    start_ms: 0,
                    produced: false,
                    duration_ms,
                })
            }
            Err(native_err) => {
                if ffdec::ffmpeg_exe().is_none() {
                    // Be explicit when the user needs ffmpeg; keep the native error for
                    // genuinely unreadable files.
                    if crate::library::scan::formats::needs_ffmpeg(path) || native_err.starts_with("unsupported") {
                        return Err(ffdec::missing_msg(path));
                    }
                    return Err(native_err);
                }
                let ff = FfDecoder::open(path, out_rate, 0).map_err(|e| {
                    log::warn!("native decode failed ({native_err}); ffmpeg fallback failed: {e}");
                    if e.starts_with("unsupported") { native_err.clone() } else { e }
                })?;
                let duration_ms = ff.duration_ms;
                Ok(Self {
                    inner: Inner::Ff(Box::new(ff)),
                    path: path.to_path_buf(),
                    out_rate: out_rate.max(1),
                    start_ms: 0,
                    produced: false,
                    duration_ms,
                })
            }
        }
    }

    /// True when this file is being decoded through ffmpeg.
    pub fn is_fallback(&self) -> bool {
        matches!(self.inner, Inner::Ff(_))
    }

    pub fn fill(&mut self, out: &mut Vec<f32>) -> Result<Fill, String> {
        let before = out.len();
        let r = match &mut self.inner {
            Inner::Ff(f) => f.fill(out).map(|more| if more { Fill::Data } else { Fill::Eof }),
            Inner::Native(n) => {
                let r = n.fill(out);
                let failed = match &r {
                    Err(_) => true,
                    Ok(Fill::Eof) => true,
                    Ok(Fill::Data) => false,
                };
                if failed && !self.produced && out.len() == before {
                    // Nothing decodable natively (e.g. HE-AAC, unsupported profile): try ffmpeg.
                    if let Ok(ff) = FfDecoder::open(&self.path, self.out_rate, self.start_ms) {
                        log::info!("falling back to ffmpeg for {}", self.path.display());
                        if self.duration_ms.is_none() {
                            self.duration_ms = ff.duration_ms;
                        }
                        self.inner = Inner::Ff(Box::new(ff));
                        return Ok(Fill::Data);
                    }
                }
                r
            }
        };
        if out.len() > before {
            self.produced = true;
        }
        r
    }

    pub fn seek(&mut self, ms: u64) -> Result<(), String> {
        self.start_ms = ms;
        self.produced = false;
        match &mut self.inner {
            Inner::Native(n) => n.seek(ms),
            Inner::Ff(f) => f.seek(ms),
        }
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_all(d: &mut TrackDecoder) -> Vec<f32> {
        let mut out = Vec::new();
        loop {
            match d.fill(&mut out) {
                Ok(Fill::Data) => {}
                Ok(Fill::Eof) => break,
                Err(e) => panic!("decode error: {e}"),
            }
        }
        out
    }

    fn zero_crossings(l: &[f32]) -> usize {
        l.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    /// Set FOXTROT_TEST_AUDIO to a dir with `t_*.{opus,mp3,flac,m4a}` sine files
    /// (see report). Skipped when unset.
    #[test]
    fn decodes_real_files() {
        let Ok(dir) = std::env::var("FOXTROT_TEST_AUDIO") else {
            eprintln!("FOXTROT_TEST_AUDIO not set; skipping");
            return;
        };
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if !name.starts_with("t_") {
                continue;
            }
            for rate in [48000u32, 44100] {
                let mut d = TrackDecoder::open(&p, rate).unwrap_or_else(|e| panic!("{name}: {e}"));
                let pcm = decode_all(&mut d);
                let frames = pcm.len() / 2;
                let secs = frames as f64 / rate as f64;
                let expect = if name.contains("mono") || name.contains("opus48") { 5.0 } else { 6.0 };
                assert!((secs - expect).abs() < 0.08, "{name}@{rate}: {secs}s");
                let rms = (pcm.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
                assert!(rms > 0.05 && rms < 0.15, "{name}@{rate}: rms {rms}");
                let left: Vec<f32> = pcm.chunks_exact(2).map(|f| f[0]).collect();
                let freq = if name.contains("mono") || name.contains("opus48") { 1000.0 } else { 440.0 };
                let est = zero_crossings(&left) as f64 / secs;
                assert!((est - freq).abs() < freq * 0.02, "{name}@{rate}: freq {est}");

                // Seek to 2.5 s, then the rest must be (expect - 2.5) s long.
                d.seek(2500).unwrap_or_else(|e| panic!("{name}: {e}"));
                let rest = decode_all(&mut d);
                let secs = rest.len() as f64 / 2.0 / rate as f64;
                assert!((secs - (expect - 2.5)).abs() < 0.1, "{name}@{rate}: after seek {secs}s");
                let est = zero_crossings(&rest.chunks_exact(2).map(|f| f[0]).collect::<Vec<_>>()) as f64 / secs;
                assert!((est - freq).abs() < freq * 0.03, "{name}@{rate}: seek freq {est}");
                // And seek back to the start.
                d.seek(0).unwrap();
                let all = decode_all(&mut d);
                assert!((all.len() as f64 / 2.0 / rate as f64 - expect).abs() < 0.08, "{name}@{rate}: re-decode");
                checked += 1;
            }
            eprintln!("ok: {name}");
        }
        assert!(checked > 0, "no files checked");
    }

    const FIXTURES: &str = r"C:\Users\Kasutaja\AppData\Local\Temp\claude\1aed6b09613fb755\b43851f3-48f4-44c4-b9ab-09c1113b8705\scratchpad\fixtures";

    fn fixture_files() -> Vec<PathBuf> {
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(d) else { return };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if crate::library::scan::formats::is_audio(&p) {
                    out.push(p);
                }
            }
        }
        let mut v = Vec::new();
        walk(Path::new(FIXTURES), &mut v);
        v.sort();
        v
    }

    fn use_local_ffmpeg() -> bool {
        let p = PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
            .join("app.foxtrot.player")
            .join("tools")
            .join("ffmpeg.exe");
        ffdec::set_ffmpeg_path(p.clone());
        p.is_file()
    }

    fn check_tone(name: &str, rate: u32, d: &mut TrackDecoder) {
        let hz = if name.contains("embedded") { 330.0 } else { 440.0 };
        let pcm = decode_all(d);
        let secs = pcm.len() as f64 / 2.0 / rate as f64;
        assert!((secs - 6.0).abs() < 0.15, "{name}@{rate}: {secs}s");
        let left: Vec<f32> = pcm.chunks_exact(2).map(|f| f[0]).collect();
        let est = zero_crossings(&left) as f64 / secs;
        assert!((est - hz).abs() < hz * 0.03, "{name}@{rate}: freq {est}");
        assert!(left.iter().any(|v| v.abs() > 0.05), "{name}: silent");
        d.seek(2500).unwrap_or_else(|e| panic!("{name}: seek {e}"));
        let rest = decode_all(d);
        let secs = rest.len() as f64 / 2.0 / rate as f64;
        assert!((secs - 3.5).abs() < 0.2, "{name}@{rate}: after seek {secs}s");
        let est = zero_crossings(&rest.chunks_exact(2).map(|f| f[0]).collect::<Vec<_>>()) as f64 / secs;
        assert!((est - hz).abs() < hz * 0.04, "{name}@{rate}: seek freq {est}");
    }

    /// Needs the scratchpad fixtures (and a local ffmpeg for wma/wv): `-- --ignored`.
    #[test]
    #[ignore]
    fn decodes_all_fixtures() {
        let files = fixture_files();
        if files.is_empty() {
            eprintln!("fixtures absent; skipping");
            return;
        }
        let ff = use_local_ffmpeg();
        for p in files {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name.contains("Untagged") || name.contains("duplicate") {
                continue; // copies of the same tone, covered by the others
            }
            let needs = crate::library::scan::formats::needs_ffmpeg(&p);
            if needs && !ff {
                eprintln!("skip {name}: no ffmpeg");
                continue;
            }
            for rate in [48000u32, 44100] {
                let mut d = TrackDecoder::open(&p, rate).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(d.is_fallback(), needs, "{name}: unexpected backend");
                check_tone(&name, rate, &mut d);
            }
            eprintln!("ok: {name}");
        }
    }

    #[test]
    #[ignore]
    fn ffmpeg_fallback_forced_and_cleanup() {
        if !use_local_ffmpeg() || fixture_files().is_empty() {
            return;
        }
        let p = PathBuf::from(FIXTURES).join("Artist A").join("Album X").join("01 tone.mp3");
        let mut ff = FfDecoder::open(&p, 48000, 0).unwrap();
        let mut out = Vec::new();
        while out.len() < 48000 {
            ff.fill(&mut out).unwrap();
        }
        ff.seek(3000).unwrap();
        let mut rest = Vec::new();
        while ff.fill(&mut rest).unwrap() {}
        let secs = rest.len() as f64 / 2.0 / 48000.0;
        assert!((secs - 3.0).abs() < 0.1, "{secs}");
        // Drop mid-stream: no ffmpeg left behind.
        let before = ffmpeg_count();
        let mut a = FfDecoder::open(&p, 48000, 0).unwrap();
        let mut b = Vec::new();
        a.fill(&mut b).unwrap();
        drop(a);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(ffmpeg_count() <= before, "orphaned ffmpeg");
    }

    fn ffmpeg_count() -> usize {
        let o = std::process::Command::new("tasklist").args(["/FI", "IMAGENAME eq ffmpeg.exe", "/NH"]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).matches("ffmpeg.exe").count()
    }

    #[test]
    fn corrupt_file_errors_cleanly() {
        let dir = std::env::temp_dir().join("foxtrot_corrupt_test");
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["mp3", "flac", "wma", "m4a"] {
            let p = dir.join(format!("bad.{ext}"));
            std::fs::write(&p, vec![0x42u8; 5000]).unwrap();
            let r = TrackDecoder::open(&p, 48000);
            if let Ok(mut d) = r {
                let mut out = Vec::new();
                for _ in 0..10000 {
                    match d.fill(&mut out) {
                        Ok(Fill::Eof) | Err(_) => break,
                        _ => {}
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
