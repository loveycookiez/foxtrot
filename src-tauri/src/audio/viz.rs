//! Spectrum visualizer. The engine thread copies a mono downmix of the post-EQ, pre-volume
//! signal into `VizTap` (only while enabled). A dedicated thread runs a 2048-point FFT at
//! ~30 fps and emits `player:spectrum`. The cpal callback is never involved.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use tauri::Emitter;

use super::Shared;
use crate::models::PlaybackStatus;

pub const BANDS: usize = 64;
pub const FFT_SIZE: usize = 2048;
const HIST: usize = 1 << 16;
const F_LO: f32 = 30.0;
const F_HI: f32 = 16_000.0;
const DB_FLOOR: f32 = -70.0;
const DB_CEIL: f32 = -10.0;
/// Tilt compensation in dB per octave relative to 1 kHz.
const TILT_DB_PER_OCT: f32 = 2.5;
const ATTACK: f32 = 0.7;
const DECAY: f32 = 0.14;
const FRAME: Duration = Duration::from_millis(33);

struct TapBuf {
    buf: Vec<f32>,
    /// Total mono frames ever written.
    total: u64,
    rate: u32,
    /// Estimated frame index being heard at `ref_time`.
    ref_heard: u64,
    ref_time: Instant,
}

/// Shared between the engine (producer) and the analysis thread.
pub struct VizTap {
    enabled: AtomicBool,
    stop: AtomicBool,
    inner: Mutex<TapBuf>,
}

impl VizTap {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            inner: Mutex::new(TapBuf { buf: vec![0.0; HIST], total: 0, rate: 48_000, ref_heard: 0, ref_time: Instant::now() }),
        }
    }

    #[inline]
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Engine thread: copy a stereo block as mono. `queued_frames` is what remains in the
    /// output ring after this push (i.e. how far ahead of the speakers we are).
    pub fn push_stereo(&self, stereo: &[f32], rate: u32, queued_frames: usize) {
        let mut t = self.inner.lock();
        let mut w = (t.total % HIST as u64) as usize;
        for f in stereo.chunks_exact(2) {
            t.buf[w] = (f[0] + f[1]) * 0.5;
            w += 1;
            if w == HIST {
                w = 0;
            }
        }
        t.total += (stereo.len() / 2) as u64;
        t.rate = rate.max(8000);
        t.ref_heard = t.total.saturating_sub(queued_frames as u64);
        t.ref_time = Instant::now();
    }

    /// Fill `out` with the window ending at the sample currently being heard.
    fn read_window(&self, out: &mut [f32; FFT_SIZE]) -> u32 {
        let t = self.inner.lock();
        let elapsed = t.ref_time.elapsed().as_secs_f64();
        let heard = (t.ref_heard + (elapsed * t.rate as f64) as u64).min(t.total);
        let start = heard as i64 - FFT_SIZE as i64;
        let oldest = t.total.saturating_sub(HIST as u64) as i64;
        for (i, o) in out.iter_mut().enumerate() {
            let idx = start + i as i64;
            *o = if idx < oldest.max(0) { 0.0 } else { t.buf[(idx as u64 % HIST as u64) as usize] };
        }
        t.rate
    }
}

/// 65 monotonically increasing edge frequencies (log-spaced) for 64 bands, clamped to Nyquist.
pub fn band_edges(rate: u32) -> [f32; BANDS + 1] {
    let hi = F_HI.min(rate as f32 * 0.5 * 0.98);
    let mut e = [0.0f32; BANDS + 1];
    let ratio = (hi / F_LO).ln();
    for (i, v) in e.iter_mut().enumerate() {
        *v = F_LO * (ratio * i as f32 / BANDS as f32).exp();
    }
    e
}

pub struct Analyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    mags: Vec<f32>,
    rate: u32,
    edges: [f32; BANDS + 1],
}

impl Analyzer {
    pub fn new() -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        Self {
            input: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            mags: vec![0.0; FFT_SIZE / 2 + 1],
            fft,
            window,
            rate: 48_000,
            edges: band_edges(48_000),
        }
    }

    /// Raw (unsmoothed) band levels 0..1 for one window of mono samples.
    pub fn analyze(&mut self, samples: &[f32; FFT_SIZE], rate: u32) -> [f32; BANDS] {
        if rate != self.rate {
            self.rate = rate;
            self.edges = band_edges(rate);
        }
        for ((o, s), w) in self.input.iter_mut().zip(samples).zip(&self.window) {
            *o = s * w;
        }
        if self.fft.process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch).is_err() {
            return [0.0; BANDS];
        }
        // A full-scale sine yields |X| = N/4 with a Hann window -> 0 dBFS.
        let norm = 4.0 / FFT_SIZE as f32;
        for (m, c) in self.mags.iter_mut().zip(&self.spectrum) {
            *m = c.norm() * norm;
        }
        let bin_w = rate as f32 / FFT_SIZE as f32;
        let last = self.mags.len() - 1;
        let mut out = [0.0f32; BANDS];
        for (b, o) in out.iter_mut().enumerate() {
            let (lo, hi) = (self.edges[b] / bin_w, self.edges[b + 1] / bin_w);
            let mag = if hi - lo < 1.0 {
                // Narrower than a bin: interpolate at the band centre.
                let c = (0.5 * (lo + hi)).min(last as f32 - 1.0);
                let i = c.floor() as usize;
                let fr = c - i as f32;
                self.mags[i] * (1.0 - fr) + self.mags[i + 1] * fr
            } else {
                let (a, z) = (lo.ceil() as usize, (hi.floor() as usize).min(last));
                let z = z.max(a);
                let sum: f32 = self.mags[a..=z].iter().map(|m| m * m).sum();
                (sum / (z - a + 1) as f32).sqrt()
            };
            let centre = (self.edges[b] * self.edges[b + 1]).sqrt();
            let db = 20.0 * (mag + 1e-9).log10() + TILT_DB_PER_OCT * (centre / 1000.0).log2();
            *o = ((db - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0);
        }
        out
    }
}

/// Fast-attack / slow-decay smoothing.
pub struct Smoother {
    pub vals: [f32; BANDS],
}

impl Smoother {
    pub fn new() -> Self {
        Self { vals: [0.0; BANDS] }
    }
    pub fn update(&mut self, target: &[f32; BANDS]) {
        for (v, t) in self.vals.iter_mut().zip(target) {
            let k = if *t > *v { ATTACK } else { DECAY };
            *v += (t - *v) * k;
            if *v < 0.004 {
                *v = 0.0;
            }
        }
    }
    pub fn reset(&mut self) {
        self.vals = [0.0; BANDS];
    }
}

/// Analysis + emit loop. Runs until `VizTap::stop`.
pub(crate) fn run(shared: Arc<Shared>) {
    let tap = &shared.viz;
    let mut an = Analyzer::new();
    let mut sm = Smoother::new();
    let mut win = [0.0f32; FFT_SIZE];
    let mut active = false; // true while frames are being emitted
    while !tap.stop.load(Ordering::Relaxed) {
        if !tap.enabled() {
            if active {
                active = false;
                sm.reset();
                let _ = shared.app.emit("player:spectrum", vec![0.0f32; BANDS]);
            }
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let started = Instant::now();
        let playing = shared.state.read().status == PlaybackStatus::Playing;
        if playing {
            let rate = tap.read_window(&mut win);
            let raw = an.analyze(&win, rate);
            sm.update(&raw);
            active = true;
            let _ = shared.app.emit("player:spectrum", sm.vals.to_vec());
        } else if active {
            active = false;
            sm.reset();
            let _ = shared.app.emit("player:spectrum", vec![0.0f32; BANDS]);
        } else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        if let Some(rest) = FRAME.checked_sub(started.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, amp: f32) -> [f32; FFT_SIZE] {
        let mut w = [0.0f32; FFT_SIZE];
        for (i, s) in w.iter_mut().enumerate() {
            *s = amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
        }
        w
    }

    #[test]
    fn edges_are_monotonic_and_in_range() {
        for rate in [44_100u32, 48_000, 96_000] {
            let e = band_edges(rate);
            assert_eq!(e.len(), BANDS + 1);
            assert!((e[0] - F_LO).abs() < 1e-3);
            assert!(e[BANDS] <= F_HI + 1.0 && e[BANDS] < rate as f32 / 2.0);
            assert!(e.windows(2).all(|w| w[1] > w[0]));
        }
    }

    #[test]
    fn sine_peaks_in_its_band() {
        let mut an = Analyzer::new();
        for rate in [44_100u32, 48_000] {
            let out = an.analyze(&sine(1000.0, rate, 0.5), rate);
            let e = band_edges(rate);
            let peak = out.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            assert!(e[peak] <= 1000.0 * 1.15 && e[peak + 1] >= 1000.0 / 1.15, "peak band {peak} [{}, {}]", e[peak], e[peak + 1]);
            assert!(out[peak] > 0.7, "level {}", out[peak]);
            assert!(out.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn silence_is_zero() {
        let mut an = Analyzer::new();
        let out = an.analyze(&[0.0; FFT_SIZE], 48_000);
        assert!(out.iter().all(|v| *v < 0.01));
    }

    #[test]
    fn smoothing_rises_fast_and_decays() {
        let mut s = Smoother::new();
        s.update(&[1.0; BANDS]);
        assert!(s.vals[0] > 0.6);
        for _ in 0..4 {
            s.update(&[1.0; BANDS]);
        }
        let top = s.vals[0];
        s.update(&[0.0; BANDS]);
        assert!(s.vals[0] < top && s.vals[0] > 0.5, "slow fall");
        let mut prev = s.vals[0];
        for _ in 0..60 {
            s.update(&[0.0; BANDS]);
            assert!(s.vals[0] <= prev);
            prev = s.vals[0];
        }
        assert_eq!(s.vals[0], 0.0);
    }

    #[test]
    fn tap_window_follows_pushes() {
        let tap = VizTap::new();
        let block: Vec<f32> = (0..4096).flat_map(|_| [0.5f32, 0.5]).collect();
        tap.push_stereo(&block, 48_000, 0);
        let mut w = [0.0f32; FFT_SIZE];
        assert_eq!(tap.read_window(&mut w), 48_000);
        assert!(w.iter().all(|v| (*v - 0.5).abs() < 1e-6));
    }
}
