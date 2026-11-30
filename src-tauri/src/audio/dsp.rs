//! Pure DSP helpers: volume curve, normalization gain, peaking-biquad EQ, soft limiter,
//! linear ramps. Nothing in here allocates while processing.

use std::f64::consts::PI;

pub const EQ_FREQS: [f64; 10] =
    [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const EQ_Q: f64 = 1.41;
pub const EQ_MAX_DB: f32 = 15.0;

/// Perceptual volume curve: UI slider position (0..1) to linear gain.
pub fn volume_to_gain(v: f32) -> f32 {
    let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    v * v * v
}

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Normalization gain in dB: `target - measured`, clamped to +-12 dB. 0 when off / unknown.
pub fn normalization_db(enabled: bool, target_lufs: f32, loudness: Option<f32>) -> f32 {
    match (enabled, loudness) {
        (true, Some(l)) if l.is_finite() && target_lufs.is_finite() => (target_lufs - l).clamp(-12.0, 12.0),
        _ => 0.0,
    }
}

/// Smooth soft clipper: transparent below `KNEE`, asymptotically approaches +-1 above.
pub fn soft_limit(x: f32) -> f32 {
    const KNEE: f32 = 0.92;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let over = (a - KNEE) / (1.0 - KNEE);
        (KNEE + (1.0 - KNEE) * over.tanh()).copysign(x)
    }
}

/// Equal-power crossfade gains for progress `t` in 0..=1: (outgoing, incoming).
pub fn equal_power(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let a = t * std::f32::consts::FRAC_PI_2;
    (a.cos(), a.sin())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const IDENTITY: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    /// RBJ audio-EQ-cookbook peaking filter (a0 normalized to 1).
    pub fn peaking(rate: f64, f0: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-3 || f0 >= rate * 0.49 || rate <= 0.0 {
            return Self::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * f0 / rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    /// Magnitude response in dB at `freq` (used by tests / diagnostics).
    pub fn response_db(&self, rate: f64, freq: f64) -> f64 {
        let w = 2.0 * PI * freq / rate;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()
    }
}

/// Stereo transposed-direct-form-II biquad.
#[derive(Clone, Copy, Debug)]
struct Biquad {
    c: BiquadCoeffs,
    z: [[f64; 2]; 2],
}

impl Biquad {
    const fn new() -> Self {
        Self { c: BiquadCoeffs::IDENTITY, z: [[0.0; 2]; 2] }
    }
    #[inline]
    fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let c = &self.c;
        let z = &mut self.z[ch];
        let y = c.b0 * x + z[0];
        z[0] = c.b1 * x - c.a1 * y + z[1];
        z[1] = c.b2 * x - c.a2 * y;
        y
    }
}

/// 10-band graphic EQ + preamp operating on interleaved stereo f32.
pub struct Equalizer {
    bands: [Biquad; 10],
    active: [bool; 10],
    preamp: f32,
    enabled: bool,
}

impl Default for Equalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Equalizer {
    pub fn new() -> Self {
        Self { bands: [Biquad::new(); 10], active: [false; 10], preamp: 1.0, enabled: false }
    }

    /// Recompute coefficients (keeps filter state so live changes don't click much).
    pub fn configure(&mut self, rate: u32, enabled: bool, gains_db: &[f32], preamp_db: f32) {
        let rate = rate.max(1) as f64;
        let mut any = false;
        for i in 0..10 {
            let g = gains_db.get(i).copied().unwrap_or(0.0).clamp(-EQ_MAX_DB, EQ_MAX_DB) as f64;
            let c = BiquadCoeffs::peaking(rate, EQ_FREQS[i], EQ_Q, g);
            self.active[i] = c != BiquadCoeffs::IDENTITY;
            self.bands[i].c = c;
            any |= self.active[i];
        }
        let pre = if preamp_db.is_finite() { preamp_db.clamp(-24.0, 24.0) } else { 0.0 };
        self.preamp = db_to_lin(pre);
        self.enabled = enabled && (any || pre.abs() > 1e-3);
    }

    pub fn is_bypassed(&self) -> bool {
        !self.enabled
    }

    pub fn reset(&mut self) {
        for b in &mut self.bands {
            b.z = [[0.0; 2]; 2];
        }
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let pre = self.preamp;
        for frame in buf.chunks_exact_mut(2) {
            for ch in 0..2 {
                let mut x = (frame[ch] * pre) as f64;
                for i in 0..10 {
                    if self.active[i] {
                        x = self.bands[i].tick(ch, x);
                    }
                }
                frame[ch] = x as f32;
            }
        }
    }
}

/// Linear ramp toward a target, advanced per frame.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub cur: f32,
    pub target: f32,
    step: f32,
}

impl Ramp {
    pub fn new(v: f32) -> Self {
        Self { cur: v, target: v, step: 0.0 }
    }
    /// Ramp to `target` over `frames` frames (0 = immediately).
    pub fn to(&mut self, target: f32, frames: u32) {
        self.target = target;
        if frames == 0 {
            self.cur = target;
            self.step = 0.0;
        } else {
            self.step = (target - self.cur).abs() / frames as f32;
        }
    }
    pub fn done(&self) -> bool {
        (self.cur - self.target).abs() < 1e-6
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.cur < self.target {
            self.cur = (self.cur + self.step).min(self.target);
        } else if self.cur > self.target {
            self.cur = (self.cur - self.step).max(self.target);
        }
        self.cur
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_curve_is_monotonic_and_bounded() {
        assert_eq!(volume_to_gain(0.0), 0.0);
        assert_eq!(volume_to_gain(1.0), 1.0);
        assert_eq!(volume_to_gain(2.0), 1.0);
        assert_eq!(volume_to_gain(f32::NAN), 0.0);
        let mut prev = -1.0;
        for i in 0..=100 {
            let g = volume_to_gain(i as f32 / 100.0);
            assert!(g >= prev);
            prev = g;
        }
        assert!((volume_to_gain(0.5) - 0.125).abs() < 1e-6);
    }

    #[test]
    fn normalization_clamps() {
        assert_eq!(normalization_db(false, -14.0, Some(-20.0)), 0.0);
        assert_eq!(normalization_db(true, -14.0, None), 0.0);
        assert_eq!(normalization_db(true, -14.0, Some(-20.0)), 6.0);
        assert_eq!(normalization_db(true, -14.0, Some(-40.0)), 12.0);
        assert_eq!(normalization_db(true, -14.0, Some(0.0)), -12.0);
    }

    #[test]
    fn peaking_gain_at_center_matches() {
        let rate = 48000.0;
        for &f in &EQ_FREQS {
            for g in [-12.0, -6.0, 3.0, 9.0, 12.0] {
                let c = BiquadCoeffs::peaking(rate, f, EQ_Q, g);
                let r = c.response_db(rate, f);
                assert!((r - g).abs() < 0.05, "f={f} g={g} r={r}");
                // Far away from the band the response is near flat.
                let far = c.response_db(rate, if f < 1000.0 { 20000.0 } else { 20.0 });
                assert!(far.abs() < 1.5, "far={far}");
            }
        }
    }

    #[test]
    fn zero_gain_is_identity() {
        assert_eq!(BiquadCoeffs::peaking(44100.0, 1000.0, EQ_Q, 0.0), BiquadCoeffs::IDENTITY);
        // Band above Nyquist is disabled.
        assert_eq!(BiquadCoeffs::peaking(22050.0, 16000.0, EQ_Q, 6.0), BiquadCoeffs::IDENTITY);
    }

    #[test]
    fn equalizer_bypass_and_boost() {
        let mut eq = Equalizer::new();
        eq.configure(48000, true, &[0.0; 10], 0.0);
        assert!(eq.is_bypassed());
        let mut gains = [0.0f32; 10];
        gains[5] = 12.0; // 1 kHz
        eq.configure(48000, true, &gains, 0.0);
        assert!(!eq.is_bypassed());
        // 1 kHz sine, stereo.
        let n = 48000;
        let mut buf: Vec<f32> = (0..n)
            .flat_map(|i| {
                let s = 0.1 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48000.0).sin();
                [s, s]
            })
            .collect();
        eq.process(&mut buf);
        let peak = buf[n..].iter().fold(0f32, |m, v| m.max(v.abs()));
        // +12 dB = x3.98 -> ~0.398
        assert!((peak - 0.398).abs() < 0.02, "peak={peak}");
    }

    #[test]
    fn preamp_applies() {
        let mut eq = Equalizer::new();
        eq.configure(48000, true, &[0.0; 10], -6.0);
        let mut buf = vec![0.5f32; 8];
        eq.process(&mut buf);
        assert!((buf[0] - 0.5 * db_to_lin(-6.0)).abs() < 1e-6);
    }

    #[test]
    fn limiter_is_bounded_and_transparent() {
        assert_eq!(soft_limit(0.5), 0.5);
        assert_eq!(soft_limit(-0.9), -0.9);
        for i in 0..2000 {
            let x = (i as f32 - 1000.0) / 100.0;
            let y = soft_limit(x);
            assert!(y.abs() <= 1.0, "{x} -> {y}");
        }
        assert!(soft_limit(5.0) > 0.99);
        assert!(soft_limit(1.5) > soft_limit(1.0));
    }

    #[test]
    fn equal_power_sums_to_unit_power() {
        for i in 0..=10 {
            let (o, n) = equal_power(i as f32 / 10.0);
            assert!((o * o + n * n - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn ramp_reaches_target() {
        let mut r = Ramp::new(0.0);
        r.to(1.0, 10);
        for _ in 0..10 {
            r.next();
        }
        assert!(r.done());
        r.to(0.0, 0);
        assert!(r.done());
    }
}
