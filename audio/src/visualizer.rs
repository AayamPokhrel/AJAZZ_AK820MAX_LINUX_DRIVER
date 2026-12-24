use crate::reaction::WAVEFORM_LEN;
use crate::spectrum::{AUDIO_BANDS, ClassicMeters, SpectrumAnalyzer};
use ajazz_rgb::color::Color;
use ajazz_rgb::layout::{KEYS, TOTAL_LEDS};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

const TANK_W: usize = 30;
const TANK_H: usize = 12;
const TANK_CELLS: usize = TANK_W * TANK_H;
const SYNAPSE_POOL: usize = 24;

#[derive(Debug, Clone, Copy, Default)]
struct SynapsePulse {
    active: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: f32,
    life: f32,
    max_life: f32,
    band: usize,
    is_spark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualizerStyle {
    Spectrum,
    Pulse,
    Wave,
    Passion,
    Matrix,
    Snow,
    Voice,
    Stream,
    Pearls,
    Mountains,
    Cymatics,
    RippleTank,
    Aurora,
    Oscilloscope,
    Sonar,
    Synapse,
}

impl VisualizerStyle {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().replace(['-', '_', ' '], "").as_str() {
            "spectrum" | "bars" | "equalizer" => Some(Self::Spectrum),
            "pulse" | "beat" => Some(Self::Pulse),
            "wave" | "ripple" => Some(Self::Wave),
            "passion" | "rock" | "fire" => Some(Self::Passion),
            "matrix" | "rain" => Some(Self::Matrix),
            "snow" => Some(Self::Snow),
            "voice" => Some(Self::Voice),
            "stream" => Some(Self::Stream),
            "pearls" => Some(Self::Pearls),
            "mountains" => Some(Self::Mountains),
            "cymatics" | "chladni" | "resonance" => Some(Self::Cymatics),
            "rippletank" | "water" | "tank" | "shallowwater" => Some(Self::RippleTank),
            "aurora" | "magneticaurora" | "magnetic" | "plasma" | "northern" => Some(Self::Aurora),
            "oscilloscope" | "scope" | "waveform" | "crt" => Some(Self::Oscilloscope),
            "sonar" | "radar" | "turntable" | "beatsonar" => Some(Self::Sonar),
            "synapse" | "neural" | "fireflies" | "arcs" | "neuralsynapse" => Some(Self::Synapse),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Spectrum => "spectrum",
            Self::Pulse => "pulse",
            Self::Wave => "wave",
            Self::Passion => "passion",
            Self::Matrix => "matrix",
            Self::Snow => "snow",
            Self::Voice => "voice",
            Self::Stream => "stream",
            Self::Pearls => "pearls",
            Self::Mountains => "mountains",
            Self::Cymatics => "cymatics",
            Self::RippleTank => "ripple-tank",
            Self::Aurora => "aurora",
            Self::Oscilloscope => "oscilloscope",
            Self::Sonar => "sonar",
            Self::Synapse => "synapse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorPalette {
    StockClassic,
    CyberpunkNeon,
    ThermalFire,
    OceanicIce,
}

impl ColorPalette {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().replace(['-', '_', ' '], "").as_str() {
            "classic" | "stock" | "stockclassic" | "rainbow" => Some(Self::StockClassic),
            "cyberpunk" | "neon" | "cyberpunkneon" => Some(Self::CyberpunkNeon),
            "thermal" | "fire" | "thermalfire" | "heat" => Some(Self::ThermalFire),
            "oceanic" | "ice" | "oceanicice" | "water" => Some(Self::OceanicIce),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::StockClassic => "classic",
            Self::CyberpunkNeon => "cyberpunk",
            Self::ThermalFire => "thermal",
            Self::OceanicIce => "oceanic",
        }
    }

    /// Sample vertical gradient (0.0 = bottom, 1.0 = peak)
    pub fn sample(&self, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::StockClassic => {
                if t < 0.5 {
                    let factor = t * 2.0;
                    Color::new((factor * 255.0) as u8, 255, 0)
                } else {
                    let factor = (t - 0.5) * 2.0;
                    Color::new(255, ((1.0 - factor) * 255.0) as u8, 0)
                }
            }
            Self::CyberpunkNeon => {
                if t < 0.5 {
                    let f = t * 2.0;
                    Color::new(
                        ((1.0 - f) * 255.0) as u8,
                        (f * 229.0) as u8,
                        (128.0 + f * 127.0) as u8,
                    )
                } else {
                    let f = (t - 0.5) * 2.0;
                    Color::new((f * 157.0) as u8, ((1.0 - f) * 229.0) as u8, 255)
                }
            }
            Self::ThermalFire => {
                if t < 0.4 {
                    let f = t / 0.4;
                    Color::new((120.0 + f * 135.0) as u8, 0, 0)
                } else if t < 0.8 {
                    let f = (t - 0.4) / 0.4;
                    Color::new(255, (f * 180.0) as u8, 0)
                } else {
                    let f = (t - 0.8) / 0.2;
                    Color::new(255, (180.0 + f * 75.0) as u8, (f * 200.0) as u8)
                }
            }
            Self::OceanicIce => {
                if t < 0.5 {
                    let f = t * 2.0;
                    Color::new(0, (40.0 + f * 160.0) as u8, (100.0 + f * 155.0) as u8)
                } else {
                    let f = (t - 0.5) * 2.0;
                    Color::new((f * 180.0) as u8, (200.0 + f * 55.0) as u8, 255)
                }
            }
        }
    }

    pub fn peak_color(&self) -> Color {
        match self {
            Self::StockClassic => Color::new(255, 255, 255),
            Self::CyberpunkNeon => Color::new(255, 255, 255),
            Self::ThermalFire => Color::new(255, 255, 200),
            Self::OceanicIce => Color::new(230, 255, 255),
        }
    }

    pub fn band_color(&self, band: usize, height_t: f32) -> Color {
        match self {
            Self::StockClassic => {
                // 16-band gradient hues across keyboard
                let hue = (band as f32 / AUDIO_BANDS as f32 * 0.85 + 0.55) % 1.0;
                let brightness = 0.75 + 0.25 * height_t;
                Color::from_hsv(hue, 1.0, brightness)
            }
            _ => self.sample(height_t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneDirection {
    Horizontal,
    Vertical,
    Radial,
    Diagonal,
}

impl ZoneDirection {
    pub fn name(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Radial => "radial",
            Self::Diagonal => "diagonal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColorMode {
    Palette(ColorPalette),
    RandomPerKeyBeat,
    RandomPerKeyCycle,
    RandomPerKeyStatic,
    RandomZoneGradient { direction: ZoneDirection },
    CustomSingle(Color),
    CustomGradient { base: Color, peak: Color },
}

impl ColorMode {
    pub fn from_name(name: &str) -> Option<Self> {
        let clean = name.to_lowercase().replace(['-', '_', ' '], "");
        match clean.as_str() {
            "classic" | "stock" | "stockclassic" | "rainbow" => {
                Some(Self::Palette(ColorPalette::StockClassic))
            }
            "cyberpunk" | "neon" | "cyberpunkneon" => {
                Some(Self::Palette(ColorPalette::CyberpunkNeon))
            }
            "thermal" | "fire" | "thermalfire" | "heat" => {
                Some(Self::Palette(ColorPalette::ThermalFire))
            }
            "oceanic" | "ice" | "oceanicice" | "water" => {
                Some(Self::Palette(ColorPalette::OceanicIce))
            }
            "randomperkeybeat" | "perkeybeat" | "randombeat" | "beat" | "random-beat" => {
                Some(Self::RandomPerKeyBeat)
            }
            "randomperkeycycle" | "perkeycycle" | "randomcycle" | "flowing" | "cycle" | "random-cycle" => {
                Some(Self::RandomPerKeyCycle)
            }
            "randomperkeystatic" | "perkeystatic" | "mosaic" | "static" | "random-static" => {
                Some(Self::RandomPerKeyStatic)
            }
            "randomzonegradient" | "zonegradient" | "randomzone" | "horizontalzone" | "horizontal" => {
                Some(Self::RandomZoneGradient {
                    direction: ZoneDirection::Horizontal,
                })
            }
            "verticalzone" | "vertical" => Some(Self::RandomZoneGradient {
                direction: ZoneDirection::Vertical,
            }),
            "radialzone" | "radial" => Some(Self::RandomZoneGradient {
                direction: ZoneDirection::Radial,
            }),
            "diagonalzone" | "diagonal" => Some(Self::RandomZoneGradient {
                direction: ZoneDirection::Diagonal,
            }),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Palette(p) => p.name(),
            Self::RandomPerKeyBeat => "random-beat",
            Self::RandomPerKeyCycle => "random-cycle",
            Self::RandomPerKeyStatic => "random-static",
            Self::RandomZoneGradient { direction } => direction.name(),
            Self::CustomSingle(_) => "custom-single",
            Self::CustomGradient { .. } => "custom-gradient",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualizerConfig {
    pub style: VisualizerStyle,
    pub color_mode: ColorMode,
    pub sensitivity: f32,
    pub noise_gate: f32,
    pub decay_speed: f32,
    pub peak_hold: bool,
    pub fps: u32,
    pub morph_speed: f32,
}

impl Default for VisualizerConfig {
    fn default() -> Self {
        Self {
            style: VisualizerStyle::Spectrum,
            color_mode: ColorMode::Palette(ColorPalette::StockClassic),
            sensitivity: 1.2,
            noise_gate: 0.04,
            decay_speed: 2.8,
            peak_hold: true,
            fps: 60,
            morph_speed: 1.5,
        }
    }
}

// Pseudo-random helper to avoid external rand dependency
fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    x = x ^ (x >> 16);
    (x % 10000) as f32 / 10000.0
}

fn vibrant_hsv(hue: f32) -> Color {
    Color::from_hsv(hue % 1.0, 0.95, 1.0)
}

pub struct MusicRenderer {
    pub config: VisualizerConfig,
    bass_history: Vec<f32>,
    history_idx: usize,
    per_key_beat_colors: [Color; TOTAL_LEDS],
    per_key_was_active: [bool; TOTAL_LEDS],
    per_key_hues: [f32; TOTAL_LEDS],
    per_key_speeds: [f32; TOTAL_LEDS],
    static_mosaic: [Color; TOTAL_LEDS],
    zone_stops: [Color; 4],
    zone_target_stops: [Color; 4],
    rng_state: u32,
    total_time: f32,
    // State for physics & persistent visualizers (zero allocations per frame)
    tank_curr: [f32; TANK_CELLS],
    tank_prev: [f32; TANK_CELLS],
    tank_next: [f32; TANK_CELLS],
    tank_accum: f32,
    phosphor: [f32; TOTAL_LEDS],
    sonar_blips: [f32; TOTAL_LEDS],
    sonar_angle: f32,
    sonar_ring: f32,
    cymatic_mode: f32,
    cymatic_phase: f32,
    aurora_phase: f32,
    aurora_surge: f32,
    synapses: [SynapsePulse; SYNAPSE_POOL],
    synapse_glow: [f32; TOTAL_LEDS],
    synapse_peaks: [f32; TOTAL_LEDS],
    last_kick: f32,
    last_snap: f32,
    last_sparkle: f32,
}

impl MusicRenderer {
    pub fn new(style: VisualizerStyle, custom_color: Option<Color>) -> Self {
        let color_mode = if let Some(c) = custom_color {
            ColorMode::CustomGradient {
                base: c.scale(0.3),
                peak: c,
            }
        } else {
            ColorMode::Palette(ColorPalette::StockClassic)
        };

        let mut config = VisualizerConfig::default();
        config.style = style;
        config.color_mode = color_mode;

        Self::with_config(config)
    }

    pub fn with_config(config: VisualizerConfig) -> Self {
        let mut renderer = Self {
            config,
            bass_history: vec![0.0; 32],
            history_idx: 0,
            per_key_beat_colors: [Color::BLACK; TOTAL_LEDS],
            per_key_was_active: [false; TOTAL_LEDS],
            per_key_hues: [0.0; TOTAL_LEDS],
            per_key_speeds: [0.0; TOTAL_LEDS],
            static_mosaic: [Color::BLACK; TOTAL_LEDS],
            zone_stops: [Color::BLACK; 4],
            zone_target_stops: [Color::BLACK; 4],
            rng_state: 1337,
            total_time: 0.0,
            tank_curr: [0.0; TANK_CELLS],
            tank_prev: [0.0; TANK_CELLS],
            tank_next: [0.0; TANK_CELLS],
            tank_accum: 0.0,
            phosphor: [0.0; TOTAL_LEDS],
            sonar_blips: [0.0; TOTAL_LEDS],
            sonar_angle: 0.0,
            sonar_ring: 2.0,
            cymatic_mode: 0.0,
            cymatic_phase: 0.0,
            aurora_phase: 0.0,
            aurora_surge: 0.0,
            synapses: [SynapsePulse::default(); SYNAPSE_POOL],
            synapse_glow: [0.0; TOTAL_LEDS],
            synapse_peaks: [0.0; TOTAL_LEDS],
            last_kick: 0.0,
            last_snap: 0.0,
            last_sparkle: 0.0,
        };
        renderer.init_random_modes();
        renderer
    }

    fn next_rand(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng_state % 10000) as f32 / 10000.0
    }

    fn init_random_modes(&mut self) {
        for i in 0..TOTAL_LEDS {
            let h = pseudo_rand(i as u32 * 41 + 17);
            self.per_key_hues[i] = h;
            self.per_key_speeds[i] = 0.2 + 0.6 * pseudo_rand(i as u32 * 73 + 31);
            self.per_key_beat_colors[i] = vibrant_hsv(h);
            self.static_mosaic[i] = vibrant_hsv(pseudo_rand(i as u32 * 97 + 5));
        }

        self.zone_stops = [
            Color::new(255, 0, 128),  // Neon pink
            Color::new(140, 0, 255),  // Electric purple
            Color::new(0, 230, 255),  // Vivid cyan
            Color::new(255, 170, 0),  // Gold amber
        ];
        self.zone_target_stops = self.zone_stops;
    }

    /// Re-roll static mosaic colors for all keys
    pub fn reroll_mosaic(&mut self) {
        for i in 0..TOTAL_LEDS {
            let h = self.next_rand();
            self.static_mosaic[i] = vibrant_hsv(h);
        }
    }

    /// Shuffle multi-stop zone gradient colors immediately
    pub fn shuffle_zone_gradient(&mut self) {
        let base_hue = self.next_rand();
        for i in 0..4 {
            let h = (base_hue + (i as f32) * 0.28 + self.next_rand() * 0.08) % 1.0;
            self.zone_stops[i] = vibrant_hsv(h);
            let target_h = (h + 0.25 + self.next_rand() * 0.1) % 1.0;
            self.zone_target_stops[i] = vibrant_hsv(target_h);
        }
    }

    pub fn set_palette(&mut self, palette: ColorPalette) {
        self.config.color_mode = ColorMode::Palette(palette);
    }

    pub fn set_style(&mut self, style: VisualizerStyle) {
        self.config.style = style;
    }

    pub fn style(&self) -> VisualizerStyle {
        self.config.style
    }

    pub fn color_mode(&self) -> &ColorMode {
        &self.config.color_mode
    }

    pub fn set_color_mode(&mut self, mode: ColorMode) {
        self.config.color_mode = mode;
    }

    /// Smooth color interpolation across 4 multi-stop gradient zones
    fn sample_zone(&self, pos: f32) -> Color {
        let pos = pos.clamp(0.0, 1.0);
        let scaled = pos * 3.0;
        let idx = (scaled.floor() as usize).min(2);
        let f = scaled - idx as f32;
        let c1 = self.zone_stops[idx];
        let c2 = self.zone_stops[idx + 1];
        Color::new(
            (c1.r as f32 + (c2.r as f32 - c1.r as f32) * f) as u8,
            (c1.g as f32 + (c2.g as f32 - c1.g as f32) * f) as u8,
            (c1.b as f32 + (c2.b as f32 - c1.b as f32) * f) as u8,
        )
    }

    /// Decoupled color evaluator: maps key geometric & visualizer intensity to RGB color
    fn evaluate_key_color(
        &mut self,
        hw_idx: usize,
        stage_ratio: f32,
        intensity: f32,
        is_peak: bool,
        key_x: f32,
        key_y: f32,
        band: usize,
    ) -> Color {
        if intensity <= 0.01 && !is_peak {
            return Color::new(2, 4, 8); // Subtle ambient dark backlight
        }

        match &self.config.color_mode {
            ColorMode::Palette(p) => {
                if is_peak {
                    p.peak_color()
                } else if *p == ColorPalette::StockClassic {
                    p.band_color(band, stage_ratio).scale(intensity)
                } else {
                    p.sample(stage_ratio).scale(intensity)
                }
            }

            ColorMode::RandomPerKeyBeat => {
                if is_peak {
                    Color::new(255, 255, 255)
                } else {
                    let col = self.per_key_beat_colors[hw_idx.min(TOTAL_LEDS - 1)];
                    col.scale(intensity)
                }
            }

            ColorMode::RandomPerKeyCycle => {
                if is_peak {
                    Color::new(255, 255, 255)
                } else {
                    let hue = (self.per_key_hues[hw_idx.min(TOTAL_LEDS - 1)]
                        + self.total_time * self.per_key_speeds[hw_idx.min(TOTAL_LEDS - 1)])
                        % 1.0;
                    Color::from_hsv(hue, 0.95, intensity)
                }
            }

            ColorMode::RandomPerKeyStatic => {
                if is_peak {
                    Color::new(255, 255, 255)
                } else {
                    self.static_mosaic[hw_idx.min(TOTAL_LEDS - 1)].scale(intensity)
                }
            }

            ColorMode::RandomZoneGradient { direction } => {
                let pos = match direction {
                    ZoneDirection::Horizontal => ((key_x - 30.0) / 520.0).clamp(0.0, 1.0),
                    ZoneDirection::Vertical => (1.0 - (key_y - 40.0) / 180.0).clamp(0.0, 1.0),
                    ZoneDirection::Radial => {
                        let dx = (key_x - 295.0) / 265.0;
                        let dy = (key_y - 130.0) / 90.0;
                        (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0)
                    }
                    ZoneDirection::Diagonal => {
                        let nx = ((key_x - 30.0) / 520.0).clamp(0.0, 1.0);
                        let ny = (1.0 - (key_y - 40.0) / 180.0).clamp(0.0, 1.0);
                        ((nx + ny) * 0.5).clamp(0.0, 1.0)
                    }
                };

                if is_peak {
                    Color::new(255, 255, 255)
                } else {
                    self.sample_zone(pos).scale(intensity)
                }
            }

            ColorMode::CustomSingle(c) => {
                if is_peak {
                    Color::new(255, 255, 255)
                } else {
                    c.scale(intensity)
                }
            }

            ColorMode::CustomGradient { base, peak } => {
                if is_peak {
                    *peak
                } else {
                    let r = (base.r as f32 + (peak.r as f32 - base.r as f32) * stage_ratio) as u8;
                    let g = (base.g as f32 + (peak.g as f32 - base.g as f32) * stage_ratio) as u8;
                    let b = (base.b as f32 + (peak.b as f32 - base.b as f32) * stage_ratio) as u8;
                    Color::new(r, g, b).scale(intensity)
                }
            }
        }
    }

    fn advance_colors(&mut self, dt: f32, beat: bool, history_value: f32) {
        self.total_time += dt;
        self.bass_history[self.history_idx] = history_value;
        self.history_idx = (self.history_idx + 1) % self.bass_history.len();

        // 1. Beat-triggered per-key color reroll
        if beat {
            let base_h = self.next_rand();
            for i in 0..TOTAL_LEDS {
                if self.next_rand() < 0.65 {
                    let h = (base_h + self.next_rand() * 0.6) % 1.0;
                    self.per_key_beat_colors[i] = vibrant_hsv(h);
                }
            }
        }

        // 2. Zone Gradient continuous morphing & beat rotation
        let morph_rate = (self.config.morph_speed * dt).clamp(0.01, 0.4);
        for i in 0..4 {
            let cur = self.zone_stops[i];
            let tgt = self.zone_target_stops[i];
            self.zone_stops[i] = Color::new(
                (cur.r as f32 + (tgt.r as f32 - cur.r as f32) * morph_rate) as u8,
                (cur.g as f32 + (tgt.g as f32 - cur.g as f32) * morph_rate) as u8,
                (cur.b as f32 + (tgt.b as f32 - cur.b as f32) * morph_rate) as u8,
            );
        }

        if beat {
            // Strong beat: roll next targets
            let shift = self.next_rand();
            for i in 0..4 {
                let h = (shift + (i as f32) * 0.25) % 1.0;
                self.zone_target_stops[i] = vibrant_hsv(h);
            }
        }
    }

    /// Rebuild the RGB input used by the first Silk, Horizon and Warp scenes.
    /// Run on a separate renderer so beat rerolls never alter the live LED sequence.
    pub fn render_classic(&mut self, meters: &ClassicMeters, dt: f32) -> [Color; TOTAL_LEDS] {
        self.advance_colors(dt, meters.beat_detected, meters.bass);
        let mut frame = [Color::BLACK; TOTAL_LEDS];
        for key in KEYS {
            let i = key.hw_idx;
            if i >= TOTAL_LEDS {
                continue;
            }
            let x = key.rect.center_x();
            let y = key.rect.center_y();
            let band = ((key.audio_band as f32 / 9.) * (AUDIO_BANDS - 1) as f32).round() as usize;
            let level = meters.levels[band];
            let stage = key.stage as f32 / 5.;
            let (position, intensity, peak, color_band) = match self.config.style {
                VisualizerStyle::Pulse => {
                    let energy = (0.05 + 0.95 * meters.bass.powf(1.4)).clamp(0., 1.);
                    let (cx, cy) = (x - 295., y - 130.);
                    let dist = (cx * cx + cy * cy).sqrt() / 250.;
                    let radius = energy * 1.25;
                    let edge = dist <= radius && (dist - radius).abs() < 0.12;
                    (
                        1. - dist.min(1.),
                        1. - (dist / radius).clamp(0., 1.),
                        edge && meters.beat_detected,
                        0,
                    )
                }
                VisualizerStyle::Wave => {
                    let u = ((x - 30.) / 520.).clamp(0., 1.);
                    let count = self.bass_history.len();
                    let offset = (u * (count as f32 - 1.)) as usize;
                    let val = self.bass_history[(self.history_idx + count - 1 - offset) % count];
                    let height = (1. - (y - 40.) / 180.).clamp(0., 1.);
                    let lit = height <= val * 1.15;
                    let intensity = if lit { val.clamp(0., 1.) } else { 0. };
                    (
                        height,
                        intensity,
                        lit && (height - val).abs() < 0.10,
                        (u * 15.) as usize,
                    )
                }
                VisualizerStyle::Passion => {
                    let wave = (self.total_time * 6. + key.col as f32 * 0.8).sin() * 0.15;
                    let flame = (level * 1.35 - (y - 40.) / 180. * 0.35 + wave).clamp(0., 1.);
                    (
                        flame,
                        if flame > 0.12 { flame } else { 0. },
                        flame > 0.88,
                        band,
                    )
                }
                VisualizerStyle::Matrix => {
                    let phase = (self.total_time * 7.5 + band as f32 * 1.6).fract();
                    let dist = (stage - (1. - phase)).abs();
                    let lit = dist < 0.24 && level > 0.08;
                    let intensity = if lit { (1. - dist / 0.24) * level } else { 0. };
                    (stage, intensity, lit && dist < 0.08, band)
                }
                // Styles introduced later use the original default spectrum,
                // retaining the user's color mode and bass-triggered changes.
                _ => {
                    let peak = meters.peaks[band];
                    let marker = (stage - (peak * 5.).round() / 5.).abs() < 0.12 && peak > 0.08;
                    if stage <= level * 1.05 {
                        (stage, (stage * 0.3 + 0.70).clamp(0., 1.), false, band)
                    } else {
                        (stage, if marker { 1. } else { 0. }, marker, band)
                    }
                }
            };
            // Re-lit keys consumed a random hue even in non-random modes.
            let active = intensity > 0.05;
            if active && !self.per_key_was_active[i] {
                self.per_key_beat_colors[i] = vibrant_hsv(self.next_rand());
            }
            self.per_key_was_active[i] = active;
            frame[i] = self.evaluate_key_color(i, position, intensity, peak, x, y, color_band);
        }
        frame
    }

    /// Render a full 108-LED frame based on decoupled (Style, ColorMode) computation
    pub fn render(&mut self, analyzer: &SpectrumAnalyzer, dt: f32) -> [Color; TOTAL_LEDS] {
        let mut frame = [Color::BLACK; TOTAL_LEDS];
        let levels = analyzer.levels();
        let peaks = analyzer.peaks();
        let f = analyzer.features;
        let beat = analyzer.beat_detected || f.beat_hit;
        let primary_beat = f.beat.max(f.kick);
        let guitar = f.guitar;
        let vocal = f.vocal;
        self.advance_colors(
            dt,
            beat,
            (primary_beat * 0.72 + analyzer.bass * 0.45).min(1.0),
        );

        // Map the 16 frequency bands to 10 keyboard column bands
        let map_band = |col: usize| -> usize {
            ((col as f32 / 9.0) * (AUDIO_BANDS as f32 - 1.0)).round() as usize
        };

        // 3. Compute (intensity, is_peak) per key based on active visualizer style
        match self.config.style {
            VisualizerStyle::Spectrum => {
                for key in KEYS {
                    if key.hw_idx >= TOTAL_LEDS {
                        continue;
                    }
                    let band = map_band(key.audio_band);
                    let level = levels[band.min(AUDIO_BANDS - 1)];
                    let peak = peaks[band.min(AUDIO_BANDS - 1)];
                    let center_x = 1.0 - (((key.rect.center_x() - 295.0) / 260.0).abs()).min(1.0);
                    // Beat drives bass columns hard; guitar lifts harmonic mid/upper-mid; vocal crowns upper center only when significant.
                    let layer_boost = match band {
                        0..=3 => primary_beat * 0.28,
                        4..=10 => guitar * 0.22 + vocal * center_x * 0.28,
                        _ => vocal * center_x * 0.24,
                    };
                    let height = (level * 0.92 + layer_boost).clamp(0.0, 1.0);

                    let stage_ratio = (key.stage as f32) / 5.0;
                    let peak_ratio = (peak * 5.0).round() / 5.0;

                    let (intensity, is_peak) = if stage_ratio <= height * 1.04 && height > 0.04 {
                        let factor = (stage_ratio * 0.3 + 0.68 + primary_beat * 0.16).clamp(0.0, 1.0);
                        (factor, vocal > 0.35 && key.row <= 1 && center_x > 0.55)
                    } else if (stage_ratio - peak_ratio).abs() < 0.12 && peak > 0.08 {
                        (1.0, true)
                    } else {
                        (0.0, false)
                    };

                    // Detect transition from unlit to lit for RandomPerKeyBeat
                    let is_active = intensity > 0.05;
                    if is_active && !self.per_key_was_active[key.hw_idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[key.hw_idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[key.hw_idx] = is_active;

                    frame[key.hw_idx] = self.evaluate_key_color(
                        key.hw_idx,
                        stage_ratio,
                        intensity,
                        is_peak,
                        key.rect.center_x(),
                        key.rect.center_y(),
                        band,
                    );
                }
            }

            VisualizerStyle::Pulse => {
                // Tier 1 Beat dominates radial slam; guitar maintains harmonic core halo;
                // significant vocals ignite the pure inner jewel.
                let energy = (0.04 + 0.88 * primary_beat.powf(1.05) + 0.22 * guitar + 0.16 * vocal)
                    .clamp(0.0, 1.0);
                for key in KEYS {
                    if key.hw_idx >= TOTAL_LEDS {
                        continue;
                    }
                    let cx = key.rect.center_x() - 295.0;
                    let cy = key.rect.center_y() - 130.0;
                    let dist = (cx * cx + cy * cy).sqrt() / 250.0;
                    let radius = energy * 1.28;

                    let guitar_ring =
                        guitar * (-(dist - (0.38 + 0.36 * guitar)).powi(2) * 34.0).exp() * 0.65;
                    let vocal_core = vocal * (-(dist * dist) * 9.0).exp();

                    let (intensity, is_peak) = if dist <= radius {
                        let t_grad = 1.0 - (dist / radius).clamp(0.0, 1.0);
                        let beat_wave = (t_grad * (0.45 + 0.55 * primary_beat) + guitar_ring + vocal_core).clamp(0.0, 1.0);
                        let is_edge = (dist - radius).abs() < 0.12 && beat;
                        (beat_wave, is_edge || (vocal_core > 0.55 && vocal > 0.4))
                    } else if guitar_ring > 0.08 {
                        (guitar_ring.min(1.0), false)
                    } else {
                        (0.0, false)
                    };

                    let is_active = intensity > 0.05;
                    if is_active && !self.per_key_was_active[key.hw_idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[key.hw_idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[key.hw_idx] = is_active;

                    frame[key.hw_idx] = self.evaluate_key_color(
                        key.hw_idx,
                        1.0 - dist.min(1.0),
                        intensity,
                        is_peak,
                        key.rect.center_x(),
                        key.rect.center_y(),
                        0,
                    );
                }
            }

            VisualizerStyle::Wave => {
                let count = self.bass_history.len();
                for key in KEYS {
                    if key.hw_idx >= TOTAL_LEDS {
                        continue;
                    }
                    let norm_x = ((key.rect.center_x() - 30.0) / 520.0).clamp(0.0, 1.0);
                    let hist_offset = (norm_x * (count as f32 - 1.0)) as usize;
                    let idx = (self.history_idx + count - 1 - hist_offset) % count;
                    let val = self.bass_history[idx];

                    let norm_y = (key.rect.center_y() - 40.0) / 180.0;
                    let height = (1.0 - norm_y).clamp(0.0, 1.0);

                    let (intensity, is_peak) = if height <= val * 1.15 {
                        (val.clamp(0.0, 1.0), (height - val).abs() < 0.10)
                    } else {
                        (0.0, false)
                    };

                    let is_active = intensity > 0.05;
                    if is_active && !self.per_key_was_active[key.hw_idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[key.hw_idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[key.hw_idx] = is_active;

                    frame[key.hw_idx] = self.evaluate_key_color(
                        key.hw_idx,
                        height,
                        intensity,
                        is_peak,
                        key.rect.center_x(),
                        key.rect.center_y(),
                        (norm_x * 15.0) as usize,
                    );
                }
            }

            VisualizerStyle::Passion => {
                // Smart layered flame:
                // 1) Beat surges the entire blaze height & brightness cleanly.
                // 2) Guitar sustains warm midrange rolling waves across columns.
                // 3) Significant vocals crown the upper center ember peaks without clutter.
                let quiet = (analyzer.energy * 3.5 + primary_beat * 2.5 + guitar * 2.0 + vocal * 2.0)
                    .clamp(0.0, 1.0);
                for key in KEYS {
                    if key.hw_idx >= TOTAL_LEDS {
                        continue;
                    }
                    let band = map_band(key.audio_band);
                    let level = levels[band.min(AUDIO_BANDS - 1)];
                    let norm_x = ((key.rect.center_x() - 42.0) / 508.0).clamp(0.0, 1.0);
                    let norm_y = (key.rect.center_y() - 40.0) / 180.0;
                    let center_bell = (-(norm_x - 0.5).powi(2) * 14.0).exp();
                    let wave = (self.total_time * (5.0 + 3.5 * guitar) + key.col as f32 * 0.75).sin()
                        * (0.06 + 0.12 * guitar);
                    let beat_surge = primary_beat * (0.48 + 0.25 * (1.0 - norm_y));
                    let guitar_body = guitar * 0.52 * (0.55 + 0.45 * level);
                    let vocal_crown = vocal * center_bell * (1.0 - norm_y * 0.65) * 0.65;
                    let flame = ((0.30 * level + beat_surge + guitar_body + vocal_crown + wave - norm_y * 0.42)
                        * quiet)
                        .clamp(0.0, 1.0);

                    let (intensity, is_peak) = if flame > 0.10 {
                        let v_spark = vocal > 0.38 && center_bell > 0.55 && norm_y < 0.35;
                        (flame, (beat && flame > 0.76) || v_spark)
                    } else {
                        (0.0, false)
                    };

                    let is_active = intensity > 0.05;
                    if is_active && !self.per_key_was_active[key.hw_idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[key.hw_idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[key.hw_idx] = is_active;

                    frame[key.hw_idx] = self.evaluate_key_color(
                        key.hw_idx,
                        flame,
                        intensity,
                        is_peak,
                        key.rect.center_x(),
                        key.rect.center_y(),
                        band,
                    );
                }
            }

            VisualizerStyle::Snow | VisualizerStyle::Voice | VisualizerStyle::Stream
            | VisualizerStyle::Pearls | VisualizerStyle::Mountains => {
                for key in KEYS {
                    let x = ((key.rect.center_x() - 42.) / 508.).clamp(0., 1.);
                    let y = key.row as f32 / 5.;
                    let band = map_band(key.audio_band);
                    let level = levels[band].clamp(0., 1.);
                    let seed = (key.hw_idx as f32 * 0.618034).fract();
                    let t = self.total_time;
                    let center_bell = (-((x - 0.5) * 2.2).powi(2)).exp();
                    let intensity = match self.config.style {
                        VisualizerStyle::Snow => {
                            let phase = (seed + t * (0.4 + y * 0.25 + guitar * 0.2)).fract();
                            (1. - phase).powi(3) * (level * 1.4 + primary_beat * 1.2 + vocal * center_bell * 0.8)
                        }
                        VisualizerStyle::Voice => {
                            // Tier 3 Vocal-first center field (dark & calm unless vocal is significant,
                            // with restrained beat rim & guitar shimmer).
                            let spread = vocal * 0.92 + guitar * 0.20 + primary_beat * 0.26 * (1.0 - center_bell);
                            let reach = ((spread - (x - 0.5).abs() * 1.55) * 5.2).clamp(0., 1.);
                            reach * (0.58 + 0.42 * (y * 6. + t * 5.).cos().abs()) + vocal * center_bell * 0.45
                        }
                        VisualizerStyle::Stream => {
                            let offset = (x * (self.bass_history.len() - 1) as f32) as usize;
                            let index = (self.history_idx + self.bass_history.len() - 1 - offset) % self.bass_history.len();
                            let energy = (self.bass_history[index] * 0.8 + guitar * 0.45 + level * 0.35).min(1.0);
                            let path = 0.5 + (t * 4. - x * 8.).sin() * energy * 0.45;
                            let river = (1. - (y - path).abs() * 3.).max(0.) * energy * 1.4;
                            river + vocal * center_bell * (1.0 - (y - 0.5).abs() * 2.0).max(0.0) * 0.55
                        }
                        VisualizerStyle::Pearls => {
                            let bounce = (x * 9. + t * (4.2 + 2.5 * guitar)).sin().abs();
                            let height = 1. - bounce * (peaks[band].max(level) * 0.7 + primary_beat * 0.4 + guitar * 0.3).min(1.0);
                            let glow = (1. - (y - height).abs() * 4.).max(0.);
                            glow * (level * 1.2 + primary_beat * 0.9 + guitar * 0.5 + vocal * center_bell * 0.6)
                        }
                        _ => {
                            let center_band = map_band(((x - 0.5).abs() * 18.).round() as usize);
                            let height = (levels[center_band] * 0.65 + guitar * 0.42) * (1. - (x - 0.5).abs())
                                + primary_beat * 0.38
                                + vocal * center_bell * 0.45;
                            ((height - (1. - y) * 0.8) * 3.).max(0.)
                        }
                    }.clamp(0., 1.);
                    let idx = key.hw_idx;
                    let active = intensity > 0.05;
                    if active && !self.per_key_was_active[idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[idx] = active;
                    frame[idx] = self.evaluate_key_color(idx, 1. - y, intensity, intensity > 0.94 && beat,
                        key.rect.center_x(), key.rect.center_y(), band);
                }
            }
            VisualizerStyle::Matrix => {
                for key in KEYS {
                    if key.hw_idx >= TOTAL_LEDS {
                        continue;
                    }
                    let band = map_band(key.audio_band);
                    let level = levels[band.min(AUDIO_BANDS - 1)];
                    let stage_ratio = (key.stage as f32) / 5.0;

                    let drop_phase = (self.total_time * 7.5 + (band as f32) * 1.6).fract();
                    let drop_dist = (stage_ratio - (1.0 - drop_phase)).abs();

                    let (intensity, is_peak) = if drop_dist < 0.24 && level > 0.08 {
                        let factor = (1.0 - drop_dist / 0.24) * level;
                        (factor, drop_dist < 0.08)
                    } else {
                        (0.0, false)
                    };

                    let is_active = intensity > 0.05;
                    if is_active && !self.per_key_was_active[key.hw_idx] {
                        let h = self.next_rand();
                        self.per_key_beat_colors[key.hw_idx] = vibrant_hsv(h);
                    }
                    self.per_key_was_active[key.hw_idx] = is_active;

                    frame[key.hw_idx] = self.evaluate_key_color(
                        key.hw_idx,
                        stage_ratio,
                        intensity,
                        is_peak,
                        key.rect.center_x(),
                        key.rect.center_y(),
                        band,
                    );
                }
            }

            VisualizerStyle::Cymatics => self.render_cymatics(&mut frame, analyzer, dt, map_band),
            VisualizerStyle::RippleTank => {
                self.render_ripple_tank(&mut frame, analyzer, dt, map_band)
            }
            VisualizerStyle::Aurora => self.render_aurora(&mut frame, analyzer, dt, map_band),
            VisualizerStyle::Oscilloscope => {
                self.render_oscilloscope(&mut frame, analyzer, dt, map_band)
            }
            VisualizerStyle::Sonar => self.render_sonar(&mut frame, analyzer, dt, map_band),
            VisualizerStyle::Synapse => self.render_synapse(&mut frame, analyzer, dt, map_band),
        }

        let f = &analyzer.features;
        self.last_kick = f.kick;
        self.last_snap = f.snap;
        self.last_sparkle = f.sparkle;
        frame
    }

    fn key_norm(cx: f32, cy: f32) -> (f32, f32) {
        (
            ((cx - 46.0) / 508.0).clamp(0.0, 1.0),
            ((cy - 58.0) / 179.0).clamp(0.0, 1.0),
        )
    }

    /// Update beat-reactive color transitions and apply perceptual brightness shaping.
    fn paint_key(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        hw_idx: usize,
        stage_ratio: f32,
        intensity: f32,
        is_peak: bool,
        cx: f32,
        cy: f32,
        band: usize,
    ) {
        let clamped = intensity.clamp(0.0, 1.0);
        // Subtle perceptual curve keeps quiet ripples luminous and peaks razor punchy on SMD LEDs.
        let shaped = if clamped > 0.01 {
            clamped.powf(0.86)
        } else {
            0.0
        };
        let active = shaped > 0.05;
        if active && !self.per_key_was_active[hw_idx] {
            let h = self.next_rand();
            self.per_key_beat_colors[hw_idx] = vibrant_hsv(h);
        }
        self.per_key_was_active[hw_idx] = active;
        frame[hw_idx] =
            self.evaluate_key_color(hw_idx, stage_ratio, shaped, is_peak, cx, cy, band);
    }

    /// Acoustic Chladni standing-wave plate: Beat radial pulse -> Guitar harmonics -> Gated Vocal center ring.
    fn render_cymatics(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let beat = f.beat.max(f.kick);
        let guitar = f.guitar;
        let vocal = f.vocal;
        let snap = f.snap;
        let sparkle = f.sparkle;
        let energy = (0.50 * beat + 0.35 * guitar + 0.15 * vocal)
            .max(analyzer.energy * 0.5)
            .clamp(0.0, 1.0);
        let tonality = f.tonality.clamp(0.0, 1.0);

        const MODES: [(f32, f32); 6] = [
            (2.0, 1.0),
            (3.0, 1.0),
            (3.0, 2.0),
            (4.0, 1.0),
            (4.0, 2.0),
            (5.0, 2.0),
        ];
        let target_mode = (f.dominant_pitch * 5.99).clamp(0.0, 5.0);
        let mode_blend = 1.0 - (-dt * (2.5 + 4.0 * guitar)).exp();
        self.cymatic_mode += (target_mode - self.cymatic_mode) * mode_blend;
        self.cymatic_phase += dt * (0.22 + 2.8 * guitar + 3.4 * beat);

        let idx0 = (self.cymatic_mode.floor() as usize).min(MODES.len() - 2);
        let frac = self.cymatic_mode - idx0 as f32;
        let m = MODES[idx0].0 + (MODES[idx0 + 1].0 - MODES[idx0].0) * frac;
        let n = MODES[idx0].1 + (MODES[idx0 + 1].1 - MODES[idx0].1) * frac;

        let mix_a = self.cymatic_phase.cos() * (0.65 + 0.35 * guitar);
        let mix_b = self.cymatic_phase.sin() * (0.65 + 0.35 * beat);
        let sharpness = 2.6 + 2.4 * tonality + 1.8 * snap + 1.5 * vocal;
        let silent_gate = (beat * 3.0 + guitar * 2.5 + vocal * 2.0 + snap * 1.8 + sparkle * 1.5).clamp(0.0, 1.0);

        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let (nx, ny) = Self::key_norm(cx, cy);
            let ux = (nx - 0.5) * 2.0;
            let uy = (ny - 0.5) * 2.0;
            let r = (ux * ux + uy * uy).sqrt();
            let band = map_band(key.audio_band);

            let z = mix_a * (n * PI * ux * 0.5).cos() * (m * PI * uy * 0.5).cos()
                - mix_b * (m * PI * ux * 0.5).cos() * (n * PI * uy * 0.5).cos()
                + 0.45 * beat * (r * 7.5 - self.cymatic_phase * 2.4).cos();
            let nodal = (-(z.abs() * sharpness).powi(2)).exp();
            let antinode = (z.abs() * 0.85).clamp(0.0, 1.0) * (0.18 + 0.82 * guitar);
            let vocal_halo = vocal * (-((r - 0.38).powi(2)) * 16.0).exp() * 0.85;
            let snap_ring =
                snap * (-(r - (1.0 - snap) * 1.25).powi(2) * 24.0).exp() * 0.85;
            let shimmer = sparkle
                * (0.5 + 0.5 * (key.hw_idx as f32 * 2.1 + self.total_time * 18.0).sin())
                * (1.0 - nodal * 0.4);

            let intensity =
                ((nodal * (0.36 + 0.72 * energy + 0.58 * beat) + antinode * 0.38 + vocal_halo + snap_ring + shimmer * 0.45)
                    * silent_gate)
                    .clamp(0.0, 1.0);
            let is_peak = (nodal > 0.85 && beat > 0.48)
                || (vocal > 0.42 && vocal_halo > 0.48)
                || (shimmer > 0.62 && sparkle > 0.60);
            let stage = (nodal * 0.65 + (1.0 - r.min(1.0)) * 0.35).clamp(0.0, 1.0);
            self.paint_key(frame, key.hw_idx, stage, intensity, is_peak, cx, cy, band);
        }
    }

    /// Real 30x12 shallow-water wave equation: Beat boulder drops -> Guitar chord ripples -> Vocal surface halo.
    fn render_ripple_tank(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let kick_rise = f.beat_hit || f.kick_hit || analyzer.beat_detected;
        let guitar_rise = f.guitar_hit;
        let snap_rise = f.snap_hit;
        let sparkle_rise = f.sparkle_hit;

        let idx = |x: usize, y: usize| y * TANK_W + x;

        if kick_rise {
            let cx = if f.bar_phase < 0.5 { 10.0 } else { 19.0 }
                + (self.next_rand() - 0.5) * 4.0;
            let cy = 5.5 + (self.next_rand() - 0.5) * 2.5;
            let amp = 0.95 + 0.95 * f.beat.max(f.kick);
            for y in 1..TANK_H - 1 {
                for x in 1..TANK_W - 1 {
                    let d2 = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
                    if d2 < 12.0 {
                        self.tank_curr[idx(x, y)] += amp * (-d2 / 3.8).exp();
                    }
                }
            }
        }

        // Guitar plucks inject harmonic dipole droplets; sustained chords maintain standing shimmer.
        if guitar_rise {
            let x = 5 + (self.next_rand() * (TANK_W - 10) as f32) as usize;
            let y = 2 + (self.next_rand() * (TANK_H - 4) as f32) as usize;
            self.tank_curr[idx(x, y)] += 0.65 + 0.6 * f.guitar;
        } else if f.guitar > 0.16 {
            let osc = (self.total_time * 9.0).sin() * f.guitar * 0.24;
            self.tank_curr[idx(8, 6)] += osc;
            self.tank_curr[idx(21, 5)] -= osc;
        }

        if snap_rise {
            let row = (4 + (self.next_rand() * 4.0) as usize).min(TANK_H - 2);
            let amp = 0.65 + 0.6 * f.snap;
            for x in 2..TANK_W - 2 {
                let taper = (PI * x as f32 / (TANK_W - 1) as f32).sin();
                self.tank_curr[idx(x, row)] += amp * taper;
            }
        }

        if sparkle_rise {
            let drops = 1 + (f.sparkle * 2.0) as usize;
            for _ in 0..drops {
                let x = 2 + (self.next_rand() * (TANK_W - 4) as f32) as usize;
                let y = 1 + (self.next_rand() * (TANK_H / 2) as f32) as usize;
                self.tank_curr[idx(x, y)] += 0.65 + 0.45 * f.sparkle;
            }
        }

        self.tank_accum = (self.tank_accum + dt).min(0.08);
        const STEP: f32 = 1.0 / 60.0;
        let energy = f.beat.max(f.guitar).max(f.vocal);
        let damping = 0.915 + 0.045 * energy.clamp(0.0, 1.0);
        while self.tank_accum >= STEP {
            self.tank_accum -= STEP;
            for y in 1..TANK_H - 1 {
                for x in 1..TANK_W - 1 {
                    let avg = (self.tank_curr[idx(x - 1, y)]
                        + self.tank_curr[idx(x + 1, y)]
                        + self.tank_curr[idx(x, y - 1)]
                        + self.tank_curr[idx(x, y + 1)])
                        * 0.5;
                    let val = (avg - self.tank_prev[idx(x, y)]) * damping;
                    self.tank_next[idx(x, y)] = val.clamp(-2.5, 2.5);
                }
            }
            for x in 0..TANK_W {
                self.tank_next[idx(x, 0)] = self.tank_next[idx(x, 1)] * 0.65;
                self.tank_next[idx(x, TANK_H - 1)] = self.tank_next[idx(x, TANK_H - 2)] * 0.65;
            }
            for y in 0..TANK_H {
                self.tank_next[idx(0, y)] = self.tank_next[idx(1, y)] * 0.65;
                self.tank_next[idx(TANK_W - 1, y)] = self.tank_next[idx(TANK_W - 2, y)] * 0.65;
            }
            self.tank_prev = self.tank_curr;
            self.tank_curr = self.tank_next;
        }

        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let (nx, ny) = Self::key_norm(cx, cy);
            let gx = nx * (TANK_W - 1) as f32;
            let gy = ny * (TANK_H - 1) as f32;
            let x0 = (gx.floor() as usize).min(TANK_W - 2);
            let y0 = (gy.floor() as usize).min(TANK_H - 2);
            let fx = gx - x0 as f32;
            let fy = gy - y0 as f32;
            let h00 = self.tank_curr[idx(x0, y0)];
            let h10 = self.tank_curr[idx(x0 + 1, y0)];
            let h01 = self.tank_curr[idx(x0, y0 + 1)];
            let h11 = self.tank_curr[idx(x0 + 1, y0 + 1)];
            let h = (h00 * (1.0 - fx) + h10 * fx) * (1.0 - fy)
                + (h01 * (1.0 - fx) + h11 * fx) * fy;

            let crest = h.clamp(0.0, 1.0);
            let trough = (-h).clamp(0.0, 1.0);
            let v_center = f.vocal * (-((nx - 0.5).powi(2) * 14.0 + (ny - 0.5).powi(2) * 10.0)).exp();
            let intensity = (crest * 1.15 + trough * 0.28 + v_center * 0.55).clamp(0.0, 1.0);
            let stage = (0.5 + h * 0.48).clamp(0.0, 1.0);
            let is_peak = h > 0.72 || (v_center > 0.55 && f.vocal > 0.4);
            self.paint_key(
                frame,
                key.hw_idx,
                stage,
                intensity,
                is_peak,
                cx,
                cy,
                map_band(key.audio_band),
            );
        }
    }

    /// Magnetosphere aurora: Beat lower-curtain surge -> Guitar folds -> Gated Vocal zenith corona.
    fn render_aurora(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let beat = f.beat.max(f.kick);
        let guitar = f.guitar;
        let vocal = f.vocal;
        self.aurora_phase += dt * (0.32 + 2.4 * guitar + 1.4 * beat);
        self.aurora_surge = (self.aurora_surge * (-dt * 5.0).exp()).max(beat);
        let t = self.aurora_phase;
        let silent_gate = (beat * 3.0 + guitar * 2.5 + vocal * 2.0 + f.snap * 1.5 + f.sparkle * 1.2).clamp(0.0, 1.0);
        let curtain_y = 0.74 - f.centroid.clamp(0.0, 1.0) * 0.36;
        let ribbon_width = 0.16 + 0.24 * guitar + 0.18 * self.aurora_surge;
        let shred = (1.0 - f.tonality) * 3.5 + f.snap * 2.8;

        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let (nx, ny) = Self::key_norm(cx, cy);
            let band = map_band(key.audio_band);
            let local_band = analyzer.levels()[band];

            let qx = nx * 3.4 + (ny * 2.8 - t * 0.9).sin() * 0.55;
            let qy = ny * 2.2 + (nx * 4.1 + t * 0.75).cos() * 0.42;
            let warp = (qx * 2.1 + t * 0.8 + shred * (nx * 7.0 + t).sin() * 0.18).sin() * (0.14 + 0.10 * guitar)
                + (qy * 3.0 - t * 1.15 + qx * 1.7).cos() * 0.10;

            let center = curtain_y + warp;
            let dy = (ny - center).abs();
            let ribbon = (-(dy / ribbon_width).powi(2)).exp();
            let rays = 0.55 + 0.45 * (nx * (10.0 + shred * 2.0) - t * 1.8 + warp * 5.0).sin();
            let surge_wave =
                self.aurora_surge * (1.0 - ((1.0 - ny) - (1.0 - self.aurora_surge)).abs() * 3.2).max(0.0);
            let vocal_corona = vocal * (1.0 - ny).powf(1.5) * (-((nx - 0.5).powi(2)) * 6.0).exp() * 0.95;
            let corona = f.sparkle
                * (1.0 - ny).powi(2)
                * (0.45 + 0.55 * (nx * 23.0 + self.total_time * 16.0).sin());

            let intensity = ((ribbon * rays * (0.35 + 0.50 * local_band + 0.55 * guitar)
                + surge_wave * 0.70
                + vocal_corona
                + corona * 0.65)
                * silent_gate)
                .clamp(0.0, 1.0);
            let stage = ((1.0 - ny) * 0.65 + (0.5 + 0.5 * (qx - qy).sin()) * 0.35).clamp(0.0, 1.0);
            let is_peak = (vocal > 0.42 && vocal_corona > 0.52)
                || (corona > 0.65 && f.sparkle > 0.55)
                || (ribbon * surge_wave > 0.70);
            self.paint_key(frame, key.hw_idx, stage, intensity, is_peak, cx, cy, band);
        }
    }

    /// CRT oscilloscope: Beat scale impulse -> Guitar stabilized harmonic waveform -> Gated Vocal center aura.
    fn render_oscilloscope(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let beat = f.beat.max(f.kick);
        let decay = (-dt * (12.0 - 4.0 * f.snap)).exp();
        for p in &mut self.phosphor {
            *p *= decay;
        }
        let silent_gate = (beat * 3.0 + f.guitar * 2.5 + f.vocal * 2.0 + f.rms * 2.0).clamp(0.0, 1.0);
        let amp = (0.14 + 0.36 * beat.max(f.guitar).max(f.rms)).clamp(0.1, 0.52);
        let beam_w = 0.13 + 0.14 * beat + 0.06 * f.snap;

        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let (nx, ny) = Self::key_norm(cx, cy);
            let sample_pos = nx * (WAVEFORM_LEN - 1) as f32;
            let i0 = (sample_pos.floor() as usize).min(WAVEFORM_LEN - 2);
            let frac = sample_pos - i0 as f32;
            let wave = f.waveform[i0] * (1.0 - frac) + f.waveform[i0 + 1] * frac;
            let jitter = (nx * 37.0 + self.total_time * 32.0).sin() * f.sparkle * 0.11;
            let trace_y = (0.5 - (wave * amp + jitter)).clamp(0.04, 0.96);
            let dist = (ny - trace_y).abs();
            let trace = (-(dist / beam_w).powi(2)).exp() * silent_gate;
            let vocal_halo = f.vocal * (-((ny - 0.5).powi(2) * 18.0 + (nx - 0.5).powi(2) * 10.0)).exp() * 0.65;
            let trigger_tick = if (nx < 0.06 || nx > 0.94) && (ny - 0.5).abs() < 0.18 {
                f.snap * 0.85
            } else {
                0.0
            };
            let inst = (trace + vocal_halo + trigger_tick).clamp(0.0, 1.0);
            self.phosphor[key.hw_idx] = self.phosphor[key.hw_idx].max(inst);
            let intensity = self.phosphor[key.hw_idx];
            let stage = (0.5 + wave * 0.45).clamp(0.0, 1.0);
            let is_peak = trace > 0.84 && (beat > 0.55 || f.vocal > 0.48 || f.sparkle > 0.6);
            self.paint_key(
                frame,
                key.hw_idx,
                stage,
                intensity,
                is_peak,
                cx,
                cy,
                map_band(key.audio_band),
            );
        }
    }

    /// Beat-PLL radar: Beat expanding ring -> Guitar blips -> Gated Vocal center lock-on.
    fn render_sonar(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let beat = f.beat.max(f.kick);
        let drive = (0.45 * beat + 0.35 * f.guitar + 0.2 * f.vocal)
            .max(analyzer.energy * 0.5)
            .clamp(0.0, 1.0);

        if f.beat_confidence > 0.22 {
            let target = f.bar_phase * TAU;
            let diff = (target - self.sonar_angle + PI).rem_euclid(TAU) - PI;
            self.sonar_angle = (self.sonar_angle + diff * (1.0 - (-dt * 12.0).exp())).rem_euclid(TAU);
        } else {
            self.sonar_angle =
                (self.sonar_angle + dt * (0.9 + 2.8 * drive + 2.6 * beat)).rem_euclid(TAU);
        }

        if f.beat_hit || f.kick_hit || analyzer.beat_detected {
            self.sonar_ring = 0.0;
        } else {
            self.sonar_ring = (self.sonar_ring + dt * (1.6 + 1.2 * beat)).min(2.2);
        }

        let decay = (-dt * 2.1).exp();
        for b in &mut self.sonar_blips {
            *b *= decay;
        }

        let silent_gate = (beat * 3.0 + f.guitar * 2.5 + f.vocal * 2.0 + f.snap * 1.5 + f.sparkle * 1.2).clamp(0.0, 1.0);
        let kick_rise = f.beat_hit || f.kick_hit || analyzer.beat_detected;
        let guitar_rise = f.guitar_hit;
        let snap_rise = f.snap_hit;
        let sparkle_rise = f.sparkle_hit;

        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let (nx, ny) = Self::key_norm(cx, cy);
            let dx = (nx - 0.5) * 1.9;
            let dy = (ny - 0.52) * 1.0;
            let r = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.2);
            let angle = dy.atan2(dx).rem_euclid(TAU);
            let band = map_band(key.audio_band);
            let level = analyzer.levels()[band];

            let lag = (self.sonar_angle - angle).rem_euclid(TAU);
            let sweep = (-lag * 1.9).exp() * (0.14 + 0.65 * drive + 0.30 * level);
            let head = if lag < 0.24 {
                (1.0 - lag / 0.24) * (0.40 + 0.60 * drive)
            } else {
                0.0
            };

            if lag < 0.32 && (level > 0.26 || f.guitar > 0.32) {
                self.sonar_blips[key.hw_idx] =
                    self.sonar_blips[key.hw_idx].max((level * 0.7 + f.guitar * 0.45).min(0.95));
            }
            if kick_rise && r < 0.45 {
                self.sonar_blips[key.hw_idx] = self.sonar_blips[key.hw_idx].max(beat);
            }
            if guitar_rise && (0.30..0.78).contains(&r) {
                self.sonar_blips[key.hw_idx] = self.sonar_blips[key.hw_idx].max(f.guitar * 0.9);
            }
            if snap_rise && (0.35..0.75).contains(&r) && ((angle * 2.0).cos().abs() > 0.65) {
                self.sonar_blips[key.hw_idx] = self.sonar_blips[key.hw_idx].max(f.snap);
            }
            if sparkle_rise && r > 0.62 && self.next_rand() < 0.22 {
                self.sonar_blips[key.hw_idx] = self.sonar_blips[key.hw_idx].max(f.sparkle);
            }

            let ring = (-(r - self.sonar_ring).powi(2) * 48.0).exp() * (1.0 - self.sonar_ring / 1.4).max(0.0);
            let vocal_lock = f.vocal * (-(r * r) * 14.0).exp() * 0.75;
            let intensity = ((sweep + head * 0.6 + self.sonar_blips[key.hw_idx] * 0.95 + ring * 0.95 + vocal_lock)
                * silent_gate)
                .clamp(0.0, 1.0);
            let stage = (1.0 - (r / 1.1).min(1.0)).clamp(0.0, 1.0);
            let is_peak = (ring > 0.68 && r < 0.95)
                || (vocal_lock > 0.48 && f.vocal > 0.4)
                || (self.sonar_blips[key.hw_idx] > 0.85 && head > 0.4);
            self.paint_key(frame, key.hw_idx, stage, intensity, is_peak, cx, cy, band);
        }
    }

    fn spawn_synapse(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        radius: f32,
        life: f32,
        band: usize,
        is_spark: bool,
    ) {
        let slot = self
            .synapses
            .iter()
            .position(|p| !p.active)
            .unwrap_or_else(|| {
                self.synapses
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.life.total_cmp(&b.1.life))
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });
        self.synapses[slot] = SynapsePulse {
            active: true,
            x,
            y,
            vx,
            vy,
            radius,
            life,
            max_life: life.max(0.05),
            band,
            is_spark,
        };
    }

    /// Autonomous neural ecosystem: Beat volleys -> Guitar harmonic orbs -> Gated Vocal upper arcs.
    fn render_synapse(
        &mut self,
        frame: &mut [Color; TOTAL_LEDS],
        analyzer: &SpectrumAnalyzer,
        dt: f32,
        map_band: impl Fn(usize) -> usize,
    ) {
        let f = &analyzer.features;
        let beat = f.beat.max(f.kick);
        let energy = (0.45 * beat + 0.35 * f.guitar + 0.20 * f.vocal)
            .max(analyzer.energy * 0.5)
            .clamp(0.0, 1.0);

        let decay = (-dt * (4.8 + 2.5 * (1.0 - f.tonality))).exp();
        for g in &mut self.synapse_glow {
            *g *= decay;
        }
        let peak_decay = (-dt * 12.0).exp();
        for p in &mut self.synapse_peaks {
            *p *= peak_decay;
        }

        // Tier 1 Beat launches bold radial pulses fanning out from bottom-center.
        if f.beat_hit || f.kick_hit || analyzer.beat_detected {
            let count = 4 + (beat * 2.0) as usize;
            for i in 0..count {
                let spread = -PI * (0.15 + 0.7 * (i as f32 / (count - 1).max(1) as f32));
                let spd = 1.05 + self.next_rand() * 0.55;
                self.spawn_synapse(
                    0.5,
                    0.92,
                    spread.cos() * spd * 0.65,
                    spread.sin() * spd,
                    0.20,
                    0.75,
                    i % 4,
                    false,
                );
            }
        }

        // Tier 2 Guitar strums & chords spawn drifting harmonic orbs across the alpha cluster.
        let active_orbs = self.synapses.iter().filter(|p| p.active && !p.is_spark).count();
        if (f.guitar_hit || f.guitar > 0.24) && active_orbs < 5 && (f.guitar_hit || self.next_rand() < dt * (3.0 + 7.0 * f.guitar)) {
            let x = 0.15 + self.next_rand() * 0.7;
            let y = 0.22 + self.next_rand() * 0.55;
            let ang = self.next_rand() * TAU;
            let band = 4 + (self.next_rand() * 6.0) as usize;
            self.spawn_synapse(
                x,
                y,
                ang.cos() * 0.44,
                ang.sin() * 0.36,
                0.18,
                0.95,
                band,
                false,
            );
        }

        if f.snap_hit {
            let y0 = 0.2 + self.next_rand() * 0.6;
            let y1 = 0.2 + self.next_rand() * 0.6;
            let bend = (self.next_rand() - 0.5) * 0.45;
            for key in KEYS {
                if key.hw_idx >= TOTAL_LEDS {
                    continue;
                }
                let (nx, ny) = Self::key_norm(key.rect.center_x(), key.rect.center_y());
                let arc_y = y0 + (y1 - y0) * nx + (nx * PI).sin() * bend
                    + (nx * 19.0 + self.total_time * 30.0).sin() * 0.06;
                let d = (ny - arc_y).abs();
                if d < 0.14 {
                    let bolt = (1.0 - d / 0.14) * f.snap;
                    self.synapse_glow[key.hw_idx] = self.synapse_glow[key.hw_idx].max(bolt);
                    if d < 0.055 {
                        self.synapse_peaks[key.hw_idx] = self.synapse_peaks[key.hw_idx].max(f.snap);
                    }
                }
            }
        }

        // Tier 3 Significant Vocals ignite serene upper-center synaptic bridges.
        if f.vocal > 0.28 {
            for key in KEYS {
                if key.hw_idx >= TOTAL_LEDS {
                    continue;
                }
                let (nx, ny) = Self::key_norm(key.rect.center_x(), key.rect.center_y());
                if ny < 0.52 {
                    let halo = (-((nx - 0.5).powi(2) * 10.0 + (ny - 0.22).powi(2) * 18.0)).exp() * f.vocal;
                    if halo > 0.12 {
                        self.synapse_glow[key.hw_idx] = self.synapse_glow[key.hw_idx].max(halo * 0.9);
                        if halo > 0.55 {
                            self.synapse_peaks[key.hw_idx] = self.synapse_peaks[key.hw_idx].max(f.vocal);
                        }
                    }
                }
            }
        }

        if f.sparkle_hit {
            for _ in 0..2 {
                let edge = self.next_rand();
                let (x, y) = if edge < 0.5 {
                    (self.next_rand(), 0.04)
                } else {
                    (0.92 + self.next_rand() * 0.06, self.next_rand())
                };
                let vx = (self.next_rand() - 0.5) * 0.3;
                self.spawn_synapse(x, y, vx, 0.25, 0.12, 0.32, 13, true);
            }
        }

        for i in 0..SYNAPSE_POOL {
            if !self.synapses[i].active {
                continue;
            }
            let p = &mut self.synapses[i];
            p.life -= dt;
            if p.life <= 0.0 {
                p.active = false;
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.x < 0.02 || p.x > 0.98 {
                p.vx = -p.vx * 0.85;
                p.x = p.x.clamp(0.02, 0.98);
            }
            if p.y < 0.02 || p.y > 0.98 {
                p.vy = -p.vy * 0.85;
                p.y = p.y.clamp(0.02, 0.98);
            }
            let life_k = (p.life / p.max_life).clamp(0.0, 1.0);
            let boost = analyzer.levels()[p.band.min(AUDIO_BANDS - 1)].max(0.42);
            let inv_r2 = 1.0 / (p.radius * p.radius).max(0.004);
            for key in KEYS {
                if key.hw_idx >= TOTAL_LEDS {
                    continue;
                }
                let (nx, ny) = Self::key_norm(key.rect.center_x(), key.rect.center_y());
                let dx = nx - p.x;
                let dy = (ny - p.y) * 0.72;
                let d2 = dx * dx + dy * dy;
                if d2 < p.radius * p.radius * 2.5 {
                    let g = (-d2 * inv_r2).exp() * life_k * boost;
                    self.synapse_glow[key.hw_idx] = self.synapse_glow[key.hw_idx].max(g);
                    if p.is_spark && d2 < p.radius * p.radius * 0.45 {
                        self.synapse_peaks[key.hw_idx] = self.synapse_peaks[key.hw_idx].max(life_k);
                    }
                }
            }
        }

        let quiet = (energy * 6.0 + beat * 3.0 + f.snap * 3.0 + f.sparkle * 3.0).clamp(0.0, 1.0);
        for key in KEYS {
            if key.hw_idx >= TOTAL_LEDS {
                continue;
            }
            let cx = key.rect.center_x();
            let cy = key.rect.center_y();
            let intensity = (self.synapse_glow[key.hw_idx] * quiet).clamp(0.0, 1.0);
            let is_peak = self.synapse_peaks[key.hw_idx] > 0.55;
            let stage = (self.synapse_glow[key.hw_idx] * 0.7 + (key.stage as f32 / 5.0) * 0.3)
                .clamp(0.0, 1.0);
            self.paint_key(
                frame,
                key.hw_idx,
                stage,
                intensity,
                is_peak,
                cx,
                cy,
                map_band(key.audio_band),
            );
        }
    }
}

#[cfg(test)]
mod classic_color_tests {
    use super::*;

    #[test]
    fn sustained_keys_change_random_colors_only_on_classic_beats() {
        let mut renderer = MusicRenderer::with_config(VisualizerConfig {
            color_mode: ColorMode::RandomPerKeyBeat,
            ..Default::default()
        });
        let mut meters = ClassicMeters::default();
        meters.levels.fill(1.);
        let dt = 1. / 60.;
        let held = renderer.render_classic(&meters, dt);
        assert_eq!(renderer.render_classic(&meters, dt), held);
        meters.beat_detected = true;
        let hit = renderer.render_classic(&meters, dt);
        assert_ne!(hit, held);
        meters.beat_detected = false;
        assert_eq!(renderer.render_classic(&meters, dt), hit);
    }

    #[test]
    fn classic_zone_gradient_morphs_after_the_bass_edge() {
        let mut renderer = MusicRenderer::with_config(VisualizerConfig {
            color_mode: ColorMode::RandomZoneGradient {
                direction: ZoneDirection::Horizontal,
            },
            ..Default::default()
        });
        let mut meters = ClassicMeters::default();
        meters.levels.fill(1.);
        let dt = 1. / 60.;
        let held = renderer.render_classic(&meters, dt);
        meters.beat_detected = true;
        assert_eq!(renderer.render_classic(&meters, dt), held);
        meters.beat_detected = false;
        let first = renderer.render_classic(&meters, dt);
        assert_ne!(first, held);
        assert_ne!(renderer.render_classic(&meters, dt), first);
    }
}
