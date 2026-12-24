use crate::reaction::{
    dominant_pitch_angle, extract_waveform, spectral_shape, MusicalFeatures, TempoPll, CHROMA_BINS,
};
use realfft::{num_complex::Complex32, RealFftPlanner, RealToComplex};
use std::sync::Arc;

pub const FFT_SIZE: usize = 2048;
pub const AUDIO_BANDS: usize = 16;
pub const PEAK_HOLD_SECS: f32 = 0.28;
pub const PEAK_FALL_SPEED: f32 = 1.8;

/// Calibrated 16-band center frequency labels (Hz)
pub const BAND_LABELS: [&str; AUDIO_BANDS] = [
    "30", "60", "110", "180", "280", "450", "700", "1.1k",
    "1.8k", "2.8k", "4.2k", "6k", "8.5k", "11.5k", "14k", "18k",
];

/// Fast envelopes for motion. The LED meters have a separate, user-set decay.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Dynamics {
    pub bands: [f32; AUDIO_BANDS],
    pub hit: f32,
}

/// Original fullscreen meters. These share the FFT with the current renderer,
/// but track their own sensitivity-dependent peaks and bass threshold.
#[derive(Clone, Debug)]
pub struct ClassicMeters {
    pub levels: [f32; AUDIO_BANDS],
    pub bass: f32,
    pub bass_jump: bool,
    pub beat_detected: bool,
    pub dynamics: Dynamics,
    recent: [f32; AUDIO_BANDS],
    beat_cooldown: f32,
    last_attack: f32,
    pub(crate) peaks: [f32; AUDIO_BANDS],
    peak_timers: [f32; AUDIO_BANDS],
    band_peak_db: [f32; AUDIO_BANDS],
    last_bass: f32,
}

impl Default for ClassicMeters {
    fn default() -> Self {
        Self {
            levels: [0.; AUDIO_BANDS],
            bass: 0.,
            bass_jump: false,
            beat_detected: false,
            dynamics: Dynamics::default(),
            recent: [0.; AUDIO_BANDS],
            beat_cooldown: 0.,
            last_attack: 0.,
            peaks: [0.; AUDIO_BANDS],
            peak_timers: [0.; AUDIO_BANDS],
            band_peak_db: [-40.; AUDIO_BANDS],
            last_bass: 0.,
        }
    }
}

impl ClassicMeters {
    fn update(
        &mut self,
        analyzer: &SpectrumAnalyzer,
        dbs: &[f32; AUDIO_BANDS],
        max_db: f32,
        dt: f32,
        decay: f32,
    ) {
        let span = 38. / analyzer.sensitivity;
        let fast_decay = (-14. * dt).exp();
        let average_weight = 1. - (-5. * dt).exp();
        let mut bass_rise = 0_f32;
        let mut flux = 0_f32;
        for (i, &db) in dbs.iter().enumerate() {
            let peak = &mut self.band_peak_db[i];
            *peak = if db > *peak {
                db
            } else {
                (*peak - 12. * dt).max(analyzer.global_peak_db - span)
            };
            let floor = analyzer.global_peak_db.max(*peak + 6.) - span;
            let level = ((db - floor) / span).clamp(0., 1.);
            let gated = if max_db < -68. || level < analyzer.noise_gate {
                0.
            } else {
                level
            };
            // Measure attacks before meter smoothing. Work in amplitude relative
            // to each band's recent peak, with a floor to reject faint FFT leakage.
            let reference = (*peak).max(analyzer.global_peak_db - 24.);
            let amplitude = if gated > 0. {
                10.0_f32.powf((db - reference) / 20.).min(1.)
            } else {
                0.
            };
            let rise = (amplitude - self.recent[i]).max(0.);
            self.recent[i] += (amplitude - self.recent[i]) * average_weight;
            self.dynamics.bands[i] = (self.dynamics.bands[i] * fast_decay)
                .max((amplitude * 0.68 + rise * 0.85).min(1.));
            if i < 4 {
                bass_rise = bass_rise.max(rise);
            }
            flux += rise * rise;

            self.levels[i] = gated.max(self.levels[i] * decay);
            // The original spectrum palette includes held peak markers, so its
            // timers must follow these levels independently of the live LEDs.
            if !analyzer.peak_hold_enabled {
                self.peaks[i] = 0.;
            } else if self.levels[i] >= self.peaks[i] {
                self.peaks[i] = self.levels[i];
                self.peak_timers[i] = PEAK_HOLD_SECS;
            } else if self.peak_timers[i] > 0. {
                self.peak_timers[i] -= dt;
            } else {
                self.peaks[i] = (self.peaks[i] - PEAK_FALL_SPEED * dt).max(self.levels[i]);
            }
        }
        let bass = self.levels[..3].iter().copied().fold(0_f32, f32::max);
        // Catch both kicks and broadband attacks (e.g. snares), once per hit.
        // Carry the impulse across video frames even if the client misses its onset.
        self.beat_cooldown = (self.beat_cooldown - dt).max(0.);
        self.bass_jump = bass > 0.45 && bass - self.last_bass > 0.12;
        let attack = (bass_rise / 0.34).max((flux / 0.85).sqrt());
        self.beat_detected = self.beat_cooldown == 0.
            && (self.bass_jump || (attack > 1. && attack > self.last_attack + 0.08));
        self.last_attack = attack;
        if self.beat_detected {
            self.beat_cooldown = 0.175;
            self.dynamics.hit = 1.;
        } else {
            self.dynamics.hit *= (-7.5 * dt).exp();
        }
        self.last_bass = bass;
        self.bass = if bass > self.bass {
            bass
        } else {
            self.bass * decay
        };
    }
}

pub struct SpectrumAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    hanning_window: Vec<f32>,
    fft_input: Vec<f32>,
    fft_output: Vec<Complex32>,
    fft_scratch: Vec<Complex32>,
    power_buf: Vec<f32>,
    bin_freqs: Vec<f32>,
    chroma_map: Vec<(usize, u8, f32)>,
    bins: Vec<(usize, usize)>,
    tilt: Vec<f32>,
    levels: [f32; AUDIO_BANDS],
    peaks: [f32; AUDIO_BANDS],
    peak_timers: [f32; AUDIO_BANDS],
    peak_hold_enabled: bool,
    band_peak_db: [f32; AUDIO_BANDS],
    global_peak_db: f32,
    sensitivity: f32,
    noise_gate: f32,
    decay_speed: f32,
    sample_rate: u32,
    pub energy: f32,
    pub bass: f32,
    pub beat_detected: bool,
    pub dynamics: Dynamics,
    pub features: MusicalFeatures,
    external_features: bool,
    recent: [f32; AUDIO_BANDS],
    harm_ema: [f32; AUDIO_BANDS],
    tempo: TempoPll,
    beat_cooldown: f32,
    last_attack: f32,
    last_bass: f32,
}

impl SpectrumAnalyzer {
    pub fn new(sample_rate: u32, sensitivity: f32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        let hanning_window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos())
            })
            .collect();

        // 16 Logarithmic ISO bands spanning 25 Hz to 20,000 Hz
        let band_edges_hz: [f32; AUDIO_BANDS + 1] = [
            25.0, 50.0, 85.0, 140.0, 230.0, 360.0, 580.0, 900.0,
            1400.0, 2200.0, 3500.0, 5200.0, 7500.0, 10500.0, 13500.0, 16500.0, 20000.0,
        ];

        let freq_step = sample_rate as f32 / FFT_SIZE as f32;
        let bin_freqs: Vec<f32> = (0..=FFT_SIZE / 2).map(|k| k as f32 * freq_step).collect();
        let mut chroma_map = Vec::new();
        for (k, &hz) in bin_freqs.iter().enumerate().skip(1) {
            if !(180.0..=2200.0).contains(&hz) {
                continue;
            }
            let midi = 69.0 + 12.0 * (hz / 440.0).log2();
            let nearest = midi.round();
            let dist = (midi - nearest).abs();
            if dist < 0.45 {
                let pc = (nearest as i32).rem_euclid(12) as u8;
                chroma_map.push((k, pc, 1.0 - dist / 0.45));
            }
        }
        let fft_output = fft.make_output_vec();
        let fft_scratch = fft.make_scratch_vec();
        let mut bins = Vec::with_capacity(AUDIO_BANDS);
        let mut tilt = Vec::with_capacity(AUDIO_BANDS);

        // Calibrated psychoacoustic equal-loudness curve to compensate for music spectral tilt:
        // Raw audio naturally has steep -3 to -6 dB/octave slope (pink noise).
        // This tilt table brings mid-range instruments, vocals, and high cymbals into equal balance with heavy sub-bass.
        let tilts: [f32; AUDIO_BANDS] = [
            0.65, // 25-50 Hz (sub-bass attenuation to prevent 0dB clamping)
            0.85, // 50-85 Hz (punch bass)
            1.00, // 85-140 Hz (bass body)
            1.15, // 140-230 Hz (warmth)
            1.30, // 230-360 Hz (low mids)
            1.55, // 360-580 Hz (mids / guitar / snare fundamental)
            1.80, // 580-900 Hz (vocal body)
            2.10, // 900-1400 Hz (vocal presence)
            2.45, // 1.4-2.2 kHz (ear canal resonance / presence)
            2.90, // 2.2-3.5 kHz (clarity / bite)
            3.40, // 3.5-5.2 kHz (upper presence)
            4.00, // 5.2-7.5 kHz (snare snap / sibilance)
            4.80, // 7.5-10.5 kHz (cymbal brilliance)
            5.70, // 10.5-13.5 kHz (air)
            6.80, // 13.5-16.5 kHz (high air)
            8.00, // 16.5-20.0 kHz (sparkle)
        ];

        for i in 0..AUDIO_BANDS {
            let lo = band_edges_hz[i];
            let hi = band_edges_hz[i + 1];
            let bin_lo = (lo / freq_step).floor() as usize;
            let bin_hi = ((hi / freq_step).ceil() as usize).max(bin_lo + 1);
            bins.push((bin_lo.min(FFT_SIZE / 2), bin_hi.min(FFT_SIZE / 2 + 1)));
            tilt.push(tilts[i]);
        }

        Self {
            fft,
            hanning_window,
            fft_input: vec![0.0; FFT_SIZE],
            fft_output,
            fft_scratch,
            power_buf: vec![0.0; FFT_SIZE / 2 + 1],
            bin_freqs,
            chroma_map,
            bins,
            tilt,
            levels: [0.0; AUDIO_BANDS],
            peaks: [0.0; AUDIO_BANDS],
            peak_timers: [0.0; AUDIO_BANDS],
            peak_hold_enabled: true,
            band_peak_db: [-40.0; AUDIO_BANDS],
            global_peak_db: -35.0,
            sensitivity: sensitivity.clamp(0.1, 5.0),
            noise_gate: 0.03,
            decay_speed: 2.8,
            sample_rate,
            energy: 0.0,
            bass: 0.0,
            beat_detected: false,
            dynamics: Dynamics::default(),
            features: MusicalFeatures::default(),
            external_features: false,
            recent: [0.; AUDIO_BANDS],
            harm_ema: [0.; AUDIO_BANDS],
            tempo: TempoPll::default(),
            beat_cooldown: 0.,
            last_attack: 0.,
            last_bass: 0.0,
        }
    }

    pub fn set_sensitivity(&mut self, s: f32) {
        self.sensitivity = s.clamp(0.1, 5.0);
    }

    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    pub fn set_noise_gate(&mut self, gate: f32) {
        self.noise_gate = gate.clamp(0.0, 0.4);
    }

    pub fn noise_gate(&self) -> f32 {
        self.noise_gate
    }

    pub fn set_decay_speed(&mut self, speed: f32) {
        self.decay_speed = speed.clamp(1.0, 6.0);
    }

    pub fn set_peak_hold(&mut self, enabled: bool) {
        self.peak_hold_enabled = enabled;
        if !enabled {
            self.peaks = [0.0; AUDIO_BANDS];
        }
    }

    pub fn peak_hold(&self) -> bool {
        self.peak_hold_enabled
    }

    /// Process input PCM samples and update spectrum levels (assumes default dt ~0.033).
    pub fn update(&mut self, pcm: &[f32]) -> [f32; AUDIO_BANDS] {
        self.update_with_dt(pcm, 0.033)
    }

    /// Inject hop-aligned short-window features from `ReactionAnalyzer` so the
    /// physical keyboard and fullscreen graphics share identical transients and beat phase.
    pub fn sync_features(&mut self, features: MusicalFeatures) {
        self.features = features;
        self.external_features = true;
    }

    /// Process input PCM samples and update spectrum levels with physics-based delta time.
    pub fn update_with_dt(&mut self, pcm: &[f32], dt: f32) -> [f32; AUDIO_BANDS] {
        self.update_with_meters(pcm, dt, None)
    }

    /// Optionally compute the original fullscreen response from the same audio window.
    pub fn update_with_meters(
        &mut self,
        pcm: &[f32],
        dt: f32,
        classic: Option<&mut ClassicMeters>,
    ) -> [f32; AUDIO_BANDS] {
        let dt = dt.clamp(0.005, 0.1);
        self.fft_input.fill(0.0);
        if pcm.len() >= FFT_SIZE {
            let start = pcm.len() - FFT_SIZE;
            for (i, &s) in pcm[start..].iter().enumerate() {
                self.fft_input[i] = s * self.hanning_window[i];
            }
        } else {
            let offset = FFT_SIZE - pcm.len();
            for (i, &s) in pcm.iter().enumerate() {
                self.fft_input[offset + i] = s * self.hanning_window[offset + i];
            }
        }

        if self
            .fft
            .process_with_scratch(&mut self.fft_input, &mut self.fft_output, &mut self.fft_scratch)
            .is_err()
        {
            return self.levels;
        }

        for (p, bin) in self.power_buf.iter_mut().zip(self.fft_output.iter()) {
            *p = bin.norm_sqr();
        }

        let normalizer = (FFT_SIZE as f32) / 4.0;
        let mut mags = [0.0f32; AUDIO_BANDS];

        // Compute RMS energy across bins in each band to eliminate noise spikes
        for (band_idx, &(bin_lo, bin_hi)) in self.bins.iter().enumerate() {
            let mut sum_sq = 0.0f32;
            let mut count = 0;
            for bin in bin_lo..bin_hi {
                if bin < self.power_buf.len() {
                    sum_sq += self.power_buf[bin];
                    count += 1;
                }
            }
            let rms = if count > 0 {
                (sum_sq / count as f32).sqrt() / normalizer
            } else {
                0.0
            };
            mags[band_idx] = rms * self.tilt[band_idx];
        }

        // Convert to decibels
        let mut max_db = -100.0f32;
        let mut dbs = [0.0f32; AUDIO_BANDS];
        for (i, &m) in mags.iter().enumerate() {
            let db = 20.0 * (m + 1e-9).log10();
            dbs[i] = db;
            if db > max_db {
                max_db = db;
            }
        }

        // Track global audio ceiling with fast attack & gradual release
        if max_db > self.global_peak_db {
            self.global_peak_db = max_db;
        } else {
            // Decay ceiling by ~8 dB per second
            self.global_peak_db = (self.global_peak_db - 8.0 * dt).max(-60.0);
        }

        // Fixed 38 dB perceptual dynamic window: sensitivity scales gain cleanly instead of
        // stretching the floor down to -63 dB when sensitivity is turned low!
        let dynamic_span = 38.0f32;
        let sens_gain = self.sensitivity.clamp(0.1, 5.0).sqrt();

        // Exponential decay factor scaled by dt and decay_speed
        let decay_factor = (-self.decay_speed * dt).exp().clamp(0.65, 0.96);
        if let Some(meters) = classic {
            meters.update(self, &dbs, max_db, dt, decay_factor);
        }
        let fast_decay = (-14. * dt).exp();
        let average_weight = 1. - (-5. * dt).exp();
        let mut bass_rise = 0.0_f32;
        let mut flux = 0.0_f32;

        for i in 0..AUDIO_BANDS {
            let db = dbs[i];

            // Per-band AGC: track per-band peak with gentle decay so mid/highs stay lively even with loud sub-bass
            if db > self.band_peak_db[i] {
                self.band_peak_db[i] = db;
            } else {
                self.band_peak_db[i] = (self.band_peak_db[i] - 12.0 * dt).max(self.global_peak_db - dynamic_span);
            }

            // Balanced target floor using both global and local band dynamics
            let floor_db = self.global_peak_db.max(self.band_peak_db[i] + 6.0) - dynamic_span;
            let raw_norm = ((db - floor_db) / dynamic_span).clamp(0.0, 1.0);
            let norm = (raw_norm * sens_gain).clamp(0.0, 1.0);

            let val = if max_db < -68.0 || norm < self.noise_gate {
                0.0
            } else {
                norm
            };

            // Measure attacks before meter smoothing. Work in amplitude relative
            // to each band's recent peak, with a floor to reject faint FFT leakage.
            let reference = self.band_peak_db[i].max(self.global_peak_db - 24.);
            let amplitude = if val > 0. {
                10.0_f32.powf((db - reference) / 20.).min(1.)
            } else {
                0.
            };
            let rise = (amplitude - self.recent[i]).max(0.);
            self.recent[i] += (amplitude - self.recent[i]) * average_weight;
            self.dynamics.bands[i] = (self.dynamics.bands[i] * fast_decay)
                .max((amplitude * 0.68 + rise * 0.85).min(1.));
            if i < 4 {
                bass_rise = bass_rise.max(rise);
            }
            flux += rise * rise;

            // Instant punch on transients (attack), smooth gravitational decay
            if val > self.levels[i] {
                self.levels[i] = val;
            } else {
                self.levels[i] = (self.levels[i] * decay_factor).max(val);
            }

            // Peak Hold ballistics
            if self.peak_hold_enabled {
                if self.levels[i] >= self.peaks[i] {
                    self.peaks[i] = self.levels[i];
                    self.peak_timers[i] = PEAK_HOLD_SECS;
                } else if self.peak_timers[i] > 0.0 {
                    self.peak_timers[i] -= dt;
                } else {
                    self.peaks[i] = (self.peaks[i] - PEAK_FALL_SPEED * dt).max(self.levels[i]);
                }
            } else {
                self.peaks[i] = 0.0;
            }
        }

        self.energy = self.levels.iter().sum::<f32>() / AUDIO_BANDS as f32;
        let raw_bass = self.levels[0..3].iter().copied().fold(0.0f32, f32::max);

        // Single source of truth for beat detection: when synced with ReactionAnalyzer,
        // use its sample-accurate Butterworth kick + tempo-locked detector instead of the legacy bass/flux heuristic.
        if self.external_features {
            self.dynamics.bands = self.features.bands;
            self.dynamics.hit = self.features.beat.max(self.features.kick);
            self.beat_detected = self.features.beat_hit || self.features.kick_hit;
        } else {
            // Standalone fallback (CLI / unit tests): tighten to genuine low-end kicks
            // with a 210ms refractory cooldown so vocals/cymbals don't trigger false beats.
            self.beat_cooldown = (self.beat_cooldown - dt).max(0.);
            let bass_jump = raw_bass > 0.38 && raw_bass - self.last_bass > 0.14;
            let strong_low_attack = bass_rise > 0.28 && raw_bass > 0.32;
            self.beat_detected = self.beat_cooldown == 0. && (bass_jump || strong_low_attack);
            self.last_attack = (bass_rise / 0.34).max((flux / 0.85).sqrt());
            if self.beat_detected {
                self.beat_cooldown = 0.21;
                self.dynamics.hit = 1.;
            } else {
                self.dynamics.hit *= (-9.5 * dt).exp();
            }
        }
        self.last_bass = raw_bass;

        self.bass = if raw_bass > self.bass {
            raw_bass
        } else {
            self.bass * decay_factor
        };

        // Keep rich features populated even when driven standalone (e.g. CLI or tests)
        // without a separate ReactionAnalyzer tap.
        if !self.external_features {
            self.populate_fallback_features(pcm, dt, (flux / 0.85).sqrt().clamp(0.0, 1.0));
        }

        self.levels
    }

    fn populate_fallback_features(&mut self, pcm: &[f32], dt: f32, flux_inst: f32) {
        let mut peak_abs = 0.0f32;
        let mut sum_sq = 0.0f32;
        for &s in pcm {
            peak_abs = peak_abs.max(s.abs());
            sum_sq += s * s;
        }
        let rms = if pcm.is_empty() {
            0.0
        } else {
            (sum_sq / pcm.len() as f32).sqrt()
        };
        let silence = (rms / 0.015).clamp(0.0, 1.0);
        let (centroid, flatness, tonality) = spectral_shape(&self.power_buf, &self.bin_freqs);
        let mut harm_sum = 0.0f32;
        let mut tot_sum = 0.0f32;
        let alpha = 1.0 - (-dt * 4.0).exp();
        for i in 0..AUDIO_BANDS {
            self.harm_ema[i] += (self.levels[i] - self.harm_ema[i]) * alpha;
            harm_sum += self.harm_ema[i];
            tot_sum += self.levels[i];
        }
        let mut chroma = [0.0f32; CHROMA_BINS];
        for &(k, pc, weight) in &self.chroma_map {
            chroma[pc as usize] += (1.0 + self.power_buf[k].sqrt() * 0.06).ln() * weight;
        }
        let max_c = chroma.iter().copied().fold(0.0f32, f32::max);
        if max_c > 0.02 {
            for v in &mut chroma {
                *v = (*v / max_c).clamp(0.0, 1.0);
            }
        }
        let (pitch, _) = dominant_pitch_angle(&chroma);
        let peak_in = |range: std::ops::Range<usize>| {
            self.dynamics.bands[range]
                .iter()
                .copied()
                .fold(0.0f32, f32::max)
        };
        let kick = if self.beat_detected {
            1.0
        } else {
            self.features.kick * (-dt / 0.092).exp()
        };
        let snap = (self.dynamics.hit * peak_in(8..12)).max(self.features.snap * (-dt / 0.076).exp());
        let sparkle =
            (self.dynamics.hit * peak_in(12..16)).max(self.features.sparkle * (-dt / 0.043).exp());
        let (bpm, beat_phase, beat_pulse, conf, bar_phase) =
            self.tempo.update(flux_inst, self.beat_detected, kick, dt);
        extract_waveform(
            pcm,
            self.sample_rate,
            &mut self.features.waveform,
            &mut self.features.waveform_quad,
        );
        let guitar = (peak_in(3..10) * (0.3 + 0.7 * tonality) * silence).clamp(0.0, 1.0);
        let vocal = (peak_in(5..10) * tonality * silence).clamp(0.0, 1.0);
        let beat = kick.max(0.2 * beat_pulse * conf * silence).clamp(0.0, 1.0);
        self.features.bands = self.dynamics.bands;
        self.features.bass = self.bass;
        self.features.mids = peak_in(4..9);
        self.features.highs = peak_in(11..16);
        self.features.kick = kick;
        self.features.snap = snap;
        self.features.sparkle = sparkle;
        self.features.beat = beat;
        self.features.guitar = guitar;
        self.features.vocal = vocal;
        self.features.kick_hit = self.beat_detected;
        self.features.snap_hit = self.beat_detected && peak_in(8..12) > 0.55;
        self.features.sparkle_hit = peak_in(12..16) > 0.72 && flux_inst > 0.55;
        self.features.beat_hit = self.beat_detected;
        self.features.guitar_hit = guitar > 0.5 && flux_inst > 0.35;
        self.features.sub_bass = peak_in(0..2);
        self.features.low_mids = peak_in(2..6);
        self.features.presence = peak_in(8..12);
        self.features.air = peak_in(13..16);
        self.features.centroid = centroid;
        self.features.flatness = flatness * silence;
        self.features.tonality = tonality * silence;
        self.features.harmonic = if tot_sum > 0.05 {
            (harm_sum / tot_sum * silence).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.features.percussive = (flux_inst * silence).max(snap * 0.6).clamp(0.0, 1.0);
        self.features.flux = flux_inst.max(self.features.flux * (-dt / 0.11).exp());
        self.features.rms = (rms * 3.8 * self.sensitivity.sqrt()).clamp(0.0, 1.0);
        self.features.crest = if rms > 0.004 {
            ((peak_abs / rms - 1.0) / 3.5).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.features.chroma = chroma;
        self.features.dominant_pitch = pitch;
        self.features.bpm = bpm;
        self.features.beat_phase = beat_phase;
        self.features.beat_pulse = beat_pulse;
        self.features.beat_confidence = conf;
        self.features.bar_phase = bar_phase;
    }

    pub fn levels(&self) -> [f32; AUDIO_BANDS] {
        self.levels
    }

    pub fn peaks(&self) -> [f32; AUDIO_BANDS] {
        self.peaks
    }
}


#[cfg(test)]
mod classic_tests {
    use super::*;

    #[test]
    fn classic_meters_keep_the_original_sensitivity_and_bass_edge() {
        let mut analyzer = SpectrumAnalyzer::new(48_000, 0.5);
        analyzer.global_peak_db = -12.;
        let mut classic = ClassicMeters::default();
        let mut bins = [-100.; AUDIO_BANDS];
        bins[1] = -12.;
        bins[7] = -50.;
        classic.update(&analyzer, &bins, -12., 1. / 60., 0.9);
        assert_eq!(classic.levels[1], 70. / 76.);
        assert_eq!(classic.levels[7], 0.5);
        assert!(classic.beat_detected);
        let initial = classic.bass;
        bins.fill(-100.);
        classic.update(&analyzer, &bins, -100., 1. / 60., 0.9);
        assert!(!classic.beat_detected);
        assert_eq!(classic.bass, initial * 0.9);
        assert_eq!(classic.peaks[1], initial);
        for _ in 0..20 {
            classic.update(&analyzer, &bins, -100., 1. / 60., 0.9);
        }
        assert!(classic.peaks[1] < initial && classic.peaks[1] > classic.levels[1]);
        analyzer.set_peak_hold(false);
        classic.update(&analyzer, &bins, -100., 1. / 60., 0.9);
        assert_eq!(classic.peaks, [0.; AUDIO_BANDS]);
    }

    #[test]
    fn restored_scenes_keep_fast_attacks_between_display_frames() {
        let mut analyzer = SpectrumAnalyzer::new(48_000, 0.6);
        analyzer.global_peak_db = -12.;
        let mut classic = ClassicMeters::default();
        let dt = 1. / 60.;
        let mut bins = [-100.; AUDIO_BANDS];
        bins[1] = -12.;
        for _ in 0..60 {
            classic.update(&analyzer, &bins, -12., dt, 0.96);
        }
        assert!(classic.dynamics.hit < 0.01);
        // A snare over sustained bass should reach the three scenes even
        // when the audio ball's bass threshold never fires again.
        bins[8..12].fill(-12.);
        classic.update(&analyzer, &bins, -12., dt, 0.96);
        assert!(!classic.bass_jump);
        assert!(classic.beat_detected);
        assert_eq!(classic.dynamics.hit, 1.);
        classic.update(&analyzer, &bins, -12., dt, 0.96);
        assert!(!classic.beat_detected);
        assert!(classic.dynamics.hit > 0.8);
    }

    #[test]
    fn classic_meters_do_not_change_the_current_audio_response() {
        let mut control = SpectrumAnalyzer::new(48_000, 1.);
        let mut shared = SpectrumAnalyzer::new(48_000, 1.);
        let mut classic = ClassicMeters::default();
        let mut input = [0.; FFT_SIZE];
        for amplitude in [0., 1., 0.4, 0.] {
            input[FFT_SIZE / 2] = amplitude;
            let expected = control.update_with_dt(&input, 1. / 60.);
            let actual = shared.update_with_meters(&input, 1. / 60., Some(&mut classic));
            assert_eq!(expected, actual);
            assert_eq!(shared.bass, control.bass);
            assert_eq!(shared.beat_detected, control.beat_detected);
            assert_eq!(shared.dynamics.bands, control.dynamics.bands);
        }
    }
}
