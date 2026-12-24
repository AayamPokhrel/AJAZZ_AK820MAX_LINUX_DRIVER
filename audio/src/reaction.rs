//! Short-window analysis for fullscreen motion and layered keyboard reactivity.
//! Keyboard meters and their user-selected decay and frame rate stay independent
//! of display timing, while both share the same fast musical feature brain.
use crate::AUDIO_BANDS;
use realfft::{num_complex::Complex32, RealFftPlanner, RealToComplex};
use std::f32::consts::TAU;
use std::sync::Arc;

pub const CHROMA_BINS: usize = 12;
pub const WAVEFORM_LEN: usize = 128;
const NOVELTY_HISTORY: usize = 256;
const CHROMA_FFT_SIZE: usize = 4096;
const BPM_MIN: f32 = 70.0;
const BPM_MAX: f32 = 180.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Reaction {
    pub bands: [f32; AUDIO_BANDS],
    pub bass: f32,
    pub mids: f32,
    pub highs: f32,
    pub kick: f32,
    pub snap: f32,
    pub sparkle: f32,
}

/// Rich, causal, low-latency musical descriptors shared by keyboard visualizers
/// and fullscreen graphics. Every field stays bounded in well-defined ranges.
#[derive(Clone, Copy, Debug)]
pub struct MusicalFeatures {
    pub bands: [f32; AUDIO_BANDS],
    pub bass: f32,
    pub mids: f32,
    pub highs: f32,
    pub kick: f32,
    pub snap: f32,
    pub sparkle: f32,
    // Hierarchy layers: Tier 1 Beat (dominant), Tier 2 Guitar/Harmonic, Tier 3 Gated Vocal.
    pub beat: f32,
    pub guitar: f32,
    pub vocal: f32,
    // Exact one-shot transient triggers latched per `process_features` call
    // (eliminates brittle threshold-delta edge guessing across frame rates).
    pub kick_hit: bool,
    pub snap_hit: bool,
    pub sparkle_hit: bool,
    pub beat_hit: bool,
    pub guitar_hit: bool,
    // 6-band psychoacoustic stems (0..1)
    pub sub_bass: f32,
    pub low_mids: f32,
    pub presence: f32,
    pub air: f32,
    // Timbral & HPSS descriptors (0..1)
    pub centroid: f32,
    pub flatness: f32,
    pub tonality: f32,
    pub harmonic: f32,
    pub percussive: f32,
    pub flux: f32,
    pub rms: f32,
    pub crest: f32,
    // Harmonic chroma (C..B, normalized 0..1)
    pub chroma: [f32; CHROMA_BINS],
    pub dominant_pitch: f32, // 0..1 mapped continuously around the circle of fifths
    // Real-time tempo / phase-locked loop
    pub bpm: f32,
    pub beat_phase: f32,      // 0..1 sawtooth locked to beat
    pub beat_pulse: f32,      // 0..1 smooth impulse peaked on beat phase 0
    pub beat_confidence: f32, // 0..1 stability of tempo estimate
    pub bar_phase: f32,       // 0..1 4-beat phrase position
    // Zero-crossing-locked waveform & quadrature companion (-1..1)
    pub waveform: [f32; WAVEFORM_LEN],
    pub waveform_quad: [f32; WAVEFORM_LEN],
}

impl Default for MusicalFeatures {
    fn default() -> Self {
        Self {
            bands: [0.0; AUDIO_BANDS],
            bass: 0.0,
            mids: 0.0,
            highs: 0.0,
            kick: 0.0,
            snap: 0.0,
            sparkle: 0.0,
            beat: 0.0,
            guitar: 0.0,
            vocal: 0.0,
            kick_hit: false,
            snap_hit: false,
            sparkle_hit: false,
            beat_hit: false,
            guitar_hit: false,
            sub_bass: 0.0,
            low_mids: 0.0,
            presence: 0.0,
            air: 0.0,
            centroid: 0.35,
            flatness: 0.0,
            tonality: 0.0,
            harmonic: 0.0,
            percussive: 0.0,
            flux: 0.0,
            rms: 0.0,
            crest: 0.0,
            chroma: [0.0; CHROMA_BINS],
            dominant_pitch: 0.0,
            bpm: 120.0,
            beat_phase: 0.0,
            beat_pulse: 0.0,
            beat_confidence: 0.0,
            bar_phase: 0.0,
            waveform: [0.0; WAVEFORM_LEN],
            waveform_quad: [0.0; WAVEFORM_LEN],
        }
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl MusicalFeatures {
    pub fn reaction(&self) -> Reaction {
        Reaction {
            bands: self.bands,
            bass: self.bass,
            mids: self.mids,
            highs: self.highs,
            kick: self.kick,
            snap: self.snap,
            sparkle: self.sparkle,
        }
    }
}

/// Circle-of-fifths ordering index for semitone pitch classes C=0..B=11.
const FIFTHS_ANGLE: [f32; CHROMA_BINS] = [
    0.0 / 12.0,  // C
    7.0 / 12.0,  // C#
    2.0 / 12.0,  // D
    9.0 / 12.0,  // D#
    4.0 / 12.0,  // E
    11.0 / 12.0, // F
    6.0 / 12.0,  // F#
    1.0 / 12.0,  // G
    8.0 / 12.0,  // G#
    3.0 / 12.0,  // A
    10.0 / 12.0, // A#
    5.0 / 12.0,  // B
];

/// Compute timbral descriptors (centroid, flatness, tonality) from a power spectrum slice.
pub(crate) fn spectral_shape(power: &[f32], freqs: &[f32]) -> (f32, f32, f32) {
    let mut sum_p = 0.0f32;
    let mut sum_log_freq_p = 0.0f32;
    let mut sum_log_p = 0.0f32;
    let mut count = 0u32;
    let log_min = 40.0f32.ln();
    let log_span = 16000.0f32.ln() - log_min;

    for (&p, &hz) in power.iter().zip(freqs.iter()) {
        if hz < 40.0 || hz > 16000.0 {
            continue;
        }
        let mag = p.max(0.0);
        sum_p += mag;
        sum_log_freq_p += mag * ((hz.ln() - log_min) / log_span).clamp(0.0, 1.0);
        sum_log_p += (mag + 1e-12).ln();
        count += 1;
    }

    if count == 0 || sum_p < 1e-9 {
        return (0.35, 0.0, 0.0);
    }

    let centroid = (sum_log_freq_p / sum_p).clamp(0.0, 1.0);
    let arith = sum_p / count as f32;
    let geom = (sum_log_p / count as f32).exp();
    let flatness = (geom / arith.max(1e-12)).clamp(0.0, 1.0);
    let tonality = (1.0 - flatness.powf(0.45)).clamp(0.0, 1.0);
    (centroid, flatness, tonality)
}

/// Project a 12-bin chroma vector onto the circle of fifths to get a smooth pitch angle (0..1).
pub(crate) fn dominant_pitch_angle(chroma: &[f32; CHROMA_BINS]) -> (f32, f32) {
    let mut cx = 0.0f32;
    let mut sy = 0.0f32;
    let mut total = 0.0f32;
    for (i, &val) in chroma.iter().enumerate() {
        let a = FIFTHS_ANGLE[i] * TAU;
        cx += val * a.cos();
        sy += val * a.sin();
        total += val;
    }
    if total < 1e-5 {
        return (0.0, 0.0);
    }
    let angle = sy.atan2(cx).rem_euclid(TAU) / TAU;
    let strength = ((cx * cx + sy * sy).sqrt() / total).clamp(0.0, 1.0);
    (angle, strength)
}

/// Extract a zero-crossing-locked time-domain waveform and a delay-embedded quadrature
/// companion (for smooth XY Lissajous/phase-space visualization even on mono loopback audio).
pub(crate) fn extract_waveform(
    ring: &[f32],
    sample_rate: u32,
    out_wave: &mut [f32; WAVEFORM_LEN],
    out_quad: &mut [f32; WAVEFORM_LEN],
) {
    let len = ring.len();
    if len < 4 {
        out_wave.fill(0.0);
        out_quad.fill(0.0);
        return;
    }
    let step = ((sample_rate as usize / 8000).max(1)).min((len / WAVEFORM_LEN).max(1));
    let span = step * WAVEFORM_LEN;
    let delay_samples = (sample_rate as usize * 18 / 10000).max(step * 4);
    let search_window = (len.saturating_sub(span + delay_samples)).min(span / 2);

    let mut trigger_offset = len.saturating_sub(span);
    let max_start = len.saturating_sub(span);
    let min_start = max_start.saturating_sub(search_window);
    let mut best_slope = 0.0f32;
    let mut found = false;
    for idx in (min_start + 1..=max_start).rev() {
        let prev = ring[idx - 1];
        let curr = ring[idx];
        if prev <= -0.002 && curr >= 0.002 {
            let slope = curr - prev;
            if !found || slope > best_slope * 1.1 {
                trigger_offset = idx;
                best_slope = slope;
                found = true;
                if slope > 0.04 {
                    break;
                }
            }
        }
    }

    let mut peak = 0.0f32;
    for i in 0..WAVEFORM_LEN {
        let idx = (trigger_offset + i * step).min(len - 1);
        peak = peak.max(ring[idx].abs());
    }
    let scale = if peak > 0.006 {
        (1.0 / peak.max(0.08)).min(8.0)
    } else {
        1.0
    };

    for i in 0..WAVEFORM_LEN {
        let idx = (trigger_offset + i * step).min(len - 1);
        let qidx = idx.saturating_sub(delay_samples);
        let w = (ring[idx] * scale).clamp(-1.0, 1.0);
        let q = (ring[qidx] * scale).clamp(-1.0, 1.0);
        out_wave[i] = out_wave[i] * 0.25 + w * 0.75;
        out_quad[i] = out_quad[i] * 0.25 + q * 0.75;
    }
}

/// Simple transposed direct-form II biquad filter (zero heap allocations).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn lowpass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = TAU * (cutoff_hz / sample_rate.max(1.0)).clamp(0.0005, 0.45);
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - cos_w) * 0.5 / a0,
            b1: (1.0 - cos_w) / a0,
            b2: (1.0 - cos_w) * 0.5 / a0,
            a1: -2.0 * cos_w / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = TAU * (cutoff_hz / sample_rate.max(1.0)).clamp(0.0005, 0.45);
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + cos_w) * 0.5 / a0,
            b1: -(1.0 + cos_w) / a0,
            b2: (1.0 + cos_w) * 0.5 / a0,
            a1: -2.0 * cos_w / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn clear_state(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Time-domain 4th-order Butterworth band-pass (35–108 Hz) kick drum detector
/// with parallel 115–260 Hz low-mid rejection and full-mix RMS gating.
/// Immune to FFT bin-width smearing, separates true kick punches from basslines,
/// guitar chugs, and male vocals, and stays accurate across 44.1 / 48 / 96 kHz.
struct KickDetector {
    hp: Biquad,
    lp1: Biquad,
    lp2: Biquad,
    lm_hp: Biquad,
    lm_lp: Biquad,
    att_k: f32,
    rel_k: f32,
    slow_k: f32,
    lm_rel_k: f32,
    rms_slow_k: f32,
    fast_env: f32,
    slow_env: f32,
    lm_env: f32,
    rms_track: f32,
    peak_ref: f32,
    prev_log: f32,
    flux_mean: f32,
    flux_dev: f32,
    hold: f32,
    envelope: f32,
    sample_dt: f32,
    hop_env_peak: f32,
    hop_lm_peak: f32,
}

impl KickDetector {
    fn new(rate: u32) -> Self {
        let sr = rate.max(1) as f32;
        Self {
            hp: Biquad::highpass(sr, 35.0, std::f32::consts::FRAC_1_SQRT_2),
            lp1: Biquad::lowpass(sr, 108.0, std::f32::consts::FRAC_1_SQRT_2),
            lp2: Biquad::lowpass(sr, 108.0, std::f32::consts::FRAC_1_SQRT_2),
            lm_hp: Biquad::highpass(sr, 115.0, std::f32::consts::FRAC_1_SQRT_2),
            lm_lp: Biquad::lowpass(sr, 260.0, std::f32::consts::FRAC_1_SQRT_2),
            att_k: 1.0 - (-1.0 / (sr * 0.002)).exp(),
            rel_k: 1.0 - (-1.0 / (sr * 0.017)).exp(),
            slow_k: 1.0 - (-1.0 / (sr * 0.175)).exp(),
            lm_rel_k: 1.0 - (-1.0 / (sr * 0.045)).exp(),
            rms_slow_k: 1.0 - (-1.0 / (sr * 0.45)).exp(),
            fast_env: 0.0,
            slow_env: 0.0,
            lm_env: 0.0,
            rms_track: 0.0,
            peak_ref: 0.055,
            prev_log: 0.0,
            flux_mean: 0.0,
            flux_dev: 0.02,
            hold: 0.0,
            envelope: 0.0,
            sample_dt: 1.0 / sr,
            hop_env_peak: 0.0,
            hop_lm_peak: 0.0,
        }
    }

    fn reset(&mut self) {
        self.hp.clear_state();
        self.lp1.clear_state();
        self.lp2.clear_state();
        self.lm_hp.clear_state();
        self.lm_lp.clear_state();
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.lm_env = 0.0;
        self.rms_track = 0.0;
        self.peak_ref = 0.055;
        self.prev_log = 0.0;
        self.flux_mean = 0.0;
        self.flux_dev = 0.02;
        self.hold = 0.0;
        self.envelope = 0.0;
        self.hop_env_peak = 0.0;
        self.hop_lm_peak = 0.0;
    }

    fn soft_reset(&mut self) {
        self.hp.clear_state();
        self.lp1.clear_state();
        self.lp2.clear_state();
        self.lm_hp.clear_state();
        self.lm_lp.clear_state();
        self.hold = 0.0;
        self.hop_env_peak = self.fast_env;
        self.hop_lm_peak = self.lm_env;
        self.prev_log = self.log_norm(self.fast_env);
    }

    fn decay_silence(&mut self, dt: f32) {
        let d = (-dt / 0.09).exp();
        self.fast_env *= d;
        self.slow_env *= (-dt / 0.25).exp();
        self.lm_env *= (-dt / 0.14).exp();
        self.rms_track *= (-dt / 0.4).exp();
        self.envelope *= d;
        self.prev_log = self.log_norm(self.fast_env);
        self.hold = (self.hold - dt).max(0.0);
        self.hop_env_peak *= d;
        self.hop_lm_peak *= d;
    }

    fn tick_idle(&mut self, dt: f32) {
        self.envelope *= (-dt / 0.088).exp();
        self.hold = (self.hold - dt).max(0.0);
    }

    #[inline]
    fn log_norm(&self, env: f32) -> f32 {
        let norm = (env / self.peak_ref.max(0.032)).clamp(0.0, 2.0);
        (1.0 + 18.0 * norm).ln() / 19.0f32.ln()
    }

    /// Feed every raw PCM sample once to maintain exact sample-accurate low-end envelope.
    #[inline]
    fn feed_sample(&mut self, x: f32) {
        let y = self.lp2.process(self.lp1.process(self.hp.process(x)));
        let mag = y.abs();
        let k = if mag > self.fast_env { self.att_k } else { self.rel_k };
        self.fast_env += (mag - self.fast_env) * k;
        self.slow_env += (self.fast_env - self.slow_env) * self.slow_k;

        let lm = self.lm_lp.process(self.lm_hp.process(x)).abs();
        let klm = if lm > self.lm_env { self.att_k } else { self.lm_rel_k };
        self.lm_env += (lm - self.lm_env) * klm;

        let ax = x.abs();
        let krms = if ax > self.rms_track { self.slow_k } else { self.rms_slow_k };
        self.rms_track += (ax - self.rms_track) * krms;

        if self.fast_env > self.peak_ref {
            self.peak_ref = self.fast_env;
        } else {
            self.peak_ref = (self.peak_ref * (1.0 - self.sample_dt * 0.42)).max(0.032);
        }
        if self.fast_env > self.hop_env_peak {
            self.hop_env_peak = self.fast_env;
        }
        if self.lm_env > self.hop_lm_peak {
            self.hop_lm_peak = self.lm_env;
        }
    }

    /// Evaluate once per analysis hop (~5ms). Uses closed-loop tempo phase locking
    /// and low-mid/full-mix rejection. Returns `(envelope, novelty, hit)`.
    fn step_hop(
        &mut self,
        dt: f32,
        warming_up: bool,
        beat_phase: f32,
        beat_conf: f32,
    ) -> (f32, f32, bool) {
        let env = self.hop_env_peak.max(self.fast_env);
        let lm = self.hop_lm_peak.max(self.lm_env);
        self.hop_env_peak = self.fast_env;
        self.hop_lm_peak = self.lm_env;

        let log_fast = self.log_norm(env);
        let log_slow = self.log_norm(self.slow_env);
        let rise = (log_fast - self.prev_log).max(0.0);
        let above_slow = (log_fast - log_slow).max(0.0);
        // Emphasize true transients rising meaningfully out of the low-end baseline.
        let novelty = rise + 0.5 * above_slow * rise.min(0.4) * 2.5;
        self.prev_log = log_fast;

        let weight = 1.0 - (-dt / 0.55).exp();
        let base_thresh = 0.058 + self.flux_mean + 2.15 * self.flux_dev;
        // Phase-guided adaptive gate once tempo lock is established:
        // easier inside the expected beat pocket, stricter against off-beat clutter.
        let dist = beat_phase.min(1.0 - beat_phase);
        let phase_scale = if beat_conf > 0.36 {
            if dist < 0.16 {
                0.78
            } else if (dist - 0.5).abs() < 0.11 {
                1.04
            } else {
                1.42
            }
        } else {
            1.0
        };
        let thresh = base_thresh * phase_scale;

        // Clamp outliers so a massive drop doesn't temporarily blind the next kick.
        let clamped_nov = novelty.min(self.flux_mean + 4.0 * self.flux_dev + 0.15);
        self.flux_dev += ((clamped_nov - self.flux_mean).abs() - self.flux_dev) * weight;
        self.flux_mean += (clamped_nov - self.flux_mean) * weight;

        self.hold = (self.hold - dt).max(0.0);
        self.envelope *= (-dt / 0.088).exp();

        // Discriminate true sub-108Hz kick punch from guitar chugs, vocals, and ambient bleed.
        let sub_dom = env / (env + lm * 0.52 + 1e-4);
        let mix_prom = env > (self.rms_track * 0.16).max(0.0075);

        let mut hit = false;
        let enough_signal = mix_prom && sub_dom >= 0.28 && log_fast > 0.22;
        if !warming_up && self.hold == 0.0 && enough_signal && novelty > thresh && above_slow > 0.045
        {
            let strength = ((novelty - thresh) * 3.0 + log_fast * 0.45).clamp(0.0, 1.0);
            let mix_scale = (env / (self.rms_track.max(0.024) * 0.72)).clamp(0.58, 1.15);
            self.envelope = ((0.56 + 0.44 * strength) * mix_scale).clamp(0.0, 1.0);
            // 180ms refractory period (~333 BPM max) eliminates 808 tail double-triggers.
            self.hold = 0.180;
            hit = true;
        }
        (self.envelope, novelty, hit)
    }
}

/// Causal autocorrelation + Phase-Locked Loop tempo tracker fed strictly by
/// rhythmic kick/snare novelty (never cluttered by hi-hats or vocal vibrato).
pub(crate) struct TempoPll {
    novelty: [f32; NOVELTY_HISTORY],
    nov_idx: usize,
    nov_accum: f32,
    nov_timer: f32,
    eval_timer: f32,
    nov_rate: f32,
    pub bpm: f32,
    target_bpm: f32,
    pub confidence: f32,
    pub phase: f32,
    pub bar_phase: f32,
    beat_counter: u32,
    silence_secs: f32,
}

impl Default for TempoPll {
    fn default() -> Self {
        Self {
            novelty: [0.0; NOVELTY_HISTORY],
            nov_idx: 0,
            nov_accum: 0.0,
            nov_timer: 0.0,
            eval_timer: 0.0,
            nov_rate: 50.0,
            bpm: 120.0,
            target_bpm: 120.0,
            confidence: 0.0,
            phase: 0.0,
            bar_phase: 0.0,
            beat_counter: 0,
            silence_secs: 0.0,
        }
    }
}

impl TempoPll {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(
        &mut self,
        rhythmic_novelty: f32,
        kick_hit: bool,
        kick_env: f32,
        dt: f32,
    ) -> (f32, f32, f32, f32, f32) {
        let dt = dt.clamp(0.0005, 0.1);
        if rhythmic_novelty < 0.01 && kick_env < 0.01 {
            self.silence_secs = (self.silence_secs + dt).min(10.0);
        } else {
            self.silence_secs = 0.0;
        }

        self.nov_accum = self.nov_accum.max(rhythmic_novelty);
        self.nov_timer += dt;
        let nov_step = 1.0 / self.nov_rate;
        while self.nov_timer >= nov_step {
            self.nov_timer -= nov_step;
            self.novelty[self.nov_idx] = self.nov_accum;
            self.nov_idx = (self.nov_idx + 1) % NOVELTY_HISTORY;
            self.nov_accum *= 0.25;
        }

        self.eval_timer += dt;
        if self.eval_timer >= 0.12 {
            self.eval_timer = 0.0;
            self.estimate_tempo();
        }

        let bpm_rate = 1.0 - (-dt * 1.8).exp();
        self.bpm += (self.target_bpm - self.bpm) * bpm_rate;

        self.phase += dt * (self.bpm / 60.0);

        // Lock oscillator phase cleanly onto every confirmed kick beat.
        if kick_hit {
            let frac = self.phase.fract();
            let err = if frac > 0.5 { frac - 1.0 } else { frac };
            // Stronger snap while acquiring lock, gentler once confidently tracking.
            let gain = 0.22 + 0.34 * (1.0 - self.confidence);
            self.phase -= err * gain;
            self.bpm = (self.bpm - err * 2.2).clamp(BPM_MIN, BPM_MAX);
        }

        if self.phase >= 1.0 {
            let wraps = self.phase.floor() as u32;
            self.phase = self.phase.fract();
            self.beat_counter = (self.beat_counter + wraps) % 4;
        } else if self.phase < 0.0 {
            self.phase = self.phase.rem_euclid(1.0);
        }
        self.bar_phase = ((self.beat_counter as f32) + self.phase) * 0.25;

        let active_scale = (1.0 - (self.silence_secs - 0.35).max(0.0) * 1.5).clamp(0.0, 1.0);
        let dist = self.phase.min(1.0 - self.phase);
        let pulse = (-dist * dist * 34.0).exp()
            * (0.75 * self.confidence * active_scale + kick_env * 0.85).min(1.0);
        (self.bpm, self.phase, pulse, self.confidence * active_scale, self.bar_phase)
    }

    fn estimate_tempo(&mut self) {
        let mut energy = 0.0f32;
        for &v in &self.novelty {
            energy += v * v;
        }
        if energy < 0.04 {
            self.confidence *= 0.82;
            return;
        }

        let min_lag = (self.nov_rate * 60.0 / BPM_MAX).floor() as usize;
        let max_lag = (self.nov_rate * 60.0 / BPM_MIN).ceil() as usize;
        let mut best_score = 0.0f32;
        let mut best_lag = self.nov_rate * 0.5;
        let mut sum_scores = 0.0f32;
        let mut lag_count = 0.0f32;

        for lag in min_lag..=max_lag.min(NOVELTY_HISTORY / 2) {
            let mut corr = 0.0f32;
            let samples = NOVELTY_HISTORY - lag;
            for i in 0..samples {
                let a = self.novelty[(self.nov_idx + NOVELTY_HISTORY - 1 - i) % NOVELTY_HISTORY];
                let b =
                    self.novelty[(self.nov_idx + NOVELTY_HISTORY - 1 - i - lag) % NOVELTY_HISTORY];
                corr += a * b;
            }
            if lag * 2 < NOVELTY_HISTORY - 8 {
                let samples2 = NOVELTY_HISTORY - lag * 2;
                let mut corr2 = 0.0f32;
                for i in (0..samples2).step_by(2) {
                    let a =
                        self.novelty[(self.nov_idx + NOVELTY_HISTORY - 1 - i) % NOVELTY_HISTORY];
                    let b = self.novelty
                        [(self.nov_idx + NOVELTY_HISTORY - 1 - i - lag * 2) % NOVELTY_HISTORY];
                    corr2 += a * b;
                }
                corr = corr / samples as f32 + 0.4 * corr2 / (samples2 / 2).max(1) as f32;
            } else {
                corr /= samples as f32;
            }
            let bpm = self.nov_rate * 60.0 / lag as f32;
            let prior = (-((bpm / 122.0).ln() / 0.42).powi(2)).exp();
            let score = corr * (0.72 + 0.28 * prior);
            sum_scores += score;
            lag_count += 1.0;
            if score > best_score {
                best_score = score;
                best_lag = lag as f32;
            }
        }

        let avg = (sum_scores / lag_count.max(1.0)).max(1e-6);
        let peakiness = ((best_score / avg - 1.15) / 1.5).clamp(0.0, 1.0);
        self.confidence += (peakiness - self.confidence) * 0.35;
        if peakiness > 0.16 {
            let candidate = (self.nov_rate * 60.0 / best_lag).clamp(BPM_MIN, BPM_MAX);
            let ratio = candidate / self.target_bpm;
            if (0.85..=1.18).contains(&ratio) || peakiness > 0.55 {
                self.target_bpm = candidate;
            }
        }
    }
}

#[derive(Default)]
struct Attack {
    previous: [f32; 4],
    mean: f32,
    deviation: f32,
    hold: f32,
    envelope: f32,
    last_hit: bool,
}

impl Attack {
    // Compare each frequency range to its own recent change in loudness.
    // A busy hi-hat must not mask a softer kick or snare on the next subdivision.
    #[cfg(test)]
    fn process(&mut self, bands: &[f32], dt: f32, spacing: f32, release: f32) -> f32 {
        self.process_with_hit(bands, dt, spacing, release, 1.6, 0.055, 0.15, false)
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn process_with_hit(
        &mut self,
        bands: &[f32],
        dt: f32,
        spacing: f32,
        release: f32,
        sigma: f32,
        base_thresh: f32,
        min_level: f32,
        warming_up: bool,
    ) -> f32 {
        let mut sum = 0.0f32;
        let mut level = 0.0f32;
        for (previous, &current) in self.previous.iter_mut().zip(bands) {
            sum += (current - *previous).max(0.0).powi(2);
            level = level.max(current);
            *previous = current;
        }
        let rise = sum.sqrt() / (bands.len().max(1) as f32).sqrt();
        let threshold = base_thresh + self.mean + sigma * self.deviation;
        let weight = 1.0 - (-dt / 0.38).exp();
        let clamped_rise = rise.min(self.mean + 4.0 * self.deviation + 0.15);
        self.deviation += ((clamped_rise - self.mean).abs() - self.deviation) * weight;
        self.mean += (clamped_rise - self.mean) * weight;
        self.hold = (self.hold - dt).max(0.0);
        self.envelope *= (-dt / release).exp();
        self.last_hit = false;
        if !warming_up && self.hold == 0.0 && rise > threshold && level > min_level {
            self.envelope = (0.42 + 1.85 * (rise - threshold) + 0.48 * level).min(1.0);
            self.hold = spacing;
            self.last_hit = true;
        }
        self.envelope
    }

    fn process_superflux(
        &mut self,
        bands: &[f32],
        prev_max: &[f32],
        dt: f32,
        spacing: f32,
        release: f32,
        sigma: f32,
        base_thresh: f32,
        min_level: f32,
        warming_up: bool,
    ) -> (f32, f32, bool) {
        let mut sum = 0.0f32;
        let mut level = 0.0f32;
        for (i, &current) in bands.iter().enumerate() {
            let ref_prev = prev_max.get(i).copied().unwrap_or(self.previous[i.min(3)]);
            sum += (current - ref_prev).max(0.0).powi(2);
            level = level.max(current);
            if i < self.previous.len() {
                self.previous[i] = current;
            }
        }
        let rise = sum.sqrt() / (bands.len().max(1) as f32).sqrt();
        let threshold = base_thresh + self.mean + sigma * self.deviation;
        let weight = 1.0 - (-dt / 0.42).exp();
        let clamped_rise = rise.min(self.mean + 4.0 * self.deviation + 0.14);
        self.deviation += ((clamped_rise - self.mean).abs() - self.deviation) * weight;
        self.mean += (clamped_rise - self.mean) * weight;
        self.hold = (self.hold - dt).max(0.0);
        self.envelope *= (-dt / release).exp();
        self.last_hit = false;
        if !warming_up && self.hold == 0.0 && rise > threshold && level > min_level {
            self.envelope = (0.48 + 1.9 * (rise - threshold) + 0.42 * level).min(1.0);
            self.hold = spacing;
            self.last_hit = true;
        }
        (self.envelope, rise, self.last_hit)
    }

    fn decay_silence(&mut self, dt: f32, release: f32) {
        let d = (-dt / release).exp();
        self.envelope *= d;
        for p in &mut self.previous {
            *p *= d;
        }
        self.hold = (self.hold - dt).max(0.0);
        self.last_hit = false;
    }
}

pub struct ReactionAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    samples: Vec<f32>,
    work: Vec<f32>,
    spectrum: Vec<Complex32>,
    scratch: Vec<Complex32>,
    bins: Vec<usize>,
    bin_freqs: Vec<f32>,
    power_buf: Vec<f32>,
    filled: usize,
    hop: usize,
    dt: f32,
    rate: u32,
    gain: f32,
    gate: f32,
    peaks: [f32; AUDIO_BANDS],
    ceiling: f32,
    kick_det: KickDetector,
    attacks: [Attack; 2], // [snap, sparkle]
    guitar_att: Attack,
    prev_log_raw: [f32; AUDIO_BANDS],
    prev_max_log: [f32; AUDIO_BANDS],
    harm_ema: [f32; AUDIO_BANDS],
    vocal_conf: f32,
    vocal_env: f32,
    guitar_env: f32,
    beat_env: f32,
    warmup_hops: u8,
    long_ring: Vec<f32>,
    chroma_fft: Arc<dyn RealToComplex<f32>>,
    chroma_win: Vec<f32>,
    chroma_work: Vec<f32>,
    chroma_spec: Vec<Complex32>,
    chroma_scratch: Vec<Complex32>,
    chroma_map: Vec<(usize, u8, f32)>,
    chroma_timer: f32,
    chroma_smooth: [f32; CHROMA_BINS],
    tempo: TempoPll,
    rms_smooth: f32,
    output: Reaction,
    features: MusicalFeatures,
}

impl ReactionAnalyzer {
    pub fn new(rate: u32, sensitivity: f32, noise_gate: f32) -> Self {
        let rate = rate.max(1);
        let n = ((rate / 64).clamp(256, 4096) as usize).next_power_of_two();
        let hop = n / 4;
        let mut planner = RealFftPlanner::new();
        let fft = planner.plan_fft_forward(n);
        let edges = [
            70., 115., 165., 250., 375., 550., 800., 1200., 1800., 2700., 4000., 5500., 7500.,
            10000., 13500.,
        ];
        let bins = (0..=n / 2)
            .map(|k| {
                let hz = k as f32 * rate as f32 / n as f32;
                edges.partition_point(|&edge| edge <= hz)
            })
            .collect();
        let bin_freqs = (0..=n / 2).map(|k| k as f32 * rate as f32 / n as f32).collect();
        let window = (0..n)
            .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin().powi(2) * 4. / n as f32)
            .collect();

        let chroma_fft = planner.plan_fft_forward(CHROMA_FFT_SIZE);
        let chroma_win = (0..CHROMA_FFT_SIZE)
            .map(|i| {
                0.5 * (1.0 - (TAU * i as f32 / (CHROMA_FFT_SIZE as f32 - 1.0)).cos())
                    / (CHROMA_FFT_SIZE as f32 * 0.5)
            })
            .collect();
        let mut chroma_map = Vec::new();
        let df = rate as f32 / CHROMA_FFT_SIZE as f32;
        for k in 1..=CHROMA_FFT_SIZE / 2 {
            let hz = k as f32 * df;
            if !(110.0..=2100.0).contains(&hz) {
                continue;
            }
            let midi = 69.0 + 12.0 * (hz / 440.0).log2();
            let nearest = midi.round();
            let dist = (midi - nearest).abs();
            if dist < 0.45 {
                let pc = (nearest as i32).rem_euclid(12) as u8;
                let weight =
                    (1.0 - dist / 0.45) * (1.0 - ((hz / 440.0).log2() * 0.25).abs()).max(0.35);
                chroma_map.push((k, pc, weight));
            }
        }

        let chroma_spec = chroma_fft.make_output_vec();
        let chroma_scratch = chroma_fft.make_scratch_vec();

        Self {
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            samples: vec![0.; n],
            work: vec![0.; n],
            bins,
            bin_freqs,
            power_buf: vec![0.; n / 2 + 1],
            filled: n - hop,
            hop,
            dt: hop as f32 / rate as f32,
            rate,
            gain: sensitivity.clamp(0.1, 5.).sqrt(),
            gate: noise_gate.clamp(0., 0.4),
            peaks: [0.; AUDIO_BANDS],
            ceiling: 0.,
            kick_det: KickDetector::new(rate),
            attacks: Default::default(),
            guitar_att: Attack::default(),
            prev_log_raw: [0.; AUDIO_BANDS],
            prev_max_log: [0.; AUDIO_BANDS],
            harm_ema: [0.; AUDIO_BANDS],
            vocal_conf: 0.0,
            vocal_env: 0.0,
            guitar_env: 0.0,
            beat_env: 0.0,
            warmup_hops: 0,
            long_ring: vec![0.; CHROMA_FFT_SIZE],
            chroma_fft,
            chroma_win,
            chroma_work: vec![0.; CHROMA_FFT_SIZE],
            chroma_spec,
            chroma_scratch,
            chroma_map,
            chroma_timer: 0.0,
            chroma_smooth: [0.; CHROMA_BINS],
            tempo: TempoPll::default(),
            rms_smooth: 0.0,
            output: Reaction::default(),
            features: MusicalFeatures::default(),
        }
    }

    pub fn set_params(&mut self, sensitivity: f32, noise_gate: f32) {
        self.gain = sensitivity.clamp(0.1, 5.).sqrt();
        self.gate = noise_gate.clamp(0., 0.4);
    }

    /// Full hard reset (used only when switching audio sources completely).
    pub fn reset(&mut self) {
        self.peaks.fill(0.);
        self.ceiling = 0.;
        self.samples.fill(0.);
        self.filled = self.samples.len() - self.hop;
        self.kick_det.reset();
        self.attacks = Default::default();
        self.guitar_att = Attack::default();
        self.prev_log_raw.fill(0.);
        self.prev_max_log.fill(0.);
        self.harm_ema.fill(0.);
        self.vocal_conf = 0.0;
        self.vocal_env = 0.0;
        self.guitar_env = 0.0;
        self.beat_env = 0.0;
        self.warmup_hops = 0;
        self.long_ring.fill(0.);
        self.chroma_smooth.fill(0.);
        self.chroma_timer = 0.0;
        self.tempo.reset();
        self.rms_smooth = 0.0;
        self.output = Reaction::default();
        self.features = MusicalFeatures::default();
    }

    /// Recover gracefully from a dropped-sample stall without exploding AGC or firing
    /// fake startup beats on the first resumed audio packet.
    pub fn soft_reset(&mut self) {
        self.filled = self.samples.len() - self.hop;
        self.kick_det.soft_reset();
        self.warmup_hops = 4;
        self.features.kick_hit = false;
        self.features.snap_hit = false;
        self.features.sparkle_hit = false;
        self.features.beat_hit = false;
        self.features.guitar_hit = false;
    }

    /// Advance envelopes & tempo clock cleanly during brief inter-packet gaps on
    /// active audio streams (e.g. WASAPI/Bluetooth frame jitter) so display motion
    /// never freezes waiting for the next hardware buffer.
    pub fn advance_clock(&mut self, dt: f32) -> MusicalFeatures {
        let dt = dt.clamp(0.001, 0.05);
        self.kick_det.tick_idle(dt);
        self.attacks[0].envelope *= (-dt / 0.078).exp();
        self.attacks[1].envelope *= (-dt / 0.045).exp();
        self.guitar_att.envelope *= (-dt / 0.095).exp();
        let d_fast = (-dt / 0.095).exp();
        let d_mid = (-dt / 0.125).exp();
        for (i, b) in self.output.bands.iter_mut().enumerate() {
            *b *= if i < 4 {
                d_fast
            } else if i < 9 {
                d_mid
            } else {
                (-dt / 0.058).exp()
            };
        }
        self.output.bass *= d_fast;
        self.output.mids *= d_mid;
        self.output.highs *= (-dt / 0.058).exp();
        self.output.kick = self.kick_det.envelope;
        self.output.snap = self.attacks[0].envelope;
        self.output.sparkle = self.attacks[1].envelope;
        self.beat_env *= (-dt / 0.095).exp();
        self.guitar_env *= d_mid;
        self.vocal_env *= (-dt / 0.14).exp();
        self.vocal_conf *= (-dt / 0.30).exp();

        let (bpm, phase, pulse, conf, bar) = self.tempo.update(0.0, false, self.output.kick, dt);
        self.features.bands = self.output.bands;
        self.features.bass = self.output.bass;
        self.features.mids = self.output.mids;
        self.features.highs = self.output.highs;
        self.features.kick = self.output.kick;
        self.features.snap = self.output.snap;
        self.features.sparkle = self.output.sparkle;
        self.features.beat = (self.beat_env + 0.18 * pulse * conf * (self.beat_env * 2.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        self.features.guitar = self.guitar_env;
        self.features.vocal = self.vocal_env * smoothstep(0.34, 0.64, self.vocal_conf);
        self.features.kick_hit = false;
        self.features.snap_hit = false;
        self.features.sparkle_hit = false;
        self.features.beat_hit = false;
        self.features.guitar_hit = false;
        self.features.bpm = bpm;
        self.features.beat_phase = phase;
        self.features.beat_pulse = pulse;
        self.features.beat_confidence = conf;
        self.features.bar_phase = bar;
        self.features
    }

    /// Decay envelopes smoothly when playback pauses or callbacks temporarily pause.
    pub fn decay_silence(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.1);
        self.kick_det.decay_silence(dt);
        self.attacks[0].decay_silence(dt, 0.076);
        self.attacks[1].decay_silence(dt, 0.043);
        self.guitar_att.decay_silence(dt, 0.095);
        let d_fast = (-dt / 0.09).exp();
        let d_mid = (-dt / 0.12).exp();
        for (i, b) in self.output.bands.iter_mut().enumerate() {
            *b *= if i < 4 { d_fast } else if i < 9 { d_mid } else { (-dt / 0.058).exp() };
        }
        self.output.bass *= d_fast;
        self.output.mids *= d_mid;
        self.output.highs *= (-dt / 0.058).exp();
        self.output.kick = self.kick_det.envelope;
        self.output.snap = self.attacks[0].envelope;
        self.output.sparkle = self.attacks[1].envelope;
        self.beat_env *= d_fast;
        self.guitar_env *= d_mid;
        self.vocal_env *= d_mid;
        self.vocal_conf *= (-dt / 0.22).exp();
        self.rms_smooth *= d_mid;
        self.features.bands = self.output.bands;
        self.features.bass = self.output.bass;
        self.features.mids = self.output.mids;
        self.features.highs = self.output.highs;
        self.features.kick = self.output.kick;
        self.features.snap = self.output.snap;
        self.features.sparkle = self.output.sparkle;
        self.features.beat = self.beat_env;
        self.features.guitar = self.guitar_env;
        self.features.vocal = self.vocal_env * smoothstep(0.34, 0.64, self.vocal_conf);
        self.features.kick_hit = false;
        self.features.snap_hit = false;
        self.features.sparkle_hit = false;
        self.features.beat_hit = false;
        self.features.guitar_hit = false;
        self.features.flux *= d_fast;
        self.features.percussive *= d_fast;
        self.features.harmonic *= d_mid;
        self.features.rms *= d_mid;
        let (bpm, phase, pulse, conf, bar) = self.tempo.update(0.0, false, self.output.kick, dt);
        self.features.bpm = bpm;
        self.features.beat_phase = phase;
        self.features.beat_pulse = pulse;
        self.features.beat_confidence = conf;
        self.features.bar_phase = bar;
        for w in &mut self.features.waveform {
            *w *= d_fast;
        }
        for q in &mut self.features.waveform_quad {
            *q *= d_fast;
        }
    }

    /// Consume each sample once. Keep the strongest transient between display
    /// refreshes so that a short accent survives a slower monitor.
    pub fn process(&mut self, pcm: &[f32]) -> Reaction {
        self.process_features(pcm).reaction()
    }

    /// Consume each sample once and return the full musical feature snapshot.
    pub fn process_features(&mut self, mut pcm: &[f32]) -> MusicalFeatures {
        let mut accents = [0_f32; 5]; // kick, snap, sparkle, beat, guitar
        let mut hits = [false; 5];
        let mut peak_flux = 0.0f32;
        while !pcm.is_empty() {
            let count = pcm.len().min(self.samples.len() - self.filled);
            let slice = &pcm[..count];
            for &s in slice {
                self.kick_det.feed_sample(s);
            }
            self.samples[self.filled..self.filled + count].copy_from_slice(slice);
            let ring_len = self.long_ring.len();
            if count >= ring_len {
                self.long_ring.copy_from_slice(&slice[count - ring_len..]);
            } else {
                self.long_ring.copy_within(count.., 0);
                self.long_ring[ring_len - count..].copy_from_slice(slice);
            }
            self.filled += count;
            pcm = &pcm[count..];
            if self.filled == self.samples.len() {
                let (kh, sh, ph, bh, gh) = self.analyze();
                accents[0] = accents[0].max(self.output.kick);
                accents[1] = accents[1].max(self.output.snap);
                accents[2] = accents[2].max(self.output.sparkle);
                accents[3] = accents[3].max(self.features.beat);
                accents[4] = accents[4].max(self.features.guitar);
                hits[0] |= kh;
                hits[1] |= sh;
                hits[2] |= ph;
                hits[3] |= bh;
                hits[4] |= gh;
                peak_flux = peak_flux.max(self.features.flux);
                self.samples.copy_within(self.hop.., 0);
                self.filled -= self.hop;
            }
        }
        extract_waveform(
            &self.long_ring,
            self.rate,
            &mut self.features.waveform,
            &mut self.features.waveform_quad,
        );
        self.features.kick = self.output.kick.max(accents[0]);
        self.features.snap = self.output.snap.max(accents[1]);
        self.features.sparkle = self.output.sparkle.max(accents[2]);
        self.features.beat = self.features.beat.max(accents[3]);
        self.features.guitar = self.features.guitar.max(accents[4]);
        self.features.kick_hit = hits[0];
        self.features.snap_hit = hits[1];
        self.features.sparkle_hit = hits[2];
        self.features.beat_hit = hits[3];
        self.features.guitar_hit = hits[4];
        self.features.flux = self.features.flux.max(peak_flux);
        self.features
    }

    fn update_chroma(&mut self, dt: f32) {
        self.chroma_timer += dt;
        if self.chroma_timer < 0.04 {
            return;
        }
        self.chroma_timer = 0.0;
        for ((y, x), w) in self
            .chroma_work
            .iter_mut()
            .zip(&self.long_ring)
            .zip(&self.chroma_win)
        {
            *y = x * w;
        }
        if self
            .chroma_fft
            .process_with_scratch(&mut self.chroma_work, &mut self.chroma_spec, &mut self.chroma_scratch)
            .is_err()
        {
            return;
        }
        let mut bins = [0.0f32; CHROMA_BINS];
        for &(k, pc, weight) in &self.chroma_map {
            let mag = self.chroma_spec[k].norm_sqr().sqrt();
            bins[pc as usize] += (1.0 + mag * 18.0).ln() * weight;
        }
        let max_v = bins.iter().copied().fold(0.0f32, f32::max);
        let decay = (-dt * 4.5).exp();
        if max_v > 0.02 {
            for i in 0..CHROMA_BINS {
                let norm = (bins[i] / max_v).clamp(0.0, 1.0);
                let target = if norm > 0.35 { norm } else { norm * 0.3 };
                self.chroma_smooth[i] = target.max(self.chroma_smooth[i] * decay);
            }
        } else {
            for v in &mut self.chroma_smooth {
                *v *= decay;
            }
        }
        self.features.chroma = self.chroma_smooth;
        let (angle, strength) = dominant_pitch_angle(&self.chroma_smooth);
        if strength > 0.08 {
            let diff = (angle - self.features.dominant_pitch + 1.5).rem_euclid(1.0) - 0.5;
            self.features.dominant_pitch =
                (self.features.dominant_pitch + diff * 0.35).rem_euclid(1.0);
        }
    }

    fn analyze(&mut self) -> (bool, bool, bool, bool, bool) {
        let warming = self.warmup_hops > 0;
        if self.warmup_hops > 0 {
            self.warmup_hops -= 1;
        }

        let mut sum_sq = 0.0f32;
        let mut peak_abs = 0.0f32;
        for ((y, x), w) in self.work.iter_mut().zip(&self.samples).zip(&self.window) {
            sum_sq += x * x;
            peak_abs = peak_abs.max(x.abs());
            *y = x * w;
        }
        let rms = (sum_sq / self.samples.len().max(1) as f32).sqrt();
        let dt = self.dt;
        let rms_alpha = 1.0 - (-dt * (if rms > self.rms_smooth { 24.0 } else { 7.0 })).exp();
        self.rms_smooth += (rms - self.rms_smooth) * rms_alpha;

        self.fft
            .process_with_scratch(&mut self.work, &mut self.spectrum, &mut self.scratch)
            .unwrap();
        let mut raw = [0_f32; AUDIO_BANDS];
        // Also measure exact psychoacoustic stem powers independent of sample rate.
        let mut p_sub = 0.0f32;
        let mut p_g_low = 0.0f32;
        let mut p_g_warm = 0.0f32;
        let mut p_g_pres = 0.0f32;
        let mut p_g_bite = 0.0f32;
        let mut p_v_body = 0.0f32;
        let mut p_v_formant = 0.0f32;
        let mut p_air = 0.0f32;
        let mut v_bin_peak = 0.0f32;
        let mut v_bin_sum = 0.0f32;
        let mut v_bin_count = 0u32;

        for (i, (bin, &band)) in self.spectrum.iter().zip(&self.bins).enumerate() {
            let p = bin.norm_sqr();
            self.power_buf[i] = p;
            if i == 0 {
                continue;
            }
            raw[band] += p;
            let hz = self.bin_freqs[i];
            if (35.0..125.0).contains(&hz) {
                p_sub += p;
            }
            if (115.0..250.0).contains(&hz) {
                p_g_low += p;
            }
            if (130.0..480.0).contains(&hz) {
                p_g_warm += p;
            }
            if (480.0..2200.0).contains(&hz) {
                p_g_pres += p;
            }
            if (2200.0..4600.0).contains(&hz) {
                p_g_bite += p;
            }
            if (280.0..720.0).contains(&hz) {
                p_v_body += p;
            }
            if (720.0..2850.0).contains(&hz) {
                p_v_formant += p;
                v_bin_peak = v_bin_peak.max(p);
                v_bin_sum += p;
                v_bin_count += 1;
            }
            if (4800.0..13500.0).contains(&hz) {
                p_air += p;
            }
        }
        self.ceiling *= (-dt * 1.1).exp();
        for v in &mut raw {
            *v = v.sqrt();
            self.ceiling = self.ceiling.max(*v);
        }
        let mut instant = [0_f32; AUDIO_BANDS];
        let mut log_raw = [0_f32; AUDIO_BANDS];
        let ref_ceiling = self.ceiling.max(0.012);
        let floor = (self.ceiling * (0.022 + self.gate * 0.36)).max(0.0005);
        for i in 0..AUDIO_BANDS {
            self.peaks[i] = raw[i].max(self.peaks[i] * (-dt * 1.8).exp());
            // Keep realistic dynamic headroom so -16dB background bleed never saturates meters to 1.0.
            let scale = (self.peaks[i] * 0.55 + self.ceiling * 0.45)
                .max(self.ceiling * 0.28)
                .max(0.004);
            let norm = ((raw[i] - floor) / scale * self.gain).clamp(0., 1.);
            instant[i] = norm.powf(1.14);
            // Unclipped log-compressed magnitude independent of user sensitivity:
            // prevents loud mastered mixes from flattening onset flux to 0.
            let ratio = ((raw[i] - floor * 0.6).max(0.0) / ref_ceiling).clamp(0.0, 2.0);
            log_raw[i] = (1.0 + 28.0 * ratio).ln() / 29.0f32.ln();

            let band = &mut self.output.bands[i];
            let release = if i < 4 {
                0.098
            } else if i < 9 {
                0.124
            } else {
                0.058
            };
            *band = instant[i].max(*band * (-dt / release).exp());
        }
        let strongest = |a: &[f32]| a.iter().copied().fold(0_f32, f32::max);
        let body = |a: &[f32]| {
            0.55 * strongest(a)
                + 0.45 * (a.iter().map(|v| v * v).sum::<f32>() / a.len() as f32).sqrt()
        };
        self.output.bass = body(&self.output.bands[..3]);
        let mid_peak = strongest(&raw[5..9]).max(0.4 * raw[4]);
        let share = (mid_peak / (self.ceiling * 0.23).max(0.001)).min(1.);
        let target = body(&instant[4..9]) * share;
        let tau = if target > self.output.mids {
            0.009
        } else {
            0.11
        };
        self.output.mids += (target - self.output.mids) * (1. - (-dt / tau).exp());
        self.output.highs = body(&self.output.bands[11..]);

        // Sample-accurate 35–108 Hz Butterworth kick detection + closed-loop tempo phase gate.
        let (kick_env, kick_nov, kick_hit) = self.kick_det.step_hop(
            dt,
            warming,
            self.tempo.phase,
            self.tempo.confidence,
        );
        self.output.kick = kick_env;

        // Vibrato-resistant SuperFlux on unclipped log-compressed FFT magnitudes.
        let (snap_env, snap_nov, snap_hit) = self.attacks[0].process_superflux(
            &log_raw[8..12],
            &self.prev_max_log[8..12],
            dt,
            0.120,
            0.078,
            1.95,
            0.048,
            0.14,
            warming,
        );
        let (sparkle_env, _sparkle_nov, sparkle_hit) = self.attacks[1].process_superflux(
            &log_raw[12..],
            &self.prev_max_log[12..],
            dt,
            0.065,
            0.045,
            1.85,
            0.045,
            0.13,
            warming,
        );
        self.output.snap = snap_env;
        self.output.sparkle = sparkle_env;

        let mut superflux = 0.0f32;
        let mut harm_sum = 0.0f32;
        let mut total_sum = 0.0f32;
        let harm_alpha = 1.0 - (-dt * 4.2).exp();
        for i in 0..AUDIO_BANDS {
            let diff = (log_raw[i] - self.prev_max_log[i]).max(0.0);
            superflux += diff * diff;
            if instant[i] < self.harm_ema[i] {
                self.harm_ema[i] += (instant[i] - self.harm_ema[i]) * (harm_alpha * 1.4);
            } else {
                self.harm_ema[i] += (instant[i] - self.harm_ema[i]) * (harm_alpha * 0.45);
            }
            harm_sum += self.harm_ema[i];
            total_sum += instant[i];
        }
        // Update SuperFlux local-max history (3-band neighborhood) for next hop.
        for i in 0..AUDIO_BANDS {
            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(AUDIO_BANDS - 1);
            self.prev_max_log[i] = self.prev_log_raw[lo]
                .max(self.prev_log_raw[i])
                .max(self.prev_log_raw[hi]);
        }
        self.prev_log_raw = log_raw;

        let flux_inst = (superflux.sqrt() / 0.85).clamp(0.0, 1.0);
        self.features.flux = flux_inst.max(self.features.flux * (-dt / 0.11).exp());

        let (centroid_inst, flatness, tonality) = spectral_shape(&self.power_buf, &self.bin_freqs);
        let silence_weight = (rms / 0.015).clamp(0.0, 1.0);
        self.features.centroid +=
            (centroid_inst - self.features.centroid) * (1.0 - (-dt * 10.0).exp()) * silence_weight;
        self.features.flatness +=
            (flatness * silence_weight - self.features.flatness) * (1.0 - (-dt * 10.0).exp());
        self.features.tonality +=
            (tonality * silence_weight - self.features.tonality) * (1.0 - (-dt * 10.0).exp());

        let harm_ratio = if total_sum > 0.05 {
            (harm_sum / total_sum).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let perc_inst = ((self.features.flux * 0.75 + flatness * 0.35 + snap_env * 0.5)
            * silence_weight)
            .clamp(0.0, 1.0);
        let harm_inst = (harm_ratio * (0.45 + 0.55 * tonality) * silence_weight).clamp(0.0, 1.0);
        self.features.harmonic += (harm_inst - self.features.harmonic) * (1.0 - (-dt * 8.0).exp());
        self.features.percussive = perc_inst.max(self.features.percussive * (-dt / 0.12).exp());

        let crest_raw = if rms > 0.004 {
            ((peak_abs / rms - 1.0) / 3.5).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.features.rms = (self.rms_smooth * 3.8 * self.gain).clamp(0.0, 1.0);
        self.features.crest += (crest_raw - self.features.crest) * (1.0 - (-dt * 6.0).exp());

        // Feed rhythmic kick + weighted snare novelty into the tempo PLL (no hi-hat/vocal noise).
        let rhythmic_nov = (kick_nov * 1.45 + snap_nov * 0.32).clamp(0.0, 1.5);
        let (bpm, beat_phase, beat_pulse, confidence, bar_phase) =
            self.tempo.update(rhythmic_nov, kick_hit, kick_env, dt);

        self.update_chroma(dt);

        // --- Tier 1: Unified Primary Beat Layer (kick + locked backbeat pulse) ---
        let dist_to_beat = beat_phase.min(1.0 - beat_phase);
        let backbeat_hit = !kick_hit
            && snap_hit
            && confidence > 0.36
            && dist_to_beat < 0.16
            && snap_env > 0.48;
        let beat_hit = kick_hit || backbeat_hit;
        let beat_target = if kick_hit {
            kick_env
        } else if backbeat_hit {
            (0.68 * snap_env).max(kick_env)
        } else {
            kick_env
        };
        self.beat_env = beat_target.max(self.beat_env * (-dt / 0.095).exp());
        let active_grid = (confidence * (rms * 5.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        self.features.beat = (self.beat_env + 0.18 * beat_pulse * active_grid).clamp(0.0, 1.0);

        // --- Tier 3 (Evaluated before Guitar ducking): Strictly Gated Significant Vocal Layer ---
        let sub_mag = p_sub.sqrt();
        let g_low_mag = p_g_low.sqrt();
        let g_warm = p_g_warm.sqrt();
        let v_body_mag = p_v_body.sqrt();
        let v_form_mag = p_v_formant.sqrt();
        let air_mag = p_air.sqrt();

        let v_mean = (v_bin_sum / v_bin_count.max(1) as f32).max(1e-12);
        let v_crest = (v_bin_peak / v_mean).sqrt();
        let chroma_sum: f32 = self.chroma_smooth.iter().sum();
        let chroma_max = self.chroma_smooth.iter().copied().fold(0.0f32, f32::max);
        let chroma_focus = if chroma_sum > 0.15 {
            (chroma_max / (chroma_sum / CHROMA_BINS as f32).max(1e-4)).clamp(1.0, 6.0)
        } else {
            1.5
        };

        // True human vocal prominence: F2/singer's-formant clarity (720..2850 Hz) + moderate F1
        // cutting decisively above guitar chord warmth (130..480 Hz), sub-bass, and cymbal hiss.
        let formant_mag = 0.22 * v_body_mag + 1.05 * v_form_mag;
        let mask_mag = 0.85 * g_warm + 0.65 * sub_mag + 0.75 * air_mag;
        let prominence = formant_mag / (formant_mag + mask_mag + 1e-4);
        let vocal_rel = ((v_form_mag * 1.15 - floor * 0.4).max(0.0) / ref_ceiling * (0.72 + 0.28 * self.gain))
            .clamp(0.0, 1.4);

        let tonal_gate = smoothstep(0.30, 0.66, tonality);
        let crest_gate = smoothstep(1.85, 3.30, v_crest);
        let focus_gate = smoothstep(1.75, 3.20, chroma_focus);
        let harmonic_shape = 0.68 * crest_gate + 0.32 * focus_gate;
        let prom_gate = smoothstep(0.42, 0.70, prominence);
        let level_gate = smoothstep(0.15, 0.38, vocal_rel);
        let hard_veto = smoothstep(0.24, 0.38, tonality)
            * smoothstep(1.65, 2.30, v_crest)
            * smoothstep(0.38, 0.50, prominence);
        let vocal_ev = (0.40 * prom_gate + 0.32 * harmonic_shape + 0.28 * tonal_gate)
            * level_gate
            * hard_veto
            * silence_weight;

        let v_alpha = 1.0 - (-dt * if vocal_ev > self.vocal_conf { 9.5 } else { 4.5 }).exp();
        self.vocal_conf += (vocal_ev - self.vocal_conf) * v_alpha;
        let vocal_gate = smoothstep(0.34, 0.60, self.vocal_conf);
        let vocal_target = (vocal_gate * (0.30 + 0.70 * vocal_rel.min(1.0))).clamp(0.0, 1.0);
        let v_env_alpha =
            1.0 - (-dt * if vocal_target > self.vocal_env { 18.0 } else { 8.0 }).exp();
        self.vocal_env += (vocal_target - self.vocal_env) * v_env_alpha;
        self.features.vocal = if vocal_gate > 0.001 {
            self.vocal_env.clamp(0.0, 1.0)
        } else {
            0.0
        };

        // --- Tier 2: Harmonic Guitar / Instrument Layer (separated from kicks & solo acapella) ---
        let g_pres = p_g_pres.sqrt();
        let g_bite = p_g_bite.sqrt();
        let g_mag = 0.48 * g_warm + 0.36 * g_pres + 0.16 * g_bite;
        let g_log = |m: f32| {
            let r = ((m - floor * 0.5).max(0.0) / ref_ceiling).clamp(0.0, 2.0);
            (1.0 + 24.0 * r).ln() / 25.0f32.ln()
        };
        let g_bands_log = [
            g_log(g_warm),
            g_log(g_pres),
            g_log(g_bite),
            g_log(g_low_mag),
        ];
        let (g_pluck_env, _, g_hit_raw) = self.guitar_att.process_superflux(
            &g_bands_log,
            &[],
            dt,
            0.110,
            0.095,
            1.65,
            0.036,
            0.12,
            warming || tonality < 0.28 || kick_hit,
        );
        let guitar_hit = g_hit_raw && !kick_hit && tonality > 0.32;
        let g_norm = ((g_mag - floor * 0.65).max(0.0) / (self.ceiling * 0.38).max(0.005)
            * self.gain)
            .clamp(0.0, 1.0);
        // Reject unpitched cymbal/snare wash via tonality; gently duck during pure solo acapella
        // (when vocal dominates without warm string root accompaniment).
        let acapella_duck = if vocal_gate > 0.55 && g_warm < v_form_mag * 0.45 {
            1.0 - 0.52 * vocal_gate
        } else {
            1.0
        };
        let g_inst = (g_norm.powf(1.05) * (0.45 + 0.55 * tonality) * acapella_duck * silence_weight)
            .clamp(0.0, 1.0);
        let g_target = (g_inst * 0.80 + g_pluck_env * 0.45 * acapella_duck).clamp(0.0, 1.0);
        let g_alpha =
            1.0 - (-dt * if g_target > self.guitar_env { 32.0 } else { 9.5 }).exp();
        self.guitar_env += (g_target - self.guitar_env) * g_alpha;
        self.features.guitar = self.guitar_env;

        self.features.bands = self.output.bands;
        self.features.bass = self.output.bass;
        self.features.mids = self.output.mids;
        self.features.highs = self.output.highs;
        self.features.kick = self.output.kick;
        self.features.snap = self.output.snap;
        self.features.sparkle = self.output.sparkle;
        self.features.sub_bass = body(&self.output.bands[..2]);
        self.features.low_mids = body(&self.output.bands[2..6]);
        self.features.presence = body(&self.output.bands[8..12]);
        self.features.air = body(&self.output.bands[13..]);
        self.features.bpm = bpm;
        self.features.beat_phase = beat_phase;
        self.features.beat_pulse = beat_pulse;
        self.features.beat_confidence = confidence;
        self.features.bar_phase = bar_phase;
        (kick_hit, snap_hit, sparkle_hit, beat_hit, guitar_hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frequency: f32, ms: usize) -> Vec<f32> {
        (0..rate as usize * ms / 1000)
            .map(|i| {
                let t = i as f32 / rate as f32;
                0.35 * (TAU * frequency * t).sin() * (t * 250.).min(1.)
            })
            .collect()
    }

    #[test]
    fn isolated_attacks_reach_the_correct_layer_within_twenty_ms() {
        for rate in [44100, 48000, 96000] {
            for (index, freq) in [90., 720., 3100., 9800.].into_iter().enumerate() {
                let mut analyzer = ReactionAnalyzer::new(rate, 1., 0.03);
                let input = tone(rate, freq, 20);
                let r = analyzer.process(&input);
                let layers = [r.kick, r.mids, r.snap, r.sparkle];
                assert!(layers[index] > 0.56, "rate={rate}, {freq}Hz {layers:?}");
                for (j, &value) in layers.iter().enumerate() {
                    if j != index {
                        assert!(value < 0.26, "rate={rate}, {freq}Hz {layers:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_new_accent_can_cut_through_a_louder_sustained_band() {
        let mut attack = Attack::default();
        for _ in 0..200 {
            attack.process(&[0.9, 0.1, 0., 0.], 0.005, 0.066, 0.076);
        }
        assert!(attack.envelope < 0.01);
        let accent = attack.process(&[0.9, 0.1, 0.65, 0.], 0.005, 0.066, 0.076);
        assert!(accent > 0.65);
    }

    #[test]
    fn sustained_notes_settle_and_silence_releases_all_layers() {
        let mut analyzer = ReactionAnalyzer::new(48000, 1., 0.03);
        for block in tone(48000, 90., 1000).chunks(480) {
            analyzer.process(block);
        }
        let r = analyzer.process(&[]);
        assert!(r.bass > 0.55 && r.kick < 0.01, "{r:?}");
        for _ in 0..90 {
            analyzer.process(&[0.; 480]);
        }
        let r = analyzer.process(&[]);
        assert!(r.bands.iter().all(|&v| v < 0.003));
        assert!(r.snap.max(r.kick).max(r.sparkle) < 0.002);
    }

    #[test]
    fn distinct_attacks_survive_a_sustained_mix_at_different_refresh_rates() {
        let rate = 48000;
        let mut samples = tone(rate, 640., 1500);
        for (at, freq) in [
            (300, 92.),
            (450, 3100.),
            (500, 9500.),
            (580, 9500.),
            (600, 92.),
            (750, 3100.),
        ] {
            for (i, v) in tone(rate, freq, 60).into_iter().enumerate() {
                samples[48 * at + i] += v * (-0.0009 * i as f32).exp();
            }
        }
        for fps in [30, 60, 90, 144] {
            let mut analyzer = ReactionAnalyzer::new(rate, 1., 0.03);
            let mut counts = [0; 3];
            for chunk in samples.chunks(rate as usize / fps) {
                let f = analyzer.process_features(chunk);
                if f.kick_hit { counts[0] += 1; }
                if f.snap_hit { counts[1] += 1; }
                if f.sparkle_hit { counts[2] += 1; }
            }
            assert_eq!(counts, [2, 2, 2], "{fps} fps");
        }
    }

    #[test]
    fn house_track_hits_every_kick_precisely_across_sensitivities_and_bt_jitter() {
        let rate = 48000u32;
        let bpm = 124.0f32;
        let period = 60.0 / bpm;
        let duration = 6.0f32;
        let total = (rate as f32 * duration) as usize;
        let mut pcm = vec![0.0f32; total];
        let mut expected_kicks = Vec::new();
        let mut beat_idx = 0usize;
        while beat_idx as f32 * period + 0.1 < duration - 0.1 {
            let start_t = beat_idx as f32 * period + 0.1;
            expected_kicks.push(start_t);
            let start = (start_t * rate as f32) as usize;
            // Realistic punchy house kick (pitch sweep 150 -> 52 Hz)
            for i in 0..(rate as usize / 6).min(total - start) {
                let t = i as f32 / rate as f32;
                let env = (-t * 16.0).exp();
                let phase = TAU * (52.0 * t + (98.0 / 38.0) * (1.0 - (-38.0 * t).exp()));
                pcm[start + i] += 0.62 * env * phase.sin();
            }
            // Offbeat open hi-hat at +0.5 beat
            let hat_start = ((start_t + period * 0.5) * rate as f32) as usize;
            let mut rng = 0x1234_5678u32 ^ beat_idx as u32;
            for i in 0..(rate as usize / 12).min(total.saturating_sub(hat_start)) {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let t = i as f32 / rate as f32;
                pcm[hat_start + i] += 0.14 * (-t * 24.0).exp() * n;
            }
            // Snare/clap on beats 2 & 4
            if beat_idx % 2 == 1 {
                for i in 0..(rate as usize / 10).min(total - start) {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    let n = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    let t = i as f32 / rate as f32;
                    pcm[start + i] += 0.22 * (-t * 20.0).exp() * (0.6 * n + 0.4 * (TAU * 2200.0 * t).sin());
                }
            }
            beat_idx += 1;
        }
        // Continuous sidechained bass + mid chord pad underneath
        for (i, s) in pcm.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let beat_pos = ((t - 0.1).max(0.0) / period).fract();
            let duck = (beat_pos * 3.0).min(1.0);
            *s += duck * (0.14 * (TAU * 73.4 * t).sin() + 0.10 * (TAU * 293.7 * t).sin());
        }

        // Test at low user sensitivity (0.6), default (1.2), and high (2.5),
        // including irregular 65–95ms Bluetooth/WASAPI callback bursts.
        for sens in [0.6, 1.2, 2.5] {
            let mut analyzer = ReactionAnalyzer::new(rate, sens, 0.06);
            let mut detected = Vec::new();
            let mut cursor = 0usize;
            let mut step_idx = 0usize;
            while cursor < pcm.len() {
                let chunk_ms = [16usize, 72, 16, 85, 20, 68, 16][step_idx % 7];
                step_idx += 1;
                let end = (cursor + rate as usize * chunk_ms / 1000).min(pcm.len());
                let f = analyzer.process_features(&pcm[cursor..end]);
                if f.kick_hit {
                    detected.push(end as f32 / rate as f32);
                }
                cursor = end;
            }
            let matched = expected_kicks
                .iter()
                .filter(|&&e| detected.iter().any(|&d| (d - e).abs() < 0.09))
                .count();
            let false_pos = detected
                .iter()
                .filter(|&&d| !expected_kicks.iter().any(|&e| (d - e).abs() < 0.09))
                .count();
            assert!(
                matched >= expected_kicks.len() - 1 && false_pos == 0,
                "sens={sens}: matched {matched}/{}, false_pos={false_pos}, expected={expected_kicks:?}, got={detected:?}",
                expected_kicks.len()
            );
        }
    }

    #[test]
    fn vibrato_drone_and_long_808_tail_do_not_spam_false_beats() {
        let rate = 48000u32;
        let mut analyzer = ReactionAnalyzer::new(rate, 1.2, 0.04);
        // 3 seconds of sweeping vocal vibrato + warm pad -> 0 kick hits
        let mut phase = 0.0f32;
        let mut vib_hits = 0;
        let mut vib_snaps = 0;
        for chunk_i in 0..300 {
            let mut chunk = vec![0.0f32; 480];
            for (j, out) in chunk.iter_mut().enumerate() {
                let t = (chunk_i * 480 + j) as f32 / rate as f32;
                let freq = 440.0 + 18.0 * (TAU * 5.5 * t).sin();
                phase += TAU * freq / rate as f32;
                *out = 0.25 * phase.sin() * (t * 8.0).min(1.0);
            }
            let f = analyzer.process_features(&chunk);
            if chunk_i > 25 && f.kick_hit {
                vib_hits += 1;
            }
            if chunk_i > 25 && f.snap_hit {
                vib_snaps += 1;
            }
        }
        assert_eq!(vib_hits, 0, "vibrato produced false kick beats");
        assert_eq!(vib_snaps, 0, "vibrato produced false snap hits");

        // 4 booming 808 kicks spaced 0.65s apart -> exactly 4 kicks (no tail double-triggers)
        let mut a808 = ReactionAnalyzer::new(rate, 1.2, 0.04);
        let mut pcm = vec![0.0f32; rate as usize * 3];
        for k in 0..4 {
            let start = (0.2 + k as f32 * 0.65) * rate as f32;
            for i in 0..(rate as usize * 55 / 100) {
                let idx = start as usize + i;
                if idx >= pcm.len() { break; }
                let t = i as f32 / rate as f32;
                let env = (-t * 4.5).exp();
                let freq = 48.0 + 100.0 * (-t * 42.0).exp();
                pcm[idx] += 0.72 * env * (TAU * freq * t).sin();
            }
        }
        let mut hits = 0;
        for chunk in pcm.chunks(480) {
            if a808.process_features(chunk).kick_hit {
                hits += 1;
            }
        }
        assert_eq!(hits, 4, "808 tails caused double-triggers or missed kicks");
    }

    #[test]
    fn centroid_tonality_and_chroma_distinguish_musical_content() {
        let rate = 48000;
        let mut low = ReactionAnalyzer::new(rate, 1., 0.03);
        let mut high = ReactionAnalyzer::new(rate, 1., 0.03);
        let mut noise = ReactionAnalyzer::new(rate, 1., 0.03);
        for chunk in tone(rate, 110., 280).chunks(480) {
            low.process_features(chunk);
        }
        for chunk in tone(rate, 4400., 280).chunks(480) {
            high.process_features(chunk);
        }
        let mut seed = 42u32;
        let white: Vec<f32> = (0..rate as usize * 280 / 1000)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                ((seed as f32 / u32::MAX as f32) * 2.0 - 1.0) * 0.25
            })
            .collect();
        for chunk in white.chunks(480) {
            noise.process_features(chunk);
        }
        let lf = low.process_features(&[]);
        let hf = high.process_features(&[]);
        let nf = noise.process_features(&[]);
        assert!(hf.centroid > lf.centroid + 0.35, "low={} high={}", lf.centroid, hf.centroid);
        assert!(lf.tonality > nf.tonality + 0.25, "tone={} noise={}", lf.tonality, nf.tonality);

        let mut a4 = ReactionAnalyzer::new(rate, 1., 0.03);
        for chunk in tone(rate, 440., 360).chunks(480) {
            a4.process_features(chunk);
        }
        let af = a4.process_features(&[]);
        let peak_pc = af
            .chroma
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert_eq!(peak_pc, 9, "expected A (9), chroma={:?}", af.chroma);
    }

    #[test]
    fn tempo_pll_locks_onto_periodic_kicks() {
        let rate = 48000u32;
        let mut analyzer = ReactionAnalyzer::new(rate, 1., 0.03);
        let total = rate as usize * 5;
        let period = (rate as f32 * 60.0 / 132.0) as usize;
        let mut pcm = vec![0.0f32; total];
        let mut pos = 0;
        while pos < total {
            for i in 0..(rate as usize / 10).min(total - pos) {
                let t = i as f32 / rate as f32;
                let env = (-t * 28.0).exp();
                let freq = 55.0 + 110.0 * (-t * 45.0).exp();
                pcm[pos + i] += 0.65 * env * (TAU * freq * t).sin();
            }
            pos += period;
        }
        let mut f = MusicalFeatures::default();
        for chunk in pcm.chunks(480) {
            f = analyzer.process_features(chunk);
        }
        assert!(
            (f.bpm - 132.0).abs() < 12.0,
            "expected ~132 BPM, got {} (conf={})",
            f.bpm,
            f.beat_confidence
        );
        assert!(f.beat_confidence > 0.2, "low confidence {}", f.beat_confidence);
    }

    #[test]
    fn waveform_captures_zero_crossing_signal_and_quadrature() {
        let rate = 48000u32;
        let mut analyzer = ReactionAnalyzer::new(rate, 1., 0.03);
        let sig = tone(rate, 220., 200);
        let f = analyzer.process_features(&sig);
        let w_energy: f32 = f.waveform.iter().map(|v| v.abs()).sum();
        let q_energy: f32 = f.waveform_quad.iter().map(|v| v.abs()).sum();
        assert!(w_energy > 20.0 && q_energy > 20.0);
        assert!(f.waveform.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(f.waveform_quad.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let diff: f32 = f
            .waveform
            .iter()
            .zip(&f.waveform_quad)
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff > 10.0);
    }

    #[test]
    fn soft_reset_and_quiet_or_loud_compressed_mixes_stay_accurate() {
        let rate = 48000u32;
        // 1. soft_reset() prevents false spike when resuming mid-note after a stall
        let mut a = ReactionAnalyzer::new(rate, 1.2, 0.04);
        let mid_note = tone(rate, 85.0, 200);
        for chunk in mid_note.chunks(480) {
            a.process_features(chunk);
        }
        a.soft_reset();
        let resumed = a.process_features(&mid_note[..1024]);
        assert!(!resumed.kick_hit && !resumed.snap_hit && !resumed.sparkle_hit, "{resumed:?}");

        // 2. Quiet ballad (peak ~0.07) vs loud compressed EDM (constant 0.30 bass + 0.85 kick)
        for (label, pad_amp, kick_amp) in [("quiet", 0.012f32, 0.07f32), ("compressed", 0.24f32, 0.72f32)] {
            let mut an = ReactionAnalyzer::new(rate, 0.6, 0.06);
            let total = rate as usize * 4;
            let period = rate as usize / 2; // 120 BPM
            let mut pcm: Vec<f32> = (0..total)
                .map(|i| {
                    let t = i as f32 / rate as f32;
                    let fade = (t * 8.0).min(1.0);
                    fade * pad_amp * ((TAU * 65.0 * t).sin() + 0.5 * (TAU * 330.0 * t).sin())
                })
                .collect();
            let mut expected = Vec::new();
            let mut pos = period;
            while pos + rate as usize / 5 < total {
                expected.push(pos as f32 / rate as f32);
                for i in 0..(rate as usize / 6) {
                    let t = i as f32 / rate as f32;
                    let phase = TAU * (52.0 * t + (95.0 / 36.0) * (1.0 - (-36.0 * t).exp()));
                    pcm[pos + i] += kick_amp * (-t * 16.0).exp() * phase.sin();
                }
                pos += period;
            }
            let mut detected = Vec::new();
            for (ci, chunk) in pcm.chunks(480).enumerate() {
                let t = (ci + 1) as f32 * 480.0 / rate as f32;
                if an.process_features(chunk).kick_hit && t >= 0.25 {
                    detected.push(t);
                }
            }
            let matched = expected
                .iter()
                .filter(|&&e| detected.iter().any(|&d| (d - e).abs() < 0.09))
                .count();
            let false_pos = detected
                .iter()
                .filter(|&&d| !expected.iter().any(|&e| (d - e).abs() < 0.09))
                .count();
            assert!(
                matched >= expected.len() - 1 && false_pos == 0,
                "{label}: matched {matched}/{}, false_pos={false_pos}, expected={expected:?}, got={detected:?}",
                expected.len()
            );
        }
    }

    #[test]
    fn beat_guitar_and_gated_vocal_layers_separate_musically() {
        let rate = 48000u32;

        // 1. Guitar riff (plucked E-minor arpeggio + chord strums) + drums, NO vocals
        let mut an_guitar = ReactionAnalyzer::new(rate, 1.0, 0.05);
        let chord_freqs = [164.81f32, 246.94, 329.63, 493.88]; // E3, B3, E4, B4
        let mut pcm_guitar = vec![0.0f32; rate as usize * 2];
        for beat in 0..4 {
            let ks = beat * (rate as usize / 2);
            for i in 0..(rate as usize / 6).min(pcm_guitar.len() - ks) {
                let t = i as f32 / rate as f32;
                let ph = TAU * (52.0 * t + (92.0 / 38.0) * (1.0 - (-38.0 * t).exp()));
                pcm_guitar[ks + i] += 0.65 * (-t * 16.0).exp() * ph.sin();
            }
            // Two bright chord strums per beat (offbeat & onbeat)
            for strum in 0..2 {
                let ss = ks + strum * (rate as usize / 4);
                for i in 0..(rate as usize / 4).min(pcm_guitar.len() - ss) {
                    let t = i as f32 / rate as f32;
                    let env = (-t * 6.5).exp() * (t * 180.0).min(1.0);
                    let mut sig = 0.0f32;
                    for &f0 in &chord_freqs {
                        sig += 0.14 * (TAU * f0 * t).sin()
                            + 0.09 * (TAU * f0 * 2.0 * t).sin()
                            + 0.05 * (TAU * f0 * 3.0 * t).sin();
                    }
                    pcm_guitar[ss + i] += env * sig;
                }
            }
        }
        let mut max_guitar = 0.0f32;
        let mut max_vocal_in_guitar = 0.0f32;
        let mut kick_hits = 0usize;
        for chunk in pcm_guitar.chunks(480) {
            let f = an_guitar.process_features(chunk);
            max_guitar = max_guitar.max(f.guitar);
            max_vocal_in_guitar = max_vocal_in_guitar.max(f.vocal);
            if f.kick_hit {
                kick_hits += 1;
            }
        }
        assert!(
            kick_hits == 4 && max_guitar > 0.45 && max_vocal_in_guitar < 0.08,
            "guitar riff separation failed: kicks={kick_hits}, max_guitar={max_guitar}, max_vocal={max_vocal_in_guitar}"
        );

        // 2. Expressive solo vocal verse (rich 1..7 harmonics weighted toward F1=620Hz, F2=1650Hz)
        let mut an_vocal = ReactionAnalyzer::new(rate, 1.0, 0.05);
        let mut phase = 0.0f32;
        let mut max_vocal = 0.0f32;
        let mut vocal_kicks = 0usize;
        for ci in 0..120 {
            let mut chunk = vec![0.0f32; 480];
            for (j, out) in chunk.iter_mut().enumerate() {
                let t = (ci * 480 + j) as f32 / rate as f32;
                let f0 = 330.0 + 14.0 * (TAU * 5.2 * t).sin();
                phase += TAU * f0 / rate as f32;
                // Emphasize vocal formants F1 (~660Hz, h2) and F2 (~1650Hz, h5)
                let vowel = 0.16 * phase.sin()
                    + 0.24 * (phase * 2.0).sin()
                    + 0.14 * (phase * 3.0).sin()
                    + 0.30 * (phase * 5.0).sin()
                    + 0.10 * (phase * 6.0).sin();
                *out = 0.42 * (t * 8.0).min(1.0) * vowel;
            }
            let f = an_vocal.process_features(&chunk);
            max_vocal = max_vocal.max(f.vocal);
            if f.kick_hit {
                vocal_kicks += 1;
            }
        }
        assert!(
            vocal_kicks == 0 && max_vocal > 0.38,
            "vocal detection failed: vocal_kicks={vocal_kicks}, max_vocal={max_vocal}"
        );

        // 3. Buried quiet vocal underneath heavy drums + electric power-chord chugs stays muted;
        //    prominent lead singing clearly activates vocal; palm-mute chugs never fake kicks!
        let mut an_mix = ReactionAnalyzer::new(rate, 0.6, 0.06);
        let mut phase_chug = 0.0f32;
        let mut phase_vox = 0.0f32;
        let mut mix_kicks = 0usize;
        let mut max_buried_vocal = 0.0f32;
        let mut max_prom_vocal = 0.0f32;
        let mut max_mix_guitar = 0.0f32;
        for ci in 0..320 {
            let mut chunk = vec![0.0f32; 480];
            let sec = ci as f32 * 0.01;
            let beat_idx = (sec / 0.5).floor() as i32;
            let in_beat = sec % 0.5;
            let is_kick = in_beat < 0.14;
            for (j, out) in chunk.iter_mut().enumerate() {
                let t = (ci * 480 + j) as f32 / rate as f32;
                let kick = if is_kick && in_beat + (j as f32 / rate as f32) < 0.15 {
                    let kt = (t % 0.5).max(0.0);
                    let ph = TAU * (54.0 * kt + (90.0 / 38.0) * (1.0 - (-38.0 * kt).exp()));
                    0.65 * (-kt * 17.0).exp() * ph.sin()
                } else {
                    0.0
                };
                // 8th-note palm-muted guitar chug (146.8 Hz D3 + 220 Hz A3 + 293.7 Hz D4 + 440 Hz A4)
                let chug_env = (-((t % 0.25) * 9.0)).exp();
                phase_chug += TAU * 146.83 / rate as f32;
                let chug = chug_env
                    * (0.18 * phase_chug.sin()
                        + 0.14 * (phase_chug * 1.5).sin()
                        + 0.12 * (phase_chug * 2.0).sin()
                        + 0.08 * (phase_chug * 3.0).sin());
                // First 1.6s: weak buried backing vocal (amp 0.06); second 1.6s: prominent lead vocal (amp 0.45)
                let vox_amp = if sec < 1.6 { 0.06 } else { 0.46 };
                let f0 = 370.0 + 16.0 * (TAU * 5.0 * t).sin();
                phase_vox += TAU * f0 / rate as f32;
                let vox = vox_amp
                    * (0.15 * phase_vox.sin()
                        + 0.22 * (phase_vox * 2.0).sin()
                        + 0.34 * (phase_vox * 4.0).sin()
                        + 0.20 * (phase_vox * 5.0).sin());
                *out = kick + chug + vox;
                let _ = beat_idx;
            }
            let f = an_mix.process_features(&chunk);
            if f.kick_hit && sec >= 0.05 {
                mix_kicks += 1;
            }
            max_mix_guitar = max_mix_guitar.max(f.guitar);
            if sec < 1.55 {
                max_buried_vocal = max_buried_vocal.max(f.vocal);
            } else if sec > 1.85 {
                max_prom_vocal = max_prom_vocal.max(f.vocal);
            }
        }
        assert!(
            (6..=8).contains(&mix_kicks) && max_mix_guitar > 0.35 && max_buried_vocal < 0.12 && max_prom_vocal > 0.35,
            "buried vs prominent mix failed: kicks={mix_kicks}, guitar={max_mix_guitar}, buried={max_buried_vocal}, prom={max_prom_vocal}"
        );

        // 4. advance_clock advances beat phase and decays smoothly when audio packets wait
        let before = an_guitar.process_features(&[]);
        let after = an_guitar.advance_clock(0.032);
        assert!(after.beat_phase != before.beat_phase);
        assert!(after.beat <= before.beat + 0.25);
    }
}
