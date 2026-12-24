//! Short-window analysis for fullscreen motion. Keyboard meters and their
//! user-selected decay and frame rate stay independent of display timing.
use crate::AUDIO_BANDS;
use realfft::{num_complex::Complex32, RealFftPlanner, RealToComplex};
use std::sync::Arc;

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

#[derive(Default)]
struct Attack {
    previous: [f32; 4],
    mean: f32,
    deviation: f32,
    hold: f32,
    envelope: f32,
}

impl Attack {
    // Compare each frequency range to its own recent change in loudness.
    // A busy hi-hat must not mask a softer kick on the next subdivision.
    fn process(&mut self, bands: &[f32], dt: f32, spacing: f32, release: f32) -> f32 {
        // Positive spectral flux picks out a new note even when another bin
        // in the same range is already loud.
        let mut sum = 0.;
        let mut level = 0_f32;
        for (previous, &current) in self.previous.iter_mut().zip(bands) {
            sum += (current - *previous).max(0.).powi(2);
            level = level.max(current);
            *previous = current;
        }
        let rise = sum.sqrt() / (bands.len() as f32).sqrt();
        let threshold = 0.055 + self.mean + 1.6 * self.deviation;
        let weight = 1. - (-dt / 0.38).exp();
        self.deviation += ((rise - self.mean).abs() - self.deviation) * weight;
        self.mean += (rise - self.mean) * weight;
        self.hold = (self.hold - dt).max(0.);
        self.envelope *= (-dt / release).exp();
        if self.hold == 0. && rise > threshold && level > 0.15 {
            self.envelope = (0.35 + 1.65 * (rise - threshold) + 0.48 * level).min(1.);
            self.hold = spacing;
        }
        self.envelope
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
    filled: usize,
    hop: usize,
    dt: f32,
    gain: f32,
    gate: f32,
    peaks: [f32; AUDIO_BANDS],
    ceiling: f32,
    attacks: [Attack; 3],
    output: Reaction,
}

impl ReactionAnalyzer {
    pub fn new(rate: u32, sensitivity: f32, noise_gate: f32) -> Self {
        // ~21 ms window and 5 ms hops. Use the actual capture rate, including
        // 96 kHz devices. One FFT plan and reusable buffers per fullscreen session.
        let rate = rate.max(1);
        let n = ((rate / 64).clamp(256, 4096) as usize).next_power_of_two();
        let hop = n / 4;
        let fft = RealFftPlanner::new().plan_fft_forward(n);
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
        let window = (0..n)
            .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin().powi(2) * 4. / n as f32)
            .collect();
        Self {
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            samples: vec![0.; n],
            work: vec![0.; n],
            bins,
            filled: n - hop,
            hop,
            dt: hop as f32 / rate as f32,
            gain: sensitivity.clamp(0.1, 5.).sqrt(),
            gate: noise_gate.clamp(0., 0.4),
            peaks: [0.; AUDIO_BANDS],
            ceiling: 0.,
            attacks: Default::default(),
            output: Reaction::default(),
        }
    }

    pub fn reset(&mut self) {
        self.peaks.fill(0.);
        self.ceiling = 0.;
        self.samples.fill(0.);
        self.filled = self.samples.len() - self.hop;
        self.attacks = Default::default();
        self.output = Reaction::default();
    }

    /// Consume each sample once. Keep the strongest transient between display
    /// refreshes so that a short accent survives a slower monitor.
    pub fn process(&mut self, mut pcm: &[f32]) -> Reaction {
        let mut accents = [0_f32; 3];
        while !pcm.is_empty() {
            let count = pcm.len().min(self.samples.len() - self.filled);
            self.samples[self.filled..self.filled + count].copy_from_slice(&pcm[..count]);
            self.filled += count;
            pcm = &pcm[count..];
            if self.filled == self.samples.len() {
                self.analyze();
                accents[0] = accents[0].max(self.output.kick);
                accents[1] = accents[1].max(self.output.snap);
                accents[2] = accents[2].max(self.output.sparkle);
                self.samples.copy_within(self.hop.., 0);
                self.filled -= self.hop;
            }
        }
        Reaction {
            kick: self.output.kick.max(accents[0]),
            snap: self.output.snap.max(accents[1]),
            sparkle: self.output.sparkle.max(accents[2]),
            ..self.output
        }
    }

    fn analyze(&mut self) {
        for ((y, x), w) in self.work.iter_mut().zip(&self.samples).zip(&self.window) {
            *y = x * w;
        }
        self.fft
            .process_with_scratch(&mut self.work, &mut self.spectrum, &mut self.scratch)
            .unwrap();
        let mut raw = [0_f32; AUDIO_BANDS];
        for (bin, &band) in self.spectrum.iter().zip(&self.bins).skip(1) {
            raw[band] += bin.norm_sqr();
        }
        let dt = self.dt;
        self.ceiling *= (-dt * 1.3).exp();
        for v in &mut raw {
            *v = v.sqrt();
            self.ceiling = self.ceiling.max(*v);
        }
        let mut instant = [0_f32; AUDIO_BANDS];
        let floor = (self.ceiling * (0.018 + self.gate * 0.36)).max(0.0005);
        for i in 0..AUDIO_BANDS {
            self.peaks[i] = raw[i].max(self.peaks[i] * (-dt * 1.8).exp());
            let scale = self.peaks[i].max(self.ceiling * 0.16).max(0.003);
            instant[i] = ((raw[i] - floor) / scale * self.gain).clamp(0., 1.);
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
        // A partial cycle at the start of a kick leaks into adjacent bins.
        // Check the midrange share before per-band gain and follow sustained
        // tones more gently than the transient channels.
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
        self.output.kick = self.attacks[0].process(&instant[..3], dt, 0.098, 0.092);
        self.output.snap = self.attacks[1].process(&instant[8..12], dt, 0.066, 0.076);
        self.output.sparkle = self.attacks[2].process(&instant[12..], dt, 0.038, 0.043);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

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
            let mut last = [0.; 3];
            for chunk in samples.chunks(rate as usize / fps) {
                let r = analyzer.process(chunk);
                for (j, x) in [r.kick, r.snap, r.sparkle].into_iter().enumerate() {
                    if x > 0.52 && x > last[j] + 0.24 {
                        counts[j] += 1;
                    }
                    last[j] = x;
                }
            }
            assert_eq!(counts, [2, 2, 2], "{fps} fps");
        }
    }
}
