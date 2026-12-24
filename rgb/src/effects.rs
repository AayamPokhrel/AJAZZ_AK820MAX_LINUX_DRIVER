use crate::color::{Color, PaletteColor};
use crate::layout::{KEYS, TOTAL_LEDS};
use crate::typing::{TypingEngine, TypingMode};
use std::sync::Mutex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Direction {
    Right = 0,
    Left = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectMode {
    // AK820 MAX KB.ini LedOpt hardware column (Wired and Thr).
    Off = 0,
    Static = 1,
    Breathing = 2,
    Spectrum = 3,
    Ejection = 4,
    Rain = 5,
    Kaleidoscope = 6,
    #[serde(alias = "RippleLr", alias = "RippleUd")]
    Ripple = 7,
    Starry = 8,
    RetroSnake = 10,
    KeyBreathing = 12,
    SineWave = 13,
    Scroll = 14,
    Windmill = 15,
    TopBottom = 16,
    Cross = 17,
    Galloping = 18,
    Music = 22,
    Custom = 24,

    // Software Live Interactive Typing Modes (v1.2.0)
    TypingSplash = 101,
    TypingRoulette = 102,
    TypingShockwave = 103,
    TypingHeatmap = 104,
    TypingMatrix = 105,
    TypingLaser = 106,
    TypingSparks = 107,
    TypingAurora = 108,

    // Backward compatibility alias for Screen
    #[serde(alias = "Screen")]
    NeonStream = 109,
}

impl EffectMode {
    pub fn mode_id(self) -> u8 {
        match self {
            mode if mode.requires_daemon() => Self::Music as u8,
            Self::NeonStream => 11,
            _ => self as u8,
        }
    }

    pub fn is_typing_reactive(self) -> bool {
        self.to_typing_mode().is_some()
            || matches!(self, Self::Ripple | Self::Ejection | Self::KeyBreathing)
    }

    pub fn supports_solid(self) -> bool {
        !matches!(self, Self::Spectrum | Self::Windmill | Self::TopBottom | Self::Cross | Self::Off)
    }

    /// Wired and Thr KB.ini LedMask 0x22100 hides slots 14 and 18.
    /// The keyboard accepts those IDs but does not animate them.
    pub fn needs_factory_stream(self) -> bool {
        matches!(self, Self::Scroll | Self::Galloping)
    }

    pub fn requires_daemon(self) -> bool {
        self.needs_factory_stream() || self.to_typing_mode().is_some()
    }

    pub fn is_software_stream(self) -> bool {
        self.requires_daemon() || self == Self::Custom
    }

    pub fn to_typing_mode(self) -> Option<TypingMode> {
        match self {
            Self::TypingSplash => Some(TypingMode::RandomGradientSplash),
            Self::TypingRoulette => Some(TypingMode::ChaosRoulette),
            Self::TypingShockwave => Some(TypingMode::ShockwaveRipple),
            Self::TypingHeatmap => Some(TypingMode::ThermalHeatmap),
            Self::TypingMatrix => Some(TypingMode::MatrixCodeRain),
            Self::TypingLaser => Some(TypingMode::CrossfireLaser),
            Self::TypingSparks => Some(TypingMode::StarlightSparks),
            Self::TypingAurora => Some(TypingMode::CosmicAurora),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().replace(['-', '_', ' '], "").as_str() {
            "static" | "fixed" | "constant" | "fixedon" => Some(Self::Static),
            "spectrum" | "rainbow" => Some(Self::Spectrum),
            "breathing" | "respire" | "breathe" => Some(Self::Breathing),
            "custom" | "perkey" | "selfdefine" => Some(Self::Custom),
            "windmill" | "rotatingwindmill" => Some(Self::Windmill),
            "wave" | "sinewave" | "sine" => Some(Self::SineWave),
            "snake" | "retrosnake" => Some(Self::RetroSnake),
            "screen" | "neon" | "dazzle" | "neonstream" => Some(Self::NeonStream),
            "topbottom" | "waterfall" | "colorfulwaterfall" => Some(Self::TopBottom),
            "galloping" | "storm" | "rotatingstorm" => Some(Self::Galloping),
            "rain" | "raindrops" => Some(Self::Rain),
            "ripple" | "ripplelr" | "rippleud" | "ripples" | "ripplesshining" => Some(Self::Ripple),
            "cross" | "blossom" | "blossoming" => Some(Self::Cross),
            "keybreathing" | "reactive" | "reaction" => Some(Self::KeyBreathing),
            "starry" | "stars" | "starstwinkle" => Some(Self::Starry),
            "ejection" | "flashaway" => Some(Self::Ejection),
            "kaleidoscope" | "rainbowwheel" => Some(Self::Kaleidoscope),
            "music" | "audioreactive" => Some(Self::Music),
            "scroll" | "shadowdisappear" | "retinuescanning" => Some(Self::Scroll),
            "off" | "none" | "lightsoff" => Some(Self::Off),

            // Interactive typing modes
            "typingsplash" | "splash" | "randomgradient" | "gradientsplash" | "randomgradientsplash" => Some(Self::TypingSplash),
            "typingroulette" | "roulette" | "chaos" | "chaosfx" | "chaosroulette" => Some(Self::TypingRoulette),
            "typingshockwave" | "shockwave" | "shockwaveripple" | "neonshockwave" => Some(Self::TypingShockwave),
            "typingheatmap" | "heatmap" | "thermal" | "fire" | "thermalheatmap" => Some(Self::TypingHeatmap),
            "typingmatrix" | "matrix" | "coderain" | "matrixcoderain" => Some(Self::TypingMatrix),
            "typinglaser" | "laser" | "crossfire" | "crossfirelaser" | "lasers" => Some(Self::TypingLaser),
            "typingsparks" | "sparks" | "starlight" | "starlightsparks" => Some(Self::TypingSparks),
            "typingaurora" | "aurora" | "cosmicaurora" => Some(Self::TypingAurora),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ripple => "ripple",
            Self::Starry => "starry",
            Self::Ejection => "ejection",
            Self::Spectrum => "spectrum",
            Self::Kaleidoscope => "kaleidoscope",
            Self::Static => "static",
            Self::Breathing => "breathing",
            Self::Cross => "blossom",
            Self::KeyBreathing => "reactive",
            Self::Scroll => "scroll",
            Self::TopBottom => "waterfall",
            Self::Rain => "rain",
            Self::Windmill => "windmill",
            Self::SineWave => "sine-wave",
            Self::Galloping => "storm",
            Self::Music => "music",
            Self::Custom => "custom",
            Self::Off => "off",
            Self::NeonStream => "neon",
            Self::RetroSnake => "retro-snake",

            Self::TypingSplash => "typing-splash",
            Self::TypingRoulette => "typing-roulette",
            Self::TypingShockwave => "typing-shockwave",
            Self::TypingHeatmap => "typing-heatmap",
            Self::TypingMatrix => "typing-matrix",
            Self::TypingLaser => "typing-laser",
            Self::TypingSparks => "typing-sparks",
            Self::TypingAurora => "typing-aurora",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectSettings {
    pub mode: EffectMode,
    /// 1..=5
    pub brightness: u8,
    /// 1..=5
    pub speed: u8,
    pub direction: Direction,
    pub palette_color: PaletteColor,
    pub custom_color: Option<Color>,
}

impl EffectSettings {
    /// The built-in animations select one of seven stored colors or rainbow.
    pub fn hardware_palette(&self) -> PaletteColor {
        if self.mode.supports_solid() {
            self.custom_color.map(PaletteColor::closest).unwrap_or(self.palette_color)
        } else {
            PaletteColor::Rainbow
        }
    }
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            mode: EffectMode::Spectrum,
            brightness: 5,
            speed: 4,
            direction: Direction::Right,
            palette_color: PaletteColor::Rainbow,
            custom_color: None,
        }
    }
}

// Global preview typing engine for GUI animation
static PREVIEW_TYPING_ENGINE: Mutex<Option<(TypingMode, TypingEngine, f32)>> = Mutex::new(None);

/// Software frame generator for rendering frames to 108-LED matrix.
pub struct FrameRenderer;

impl FrameRenderer {
    /// Render a single animation frame for a given effect and time in seconds.
    pub fn render(mode: EffectMode, t: f32, color: Option<Color>, brightness: f32) -> [Color; TOTAL_LEDS] {
        let mut frame = [Color::BLACK; TOTAL_LEDS];
        let bri = brightness.clamp(0.0, 1.0);

        // Check if this is an interactive software typing mode
        if let Some(typing_mode) = mode.to_typing_mode() {
            let mut guard = PREVIEW_TYPING_ENGINE.lock().unwrap();
            let entry = guard.get_or_insert_with(|| {
                (typing_mode, TypingEngine::new(typing_mode), t)
            });

            if entry.0 != typing_mode {
                entry.0 = typing_mode;
                entry.1.set_mode(typing_mode);
                entry.2 = t;
            }

            let dt = (t - entry.2).clamp(0.001, 0.05);
            entry.2 = t;

            // Idle simulation: simulate a soft keypress pulse periodically when idle
            let idle_step = (t * 2.2) as u64;
            if (t * 2.2).fract() < 0.04 && idle_step % 2 == 0 {
                let idx = ((t * 7.0) as usize) % KEYS.len();
                let key = &KEYS[idx];
                entry.1.on_key_down(key.hw_idx, key.row, key.col, key.rect.center_x(), key.rect.center_y());
            }

            let rendered = entry.1.update(dt);
            for i in 0..TOTAL_LEDS {
                frame[i] = rendered[i].scale(bri);
            }
            return frame;
        }

        crate::factory::render(mode, t, color, bri)
    }

    /// Forward a user key press from the GUI to the preview engine
    pub fn on_preview_key_press(hw_idx: usize, row: usize, col: usize, x: f32, y: f32) {
        let mut guard = PREVIEW_TYPING_ENGINE.lock().unwrap();
        if let Some((_, ref mut engine, _)) = *guard {
            engine.on_key_down(hw_idx, row, col, x, y);
        }
    }
}
