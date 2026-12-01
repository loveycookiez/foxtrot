//! cpal output: a lock-free SPSC sample ring between the engine thread (producer) and the
//! device callback (consumer). The callback never allocates, locks or panics.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// Interleaved stereo f32 ring. Counters are in samples and monotonically increasing.
pub struct Ring {
    buf: Box<[AtomicU32]>,
    /// Total samples written / read since creation.
    produced: AtomicU64,
    consumed: AtomicU64,
    /// Consumer discards everything below this counter (flush request).
    flush_to: AtomicU64,
    pub gain_target: Arc<AtomicU32>,
    pub error: AtomicBool,
    pub underruns: AtomicU64,
}

impl Ring {
    pub fn new(capacity_samples: usize, gain: Arc<AtomicU32>) -> Self {
        let cap = capacity_samples.max(1024) & !1;
        Self {
            buf: (0..cap).map(|_| AtomicU32::new(0)).collect(),
            produced: AtomicU64::new(0),
            consumed: AtomicU64::new(0),
            flush_to: AtomicU64::new(0),
            gain_target: gain,
            error: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Samples currently waiting to be played (excluding ones already doomed by a flush).
    pub fn len(&self) -> usize {
        let p = self.produced.load(Ordering::Acquire);
        let c = self.consumed.load(Ordering::Acquire).max(self.flush_to.load(Ordering::Acquire));
        p.saturating_sub(c) as usize
    }

    pub fn free(&self) -> usize {
        let p = self.produced.load(Ordering::Relaxed);
        let c = self.consumed.load(Ordering::Acquire);
        self.buf.len().saturating_sub(p.saturating_sub(c) as usize)
    }

    /// Producer: append samples (caller guarantees `free() >= data.len()`).
    pub fn push(&self, data: &[f32]) {
        let n = data.len().min(self.free());
        let p = self.produced.load(Ordering::Relaxed);
        let cap = self.buf.len() as u64;
        for (i, v) in data[..n].iter().enumerate() {
            self.buf[((p + i as u64) % cap) as usize].store(v.to_bits(), Ordering::Relaxed);
        }
        self.produced.store(p + n as u64, Ordering::Release);
    }

    /// Producer: drop everything currently buffered (consumer discards it on its next call).
    pub fn flush(&self) {
        self.flush_to.store(self.produced.load(Ordering::Relaxed), Ordering::Release);
    }
}

/// Everything the callback needs, moved into the closure.
struct Callback {
    ring: Arc<Ring>,
    gain: f32,
    channels: usize,
}

impl Callback {
    #[inline]
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T]) {
        let ring = &*self.ring;
        let cap = ring.buf.len() as u64;
        let mut c = ring.consumed.load(Ordering::Relaxed);
        let p = ring.produced.load(Ordering::Acquire);
        let flush = ring.flush_to.load(Ordering::Acquire);
        if c < flush {
            c = flush.min(p);
        }
        let target = f32::from_bits(ring.gain_target.load(Ordering::Relaxed));
        let ch = self.channels.max(1);
        let mut underrun = false;
        for frame in out.chunks_mut(ch) {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            if p.saturating_sub(c) >= 2 {
                l = f32::from_bits(ring.buf[(c % cap) as usize].load(Ordering::Relaxed));
                r = f32::from_bits(ring.buf[((c + 1) % cap) as usize].load(Ordering::Relaxed));
                c += 2;
            } else {
                underrun = true;
            }
            // One-pole smoothing (~10 ms) toward the target gain: no zipper noise.
            self.gain += (target - self.gain) * 0.002;
            let (l, r) = ((l * self.gain).clamp(-1.0, 1.0), (r * self.gain).clamp(-1.0, 1.0));
            match frame.len() {
                1 => frame[0] = T::from_sample((l + r) * 0.5),
                _ => {
                    frame[0] = T::from_sample(l);
                    frame[1] = T::from_sample(r);
                    for extra in frame.iter_mut().skip(2) {
                        *extra = T::from_sample(0.0);
                    }
                }
            }
        }
        if underrun {
            ring.underruns.fetch_add(1, Ordering::Relaxed);
        }
        ring.consumed.store(c, Ordering::Release);
    }
}

pub struct Output {
    _stream: cpal::Stream,
    pub ring: Arc<Ring>,
    pub rate: u32,
    pub device_name: String,
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Unknown device".into())
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names: Vec<String> = host
        .output_devices()
        .map(|it| it.map(|d| device_name(&d)).collect())
        .unwrap_or_default();
    names.dedup();
    names
}

fn find_device(host: &cpal::Host, wanted: Option<&str>) -> Option<cpal::Device> {
    if let Some(name) = wanted.filter(|n| !n.trim().is_empty()) {
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                if device_name(&d) == name {
                    return Some(d);
                }
            }
        }
        log::warn!("output device '{name}' not found, using default");
    }
    host.default_output_device()
}

impl Output {
    /// Open the named device (or the default one) and start the stream.
    pub fn open(wanted: Option<&str>, gain: Arc<AtomicU32>) -> Result<Output, String> {
        let host = cpal::default_host();
        let device = find_device(&host, wanted).ok_or_else(|| "No audio output device available".to_string())?;
        let name = device_name(&device);
        let cfg = device.default_output_config().map_err(|e| format!("Cannot query output device '{name}': {e}"))?;
        let rate = cfg.sample_rate();
        let channels = cfg.channels() as usize;
        let format = cfg.sample_format();
        let config = cfg.config();
        // ~0.5 s of stereo audio.
        let ring = Arc::new(Ring::new(rate as usize, gain));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, ring.clone(), channels),
            SampleFormat::I16 => build::<i16>(&device, &config, ring.clone(), channels),
            SampleFormat::I32 => build::<i32>(&device, &config, ring.clone(), channels),
            SampleFormat::U16 => build::<u16>(&device, &config, ring.clone(), channels),
            other => Err(format!("Unsupported output sample format {other:?}")),
        }
        .map_err(|e| format!("Cannot open output device '{name}': {e}"))?;
        stream.play().map_err(|e| format!("Cannot start output on '{name}': {e}"))?;
        Ok(Output { _stream: stream, ring, rate, device_name: name })
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    ring: Arc<Ring>,
    channels: usize,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    let mut cb = Callback { ring: ring.clone(), gain: 0.0, channels };
    let err_ring = ring;
    device
        .build_output_stream::<T, _, _>(
            *config,
            move |data: &mut [T], _| cb.fill(data),
            move |e| {
                if is_transient(&e) {
                    log::warn!("audio stream: {e}");
                    return;
                }
                log::error!("audio stream error: {e}");
                err_ring.error.store(true, Ordering::Release);
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// Stream errors after which the stream keeps running, so it must not be rebuilt. Linux: ALSA
/// (usually via PipeWire/PulseAudio) reports buffer underruns, which happen now and then and
/// only cause a short glitch; rebuilding the stream for each one made playback stutter and
/// showed "Audio output device lost". Windows keeps its previous behaviour.
#[cfg(not(windows))]
fn is_transient(e: &cpal::Error) -> bool {
    matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged)
}
#[cfg(windows)]
fn is_transient(_e: &cpal::Error) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(cap: usize) -> Ring {
        Ring::new(cap, Arc::new(AtomicU32::new(1.0f32.to_bits())))
    }

    #[test]
    fn push_len_free() {
        let r = ring(2048);
        assert_eq!(r.capacity(), 2048);
        r.push(&[0.5; 100]);
        assert_eq!(r.len(), 100);
        assert_eq!(r.free(), 2048 - 100);
    }

    #[test]
    fn callback_reads_and_wraps() {
        let r = Arc::new(ring(2048));
        let mut cb = Callback { ring: r.clone(), gain: 1.0, channels: 2 };
        let mut total = 0;
        for round in 0..20 {
            let data: Vec<f32> = (0..1000).map(|i| ((round * 1000 + i) % 7) as f32 * 0.01).collect();
            r.push(&data);
            let mut out = vec![0.0f32; 1000];
            cb.fill(&mut out);
            for (a, b) in out.iter().zip(&data) {
                assert!((a - b).abs() < 1e-6, "{a} vs {b}");
            }
            total += 1000;
        }
        assert_eq!(total, 20000);
        assert_eq!(r.len(), 0);
    }

    #[test]
    fn underrun_gives_silence_and_flush_discards() {
        let r = Arc::new(ring(2048));
        let mut cb = Callback { ring: r.clone(), gain: 1.0, channels: 2 };
        r.push(&[0.5; 10]);
        let mut out = vec![1.0f32; 20];
        cb.fill(&mut out);
        assert!(out[..10].iter().all(|v| (*v - 0.5).abs() < 1e-6));
        assert!(out[10..].iter().all(|v| *v == 0.0));
        assert!(r.underruns.load(Ordering::Relaxed) > 0);

        r.push(&[0.9; 100]);
        r.flush();
        assert_eq!(r.len(), 0);
        r.push(&[0.3; 10]);
        let mut out = vec![1.0f32; 10];
        cb.fill(&mut out);
        assert!(out.iter().all(|v| (*v - 0.3).abs() < 1e-6));
    }

    #[test]
    fn channel_mapping() {
        let r = Arc::new(ring(2048));
        let mut mono = Callback { ring: r.clone(), gain: 1.0, channels: 1 };
        r.push(&[0.2, 0.6]);
        let mut out = vec![0.0f32; 1];
        mono.fill(&mut out);
        assert!((out[0] - 0.4).abs() < 1e-6);
        let mut six = Callback { ring: r.clone(), gain: 1.0, channels: 6 };
        r.push(&[0.2, 0.6]);
        let mut out = vec![9.0f32; 6];
        six.fill(&mut out);
        assert_eq!(out[2..], [0.0; 4]);
        assert!((out[1] - 0.6).abs() < 1e-6);
    }
}
