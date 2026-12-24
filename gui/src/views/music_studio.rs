use super::party::{Graphic, GRAPHICS};
use crate::audio_worker::AudioVisualizerWorker;
use crate::ipc::HardwareCoordinator;
use crate::theme::*;
use ajazz_audio::capture::AudioSource;
use ajazz_audio::spectrum::{AUDIO_BANDS, BAND_LABELS};
use ajazz_audio::visualizer::{
    ColorMode, ColorPalette, VisualizerConfig, VisualizerStyle, ZoneDirection,
};
use ajazz_rgb::color::Color;
use egui::{pos2, vec2, Color32, Rect, Ui};

pub struct MusicStudioState {
    pub graphic: Graphic,
    pub style: VisualizerStyle,
    pub color_mode: ColorMode,
    pub palette: ColorPalette,
    pub sensitivity: f32,
    pub noise_gate: f32,
    pub decay_speed: f32,
    pub peak_hold: bool,
    pub fps: u32,
    pub morph_speed: f32,
    pub audio_source: AudioSource,
    pub custom_tint: Option<Color>,
    pub custom_peak: Option<Color>,
    pub status_message: Option<(String, bool)>,
}

impl Default for MusicStudioState {
    fn default() -> Self {
        Self {
            graphic: Graphic::Chaos,
            style: VisualizerStyle::Spectrum,
            color_mode: ColorMode::Palette(ColorPalette::StockClassic),
            palette: ColorPalette::StockClassic,
            sensitivity: 1.2,
            noise_gate: 0.04,
            decay_speed: 2.8,
            peak_hold: true,
            fps: 60,
            morph_speed: 1.5,
            audio_source: AudioSource::SystemLoopback,
            custom_tint: None,
            custom_peak: None,
            status_message: None,
        }
    }
}

impl MusicStudioState {
    pub fn to_config(&self) -> VisualizerConfig {
        VisualizerConfig {
            style: self.style,
            color_mode: self.color_mode.clone(),
            sensitivity: self.sensitivity,
            noise_gate: self.noise_gate,
            decay_speed: self.decay_speed,
            peak_hold: self.peak_hold,
            fps: self.fps,
            morph_speed: self.morph_speed,
        }
    }
}

const STYLES: &[(VisualizerStyle, &str)] = &[
    (VisualizerStyle::Spectrum, "Equalizer"),
    (VisualizerStyle::Pulse, "Bass pulse"),
    (VisualizerStyle::Wave, "Ripple wave"),
    (VisualizerStyle::Matrix, "Matrix rain"),
    (VisualizerStyle::Passion, "Energy burst"),
    (VisualizerStyle::Snow, "Snow flurry"),
    (VisualizerStyle::Voice, "Voice field"),
    (VisualizerStyle::Stream, "Flowing stream"),
    (VisualizerStyle::Pearls, "Bouncing pearls"),
    (VisualizerStyle::Mountains, "Mountain peaks"),
    (VisualizerStyle::Cymatics, "Acoustic Chladni"),
    (VisualizerStyle::RippleTank, "Ripple tank"),
    (VisualizerStyle::Aurora, "Magnetic aurora"),
    (VisualizerStyle::Oscilloscope, "Live waveform"),
    (VisualizerStyle::Sonar, "Beat sonar"),
    (VisualizerStyle::Synapse, "Neural synapse"),
];
pub fn style_name(style: VisualizerStyle) -> &'static str {
    STYLES.iter().find(|e| e.0 == style).unwrap().1
}

pub fn spectrum(ui: &mut Ui, a: &crate::audio_worker::AudioVisualizerState, s: &MusicStudioState) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.), egui::Sense::hover());
    let p = ui.painter();
    let w = rect.width() / AUDIO_BANDS as f32;
    for (i, name) in BAND_LABELS.iter().enumerate() {
        let x = rect.left() + w * (i as f32 + 0.5);
        let base = rect.bottom() - 24.;
        let h = (a.levels[i] * 62.).max(3.);
        let color = match s.color_mode {
            ColorMode::Palette(p) => p.band_color(i, a.levels[i]),
            ColorMode::CustomGradient { base, peak } => base.lerp(peak, a.levels[i]),
            _ => Color::from_hsv(i as f32 / 16., 0.7, 1.),
        };
        let fill = if a.is_active {
            Color32::from_rgb(color.r, color.g, color.b)
        } else {
            LINE
        };
        let width = (w * 0.68).min(34.);
        p.rect_filled(
            Rect::from_center_size(pos2(x, base - h / 2.), vec2(width, h)),
            3.,
            fill,
        );
        if s.peak_hold && a.peaks[i] > 0. {
            p.rect_filled(
                Rect::from_center_size(pos2(x, base - a.peaks[i] * 62.), vec2(width, 2.)),
                1.,
                TEXT,
            );
        }
        if w > 35. || i % 2 == 0 {
            p.text(
                pos2(x, base + 14.),
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(11.),
                MUTED,
            );
        }
    }
}

pub fn render_music_studio(
    ui: &mut Ui,
    s: &mut MusicStudioState,
    hw: &mut HardwareCoordinator,
    worker: &mut AudioVisualizerWorker,
) -> bool {
    let active = worker.is_active();
    let audio = worker.state();
    let old = s.to_config();
    title(ui, "Audio Visualizer");
    let source_changed = picker(
        ui,
        "Input",
        &mut s.audio_source,
        &[
            (AudioSource::SystemLoopback, "Desktop audio"),
            (AudioSource::Microphone, "Microphone"),
        ],
    );
    let pressed = action(
        ui,
        if active {
            "Stop Visualizer"
        } else {
            "Start Visualizer"
        },
        true,
    );
    picker(ui, "Fullscreen graphic", &mut s.graphic, GRAPHICS);
    let fullscreen = ui
        .add_enabled_ui(audio.is_active, |ui| {
            action(ui, "Party Fullscreen     F11", false)
        })
        .inner;
    if let Some(e) = audio.error {
        ui.colored_label(ERROR, e);
    } else if active {
        notice(ui, &s.status_message);
    }
    divider(ui);
    picker(ui, "Keyboard style", &mut s.style, STYLES);
    let gradient = match s.color_mode {
        ColorMode::CustomGradient { .. } => s.color_mode.clone(),
        _ => ColorMode::CustomGradient {
            base: s.custom_tint.unwrap_or(Color::PURPLE),
            peak: s.custom_peak.unwrap_or(Color::CYAN),
        },
    };
    let zones = match s.color_mode {
        ColorMode::RandomZoneGradient { .. } => s.color_mode.clone(),
        _ => ColorMode::RandomZoneGradient {
            direction: ZoneDirection::Horizontal,
        },
    };
    picker(
        ui,
        "Color",
        &mut s.color_mode,
        &[
            (ColorMode::Palette(ColorPalette::StockClassic), "Classic"),
            (ColorMode::Palette(ColorPalette::CyberpunkNeon), "Cyberpunk"),
            (
                ColorMode::Palette(ColorPalette::ThermalFire),
                "Thermal fire",
            ),
            (ColorMode::Palette(ColorPalette::OceanicIce), "Ocean ice"),
            (ColorMode::RandomPerKeyBeat, "Random on beat"),
            (ColorMode::RandomPerKeyCycle, "Flowing rainbow"),
            (ColorMode::RandomPerKeyStatic, "Static mosaic"),
            (zones, "Color zones"),
            (gradient, "Custom gradient"),
        ],
    );
    match &mut s.color_mode {
        ColorMode::Palette(p) => s.palette = *p,
        ColorMode::RandomPerKeyStatic => {
            if action(ui, "Shuffle Colors", false) {
                worker.reroll_mosaic();
                hw.reroll_music_mosaic();
            }
        }
        ColorMode::RandomZoneGradient { direction } => {
            picker(
                ui,
                "Direction",
                direction,
                &[
                    (ZoneDirection::Horizontal, "Horizontal"),
                    (ZoneDirection::Vertical, "Vertical"),
                    (ZoneDirection::Radial, "Radial"),
                    (ZoneDirection::Diagonal, "Diagonal"),
                ],
            );
            slider(ui, "Morph speed", &mut s.morph_speed, 0.2..=4., 0.1);
            if action(ui, "Shuffle Gradient", false) {
                worker.shuffle_zones();
                hw.shuffle_music_zones();
            }
        }
        ColorMode::CustomGradient { base, peak } => {
            ui.horizontal(|ui| {
                ui.label(tr("Base"));
                color_well(ui, base);
                ui.label(tr("Peak"));
                color_well(ui, peak);
            });
            s.custom_tint = Some(*base);
            s.custom_peak = Some(*peak);
        }
        _ => {}
    }
    slider(ui, "Sensitivity", &mut s.sensitivity, 0.1..=5., 0.1);
    ui.collapsing("Advanced", |ui| {
        slider(ui, "Noise gate", &mut s.noise_gate, 0.0..=0.4, 0.01);
        slider(ui, "Decay speed", &mut s.decay_speed, 1.0..=6., 0.1);
        toggle(ui, "Hold peaks", &mut s.peak_hold);
        ui.label(tr("Frame rate"));
        segment(ui, "fps", &mut s.fps, &[(30, "30"), (60, "60"), (90, "90")]);
    });
    let src = match &s.audio_source {
        AudioSource::Microphone => "mic",
        AudioSource::SystemLoopback => "system",
        AudioSource::Custom(name) => name,
    };
    if active && pressed {
        worker.stop();
        let _ = hw.stop_music();
        return false;
    }
    if pressed || (source_changed && active) {
        if active {
            worker.stop();
        }
        worker.start(
            s.to_config(),
            Some(s.audio_source.clone()),
            hw.direct_device(),
        );
        s.status_message = hw
            .start_music(
                s.style.name(),
                &s.color_mode,
                s.custom_tint,
                Some(s.palette.name()),
                s.sensitivity,
                Some(s.noise_gate),
                Some(s.decay_speed),
                Some(s.peak_hold),
                Some(src),
                s.fps,
                Some(s.morph_speed),
            )
            .err()
            .map(|_| ("Preview only. No keyboard connected.".into(), true));
    } else if active && old != s.to_config() {
        worker.update_config(s.to_config());
        hw.update_music_config(
            s.style.name(),
            &s.color_mode,
            s.custom_tint,
            Some(s.palette.name()),
            s.sensitivity,
            Some(s.noise_gate),
            Some(s.decay_speed),
            Some(s.peak_hold),
            Some(src),
            s.fps,
            Some(s.morph_speed),
        );
    }
    audio.is_active && (fullscreen || ui.input(|i| i.key_pressed(egui::Key::F11)))
}
