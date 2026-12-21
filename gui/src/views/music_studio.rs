use crate::audio_worker::AudioVisualizerWorker;
use crate::ipc::HardwareCoordinator;
use crate::theme::{icons, ThemeColors};
use ajazz_audio::capture::AudioSource;
use ajazz_audio::spectrum::{AUDIO_BANDS, BAND_LABELS};
use ajazz_audio::visualizer::{ColorMode, ColorPalette, VisualizerConfig, VisualizerStyle, ZoneDirection};
use ajazz_rgb::color::Color;
use egui::{pos2, vec2, Color32, Rect, Rounding, Stroke, Ui};

pub struct MusicStudioState {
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

pub fn render_music_studio(
    ui: &mut Ui,
    state: &mut MusicStudioState,
    coordinator: &mut HardwareCoordinator,
    audio_worker: &mut AudioVisualizerWorker,
) {
    let audio_state = audio_worker.state();
    let is_active = audio_worker.is_active();

    // Helper closure to push instant in-memory & daemon updates without stalling
    let push_hot_reload = |state: &MusicStudioState,
                           audio_worker: &mut AudioVisualizerWorker,
                           coordinator: &mut HardwareCoordinator| {
        let cfg = state.to_config();
        audio_worker.update_config(cfg);
        if is_active {
            let source_str = match &state.audio_source {
                AudioSource::Microphone => "mic",
                AudioSource::SystemLoopback => "system",
                AudioSource::Custom(s) => s.as_str(),
            };
            coordinator.update_music_config(
                state.style.name(),
                &state.color_mode,
                state.custom_tint,
                Some(state.palette.name()),
                state.sensitivity,
                Some(state.noise_gate),
                Some(state.decay_speed),
                Some(state.peak_hold),
                Some(source_str),
                state.fps,
                Some(state.morph_speed),
            );
        }
    };

    ui.vertical(|ui| {
        // Music Studio Header
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{}  Audio Visualizer Studio", icons::MUSIC))
                    .heading()
                    .color(ThemeColors::ON_SURFACE),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(error) = &audio_state.error {
                    ui.colored_label(ThemeColors::STATUS_ERROR, error);
                } else if let Some((msg, ok)) = &state.status_message {
                    let col = if *ok {
                        ThemeColors::STATUS_SUCCESS
                    } else {
                        ThemeColors::STATUS_ERROR
                    };
                    ui.label(egui::RichText::new(msg).color(col).small());
                }
            });
        });

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Calibrated acoustic FFT spectrum analyzer streaming live audio-reactive animations to keyboard.")
                .small()
                .color(ThemeColors::ON_SURFACE_VARIANT),
        );

        ui.add_space(10.0);

        // Visualizer Style Switcher (Decoupled from Color Mode)
        let styles = [
            (icons::WAVE, "Equalizer Spectrum", VisualizerStyle::Spectrum, "16-band calibrated logarithmic equalizer bars"),
            (icons::BEAT, "Bass Pulse", VisualizerStyle::Pulse, "Dynamic radial energy pulsation from center"),
            (icons::WAVE, "Ripple Wave", VisualizerStyle::Wave, "Expanding acoustic radial ripples"),
            (icons::LIGHTING, "Matrix Rain", VisualizerStyle::Matrix, "Cascading acoustic matrix drops"),
            (icons::SPARKLES, "Energy Burst", VisualizerStyle::Passion, "High-intensity transient flame bursts"),
        ];

        ui.horizontal_wrapped(|ui| {
            for (icon, label, style, tooltip) in &styles {
                let is_selected = state.style == *style;
                let (fill_col, stroke_col, text_col) = if is_selected {
                    (ThemeColors::PRIMARY_CONTAINER, ThemeColors::PRIMARY, ThemeColors::ON_PRIMARY_CONTAINER)
                } else {
                    (ThemeColors::SURFACE_CONTAINER, ThemeColors::OUTLINE_VARIANT, ThemeColors::ON_SURFACE)
                };

                let btn_text = format!("{} {}", icon, label);
                let btn = egui::Button::new(
                    egui::RichText::new(btn_text)
                        .color(text_col)
                        .strong(),
                )
                .min_size(vec2(140.0, 34.0))
                .rounding(Rounding::same(8.0))
                .fill(fill_col)
                .stroke(Stroke::new(1.0_f32, stroke_col));

                if ui.add(btn).on_hover_text(*tooltip).clicked() {
                    state.style = *style;
                    push_hot_reload(state, audio_worker, coordinator);
                }
            }
        });

        ui.add_space(14.0);

        // Real-time 16-Band Calibrated Frequency Spectrum Analyzer Canvas with Peak Hold
        ui.group(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{}  Frequency Spectrum Analyzer (25 Hz – 20 kHz)", icons::WAVE))
                            .strong()
                            .color(ThemeColors::ON_SURFACE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if is_active {
                            if audio_state.beat_detected {
                                ui.label(
                                    egui::RichText::new(format!("{} BEAT", icons::BEAT))
                                        .color(ThemeColors::STATUS_WARNING)
                                        .strong()
                                        .small(),
                                );
                            }
                            let src_label = match &state.audio_source {
                                AudioSource::SystemLoopback => "Desktop Audio Loopback",
                                AudioSource::Microphone => "Microphone",
                                AudioSource::Custom(s) => s.as_str(),
                            };
                            ui.label(
                                egui::RichText::new(format!("{} Active • {}", icons::DOT_FILLED, src_label))
                                    .color(ThemeColors::STATUS_SUCCESS)
                                    .small(),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new(format!("{} Standby", icons::DOT_OUTLINE))
                                    .color(ThemeColors::TEXT_MUTED)
                                    .small(),
                            );
                        }
                    });
                });

                ui.add_space(6.0);

                let available_w = ui.available_width().max(320.0);
                let analyzer_h = 135.0f32;
                let (rect, _) = ui.allocate_exact_size(vec2(available_w, analyzer_h), egui::Sense::hover());
                let painter = ui.painter();

                // Background container
                painter.rect_filled(rect, Rounding::same(8.0), ThemeColors::SURFACE_CONTAINER_LOWEST);
                painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT));

                let band_count = AUDIO_BANDS;
                let padding_x = 12.0f32;
                let bottom_padding_y = 24.0f32;
                let top_padding_y = 12.0f32;

                let content_w = available_w - padding_x * 2.0;
                let max_bar_h = analyzer_h - bottom_padding_y - top_padding_y;
                let bar_width = (content_w / (band_count as f32) - 4.0).max(8.0);
                let gap = (content_w - bar_width * (band_count as f32)) / ((band_count - 1) as f32);

                for i in 0..band_count {
                    let level = audio_state.levels[i].clamp(0.0, 1.0);
                    let peak = audio_state.peaks[i].clamp(0.0, 1.0);
                    let bar_color = ThemeColors::EQUALIZER_GRADIENT[i];

                    let bx = rect.min.x + padding_x + (i as f32) * (bar_width + gap);
                    let by_bottom = rect.max.y - bottom_padding_y;
                    let current_bar_h = (level * max_bar_h).max(2.0);
                    let by_top = by_bottom - current_bar_h;

                    let bar_rect = Rect::from_min_max(pos2(bx, by_top), pos2(bx + bar_width, by_bottom));
                    let rounding = Rounding::same(3.0);

                    // Bar fill
                    painter.rect_filled(bar_rect, rounding, bar_color);

                    // Peak decay indicator tick (if peak hold enabled)
                    if state.peak_hold {
                        let peak_y = by_bottom - (peak * max_bar_h).max(2.0);
                        let peak_rect = Rect::from_min_max(pos2(bx, peak_y - 2.0), pos2(bx + bar_width, peak_y));
                        painter.rect_filled(peak_rect, Rounding::same(1.0), Color32::WHITE);
                    }

                    // Frequency label
                    let label_pos = pos2(bx + bar_width * 0.5, rect.max.y - 12.0);
                    painter.text(
                        label_pos,
                        egui::Align2::CENTER_CENTER,
                        BAND_LABELS[i],
                        egui::FontId::monospace(8.5),
                        ThemeColors::ON_SURFACE_VARIANT,
                    );
                }
            });
        });

        ui.add_space(14.0);

        // Music Controls & Sliders
        ui.columns(2, |columns| {
            // Left Column: Main Action, Audio Source & DSP Tuning
            columns[0].vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!("{}  Visualizer Engine Controls", icons::SLIDERS))
                        .strong()
                        .color(ThemeColors::ON_SURFACE),
                );
                ui.add_space(6.0);

                // Start / Stop Master Toggle (M3 Filled Button)
                let toggle_btn = if is_active {
                    egui::Button::new(
                        egui::RichText::new(format!("{}  Stop Visualizer", icons::STOP))
                            .strong()
                            .color(ThemeColors::ON_ERROR),
                    )
                    .fill(ThemeColors::STATUS_ERROR)
                    .min_size(vec2(220.0, 38.0))
                    .rounding(Rounding::same(9999.0))
                } else {
                    egui::Button::new(
                        egui::RichText::new(format!("{}  Start Visualizer", icons::PLAY))
                            .strong()
                            .color(ThemeColors::ON_PRIMARY),
                    )
                    .fill(ThemeColors::PRIMARY)
                    .min_size(vec2(220.0, 38.0))
                    .rounding(Rounding::same(9999.0))
                };

                if ui.add(toggle_btn).clicked() {
                    if is_active {
                        audio_worker.stop();
                        let _ = coordinator.stop_music();
                        state.status_message = Some(("Music visualizer stopped.".to_string(), true));
                    } else {
                        // Pick up any connection completed since the last status poll.
                        coordinator.sync();
                        let cfg = state.to_config();
                        audio_worker.start(
                            cfg,
                            Some(state.audio_source.clone()),
                            coordinator.direct_device(),
                        );
                        let source_str = match &state.audio_source {
                            AudioSource::Microphone => "mic",
                            AudioSource::SystemLoopback => "system",
                            AudioSource::Custom(s) => s.as_str(),
                        };
                        match coordinator.start_music(
                            state.style.name(),
                            &state.color_mode,
                            state.custom_tint,
                            Some(state.palette.name()),
                            state.sensitivity,
                            Some(state.noise_gate),
                            Some(state.decay_speed),
                            Some(state.peak_hold),
                            Some(source_str),
                            state.fps,
                            Some(state.morph_speed),
                        ) {
                            Ok(_) => {
                                state.status_message = Some((
                                    format!("Hardware music sync active ({} mode)", state.style.name()),
                                    true,
                                ));
                            }
                            Err(e) => {
                                state.status_message = Some((format!("Direct audio streaming active: {}", e), true));
                            }
                        }
                    }
                }

                ui.add_space(10.0);

                // Audio Source Selector
                ui.label(
                    egui::RichText::new("Audio Input Source")
                        .small()
                        .color(ThemeColors::ON_SURFACE_VARIANT),
                );
                ui.horizontal(|ui| {
                    let is_system = state.audio_source == AudioSource::SystemLoopback;
                    let sys_text = format!("{} Desktop Audio (Loopback)", icons::DESKTOP);
                    if ui.selectable_label(is_system, sys_text).clicked() {
                        state.audio_source = AudioSource::SystemLoopback;
                        if is_active {
                            audio_worker.stop();
                            audio_worker.start(
                                state.to_config(),
                                Some(state.audio_source.clone()),
                                coordinator.direct_device(),
                            );
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    }
                    let is_mic = state.audio_source == AudioSource::Microphone;
                    let mic_text = format!("{} Microphone Input", icons::MIC);
                    if ui.selectable_label(is_mic, mic_text).clicked() {
                        state.audio_source = AudioSource::Microphone;
                        if is_active {
                            audio_worker.stop();
                            audio_worker.start(
                                state.to_config(),
                                Some(state.audio_source.clone()),
                                coordinator.direct_device(),
                            );
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    }
                });

                ui.add_space(8.0);

                // Sensitivity Slider
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Sensitivity: ").color(ThemeColors::ON_SURFACE_VARIANT));
                    let changed = ui.add(
                        egui::Slider::new(&mut state.sensitivity, 0.1..=5.0)
                            .show_value(true)
                            .step_by(0.1)
                            .text("gain"),
                    );
                    if changed.changed() {
                        push_hot_reload(state, audio_worker, coordinator);
                    }
                });

                // Noise Gate Slider
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Noise Gate:  ").color(ThemeColors::ON_SURFACE_VARIANT));
                    let changed = ui.add(
                        egui::Slider::new(&mut state.noise_gate, 0.0..=0.40)
                            .show_value(true)
                            .step_by(0.01)
                            .text("threshold"),
                    );
                    if changed.changed() {
                        push_hot_reload(state, audio_worker, coordinator);
                    }
                });

                // Attack / Decay Ballistics Smoothing Slider
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Decay Speed: ").color(ThemeColors::ON_SURFACE_VARIANT));
                    let changed = ui.add(
                        egui::Slider::new(&mut state.decay_speed, 1.0..=6.0)
                            .show_value(true)
                            .step_by(0.1)
                            .text("speed"),
                    );
                    if changed.changed() {
                        push_hot_reload(state, audio_worker, coordinator);
                    }
                });

                // Peak Hold Checkbox
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut state.peak_hold, "Hold Peak Indicators").changed() {
                        push_hot_reload(state, audio_worker, coordinator);
                    }
                });

                // Target Frame Rate
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Target FPS:   ").color(ThemeColors::ON_SURFACE_VARIANT));
                    for target in [30, 60, 90] {
                        if ui.selectable_label(state.fps == target, format!("{} Hz", target)).clicked() {
                            state.fps = target;
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    }
                });
            });

            // Right Column: Decoupled Color Engine & Dynamic Modes
            columns[1].vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!("{}  Visualizer Color Engine & Dynamic Modes", icons::CANVAS))
                        .strong()
                        .color(ThemeColors::ON_SURFACE),
                );
                ui.add_space(6.0);

                // 1. Preset Palettes
                ui.label(egui::RichText::new("Preset Palettes:").small().color(ThemeColors::ON_SURFACE_VARIANT));
                let palettes = [
                    ("Classic Stock", ColorPalette::StockClassic),
                    ("Cyberpunk", ColorPalette::CyberpunkNeon),
                    ("Thermal Fire", ColorPalette::ThermalFire),
                    ("Oceanic Ice", ColorPalette::OceanicIce),
                ];

                ui.horizontal_wrapped(|ui| {
                    for (p_name, p_val) in palettes {
                        let is_sel = state.color_mode == ColorMode::Palette(p_val);
                        if ui.selectable_label(is_sel, p_name).clicked() {
                            state.palette = p_val;
                            state.color_mode = ColorMode::Palette(p_val);
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    }
                });

                ui.add_space(10.0);

                // 2. Dynamic Random Color Modes
                ui.label(egui::RichText::new("Dynamic Random Color Modes:").small().color(ThemeColors::ON_SURFACE_VARIANT));

                let is_beat = state.color_mode == ColorMode::RandomPerKeyBeat;
                let beat_text = format!("{} Beat-Triggered Random Per-Key", icons::BEAT);
                if ui.selectable_label(is_beat, beat_text)
                    .on_hover_text("Each key holds an independent vibrant color, re-rolling fresh colors dynamically on audio transients.")
                    .clicked()
                {
                    state.color_mode = ColorMode::RandomPerKeyBeat;
                    push_hot_reload(state, audio_worker, coordinator);
                }

                let is_cycle = state.color_mode == ColorMode::RandomPerKeyCycle;
                let cycle_text = format!("{} Flowing Rainbow Per-Key", icons::SPARKLES);
                if ui.selectable_label(is_cycle, cycle_text)
                    .on_hover_text("Every key is assigned an independent starting hue & drift speed.")
                    .clicked()
                {
                    state.color_mode = ColorMode::RandomPerKeyCycle;
                    push_hot_reload(state, audio_worker, coordinator);
                }

                ui.horizontal(|ui| {
                    let is_static = state.color_mode == ColorMode::RandomPerKeyStatic;
                    let static_text = format!("{} Static Mosaic Per-Key", icons::DICE);
                    if ui.selectable_label(is_static, static_text)
                        .on_hover_text("Assigns randomized vibrant colors to each key.")
                        .clicked()
                    {
                        state.color_mode = ColorMode::RandomPerKeyStatic;
                        push_hot_reload(state, audio_worker, coordinator);
                    }

                    let reroll_text = format!("{} Re-Roll Colors", icons::REFRESH);
                    if ui.button(reroll_text)
                        .on_hover_text("Generate a fresh random color mosaic across the entire keyboard")
                        .clicked()
                    {
                        audio_worker.reroll_mosaic();
                        coordinator.reroll_music_mosaic();
                    }
                });

                ui.add_space(8.0);

                // 3. Multi-Stop Zone Gradients
                ui.label(egui::RichText::new("Random Multi-Stop Zone Gradients:").small().color(ThemeColors::ON_SURFACE_VARIANT));
                let is_zone = matches!(state.color_mode, ColorMode::RandomZoneGradient { .. });

                ui.horizontal_wrapped(|ui| {
                    let zone_dirs = [
                        ("Horizontal (L → R)", ZoneDirection::Horizontal),
                        ("Vertical (B → T)", ZoneDirection::Vertical),
                        ("Radial (Center)", ZoneDirection::Radial),
                        ("Diagonal", ZoneDirection::Diagonal),
                    ];

                    for (label, dir) in zone_dirs {
                        let is_this_dir = state.color_mode == ColorMode::RandomZoneGradient { direction: dir };
                        if ui.selectable_label(is_this_dir, label).clicked() {
                            state.color_mode = ColorMode::RandomZoneGradient { direction: dir };
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    }
                });

                if is_zone {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let shuffle_text = format!("{} Shuffle Gradient", icons::SHUFFLE);
                        if ui.button(shuffle_text)
                            .on_hover_text("Instantly roll fresh vibrant color stops for the zone gradient")
                            .clicked()
                        {
                            audio_worker.shuffle_zones();
                            coordinator.shuffle_music_zones();
                        }

                        ui.label(egui::RichText::new("Morph Speed: ").color(ThemeColors::ON_SURFACE_VARIANT));
                        let changed = ui.add(
                            egui::Slider::new(&mut state.morph_speed, 0.2..=4.0)
                                .show_value(true)
                                .step_by(0.1),
                        );
                        if changed.changed() {
                            push_hot_reload(state, audio_worker, coordinator);
                        }
                    });
                }

                ui.add_space(10.0);

                // 4. Custom Single & Gradient Color Pickers
                ui.label(egui::RichText::new("Custom Gradient:").small().color(ThemeColors::ON_SURFACE_VARIANT));

                let is_custom_grad = matches!(state.color_mode, ColorMode::CustomGradient { .. });
                if ui.selectable_label(is_custom_grad, format!("{} Dual-Color Custom Gradient", icons::CANVAS)).clicked() {
                    let base = state.custom_tint.unwrap_or(Color::new(30, 63, 115));
                    let peak = state.custom_peak.unwrap_or(Color::new(168, 199, 250));
                    state.color_mode = ColorMode::CustomGradient { base, peak };
                    push_hot_reload(state, audio_worker, coordinator);
                }

                if let ColorMode::CustomGradient { mut base, mut peak } = state.color_mode {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Base: ").color(ThemeColors::ON_SURFACE_VARIANT));
                        for (_, col) in crate::views::effects_studio::QUICK_SWATCHES.iter().take(6) {
                            let c32 = egui::Color32::from_rgb(col.r, col.g, col.b);
                            let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, Rounding::same(4.0), c32);
                            if base == *col {
                                ui.painter().rect_stroke(rect, Rounding::same(4.0), Stroke::new(2.0_f32, ThemeColors::ON_SURFACE));
                            }
                            if resp.clicked() {
                                base = *col;
                                state.custom_tint = Some(base);
                                state.color_mode = ColorMode::CustomGradient { base, peak };
                                push_hot_reload(state, audio_worker, coordinator);
                            }
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Peak: ").color(ThemeColors::ON_SURFACE_VARIANT));
                        for (_, col) in crate::views::effects_studio::QUICK_SWATCHES.iter().skip(4).take(6) {
                            let c32 = egui::Color32::from_rgb(col.r, col.g, col.b);
                            let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, Rounding::same(4.0), c32);
                            if peak == *col {
                                ui.painter().rect_stroke(rect, Rounding::same(4.0), Stroke::new(2.0_f32, ThemeColors::ON_SURFACE));
                            }
                            if resp.clicked() {
                                peak = *col;
                                state.custom_peak = Some(peak);
                                state.color_mode = ColorMode::CustomGradient { base, peak };
                                push_hot_reload(state, audio_worker, coordinator);
                            }
                        }
                    });
                }
            });
        });
    });
}
