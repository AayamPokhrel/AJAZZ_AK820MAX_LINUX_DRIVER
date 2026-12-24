use crate::{
    audio_worker::AudioVisualizerWorker,
    ipc::HardwareCoordinator,
    theme::*,
    views::{
        device_status,
        effects_studio::{effect_name, render_effects_studio, EffectsStudioState},
        keyboard_canvas::{self, KeyboardCanvasState},
        music_studio::{self, render_music_studio, MusicStudioState},
        party::PartyView,
    },
};
use ajazz_audio::capture::AudioSource;
use ajazz_audio::visualizer::{ColorMode, ColorPalette, VisualizerStyle};
use ajazz_rgb::color::Color;
use ajazz_rgb::effects::{EffectSettings, FrameRenderer};
use ajazz_rgb::layout::TOTAL_LEDS;
use ajazz_rgb::storage::PersistentConfig;
use egui::vec2;
use std::str::FromStr;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppTab {
    CustomCanvas,
    Keys,
    Effects,
    Music,
    Hardware,
}

pub struct Ak820App {
    pub current_tab: AppTab,
    pub coordinator: HardwareCoordinator,
    pub audio_worker: AudioVisualizerWorker,
    pub canvas_state: KeyboardCanvasState,
    pub effects_state: EffectsStudioState,
    board: crate::views::board::Editor,
    pub music_state: MusicStudioState,
    party: Option<PartyView>,
    pub sleep_seconds: u16,
    pub status_message: Option<(String, bool)>,
    start_instant: Instant,
    last_status_poll: Instant,
    paused_at: Option<(f32, f32)>,
    reduce: bool,
    preferences: crate::preferences::Preferences,
    transition: Spring,
}

impl Ak820App {
    pub fn new(_cc: &eframe::CreationContext, initial_tab: Option<AppTab>) -> Self {
        let mut coordinator = HardwareCoordinator::new();
        coordinator.refresh();

        let saved_cfg = PersistentConfig::load();
        let current_tab = initial_tab.unwrap_or_else(|| match saved_cfg.active_category.as_str() {
            "canvas" => AppTab::CustomCanvas,
            "music" => AppTab::Music,
            _ => AppTab::Effects,
        });

        let mut effects_state = EffectsStudioState::default();
        effects_state.current_settings = EffectSettings::from(saved_cfg.lighting.clone());
        if current_tab == AppTab::Effects
            && saved_cfg.active_category == "effect"
            && saved_cfg.lighting.mode.requires_daemon()
        {
            effects_state.apply(&coordinator, false);
        }
        effects_state.is_custom_color = saved_cfg.lighting.custom_color.is_some();
        if let Some(c) = saved_cfg.lighting.custom_color {
            effects_state.hex_input = c.to_hex();
        }

        let mut canvas_state = KeyboardCanvasState::default();
        for (i, hex) in saved_cfg.canvas.colors.iter().enumerate() {
            if i < TOTAL_LEDS {
                if let Ok(c) = Color::from_str(hex) {
                    canvas_state.custom_colors[i] = c;
                }
            }
        }

        let mut music_state = MusicStudioState::default();
        music_state.style =
            VisualizerStyle::from_name(&saved_cfg.music.style).unwrap_or(VisualizerStyle::Spectrum);
        music_state.color_mode = ColorMode::from_name(&saved_cfg.music.color_mode)
            .unwrap_or(ColorMode::Palette(ColorPalette::StockClassic));
        music_state.sensitivity = saved_cfg.music.sensitivity;
        music_state.noise_gate = saved_cfg.music.noise_gate;
        music_state.decay_speed = saved_cfg.music.decay_speed;
        music_state.peak_hold = saved_cfg.music.peak_hold;
        music_state.fps = saved_cfg.music.target_fps;
        music_state.morph_speed = saved_cfg.music.morph_speed;
        music_state.audio_source = match saved_cfg.music.audio_source.as_str() {
            "Microphone" => AudioSource::Microphone,
            _ => AudioSource::SystemLoopback,
        };

        let sleep_seconds = saved_cfg.device.sleep_seconds();
        let preferences = crate::preferences::Preferences::new();
        reduce_motion(&_cc.egui_ctx, preferences.reduce);

        Self {
            current_tab,
            coordinator,
            audio_worker: AudioVisualizerWorker::new(),
            canvas_state,
            effects_state,
            board: Default::default(),
            music_state,
            party: None,
            sleep_seconds,
            status_message: None,
            start_instant: Instant::now(),
            last_status_poll: Instant::now(),
            paused_at: None,
            reduce: preferences.reduce,
            preferences,
            transition: Spring::settled(1.),
        }
    }
    fn navigate(&mut self, next: AppTab) {
        if next == self.current_tab {
            return;
        }
        self.status_message = None;
        let mirror = next == AppTab::CustomCanvas && self.canvas_state.live_mirror;
        if next == AppTab::Effects || mirror {
            if self.audio_worker.is_active() {
                self.audio_worker.stop();
                let _ = self.coordinator.stop_music();
            }
            if mirror {
                self.coordinator
                    .update_custom_live(&self.canvas_state.custom_colors, 5);
            } else {
                self.effects_state.apply(&self.coordinator, false);
            }
        }
        self.current_tab = next;
        self.transition = Spring::settled(0.);
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(egui::Frame::none().fill(BACK).inner_margin(14.))
            .show(ctx, |ui| {
                let width = ui.available_width();
                let compact = width < 820.;
                let mut next = self.current_tab;
                ui.horizontal_centered(|ui| {
                    ui.set_max_height(40.);
                    let nav_w = (width - 2. * if compact { 126. } else { 205. }).clamp(355., 530.);
                    let side = (width - nav_w) / 2. - 8.;
                    ui.allocate_ui_with_layout(
                        vec2(side, 40.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(side);
                            ui.add_space(6.);
                            if !compact {
                                keyboard_icon(ui);
                            }
                            ui.label(egui::RichText::new("AK820 Max").font(semibold(if compact {
                                15.
                            } else {
                                18.
                            })));
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(nav_w, 40.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            segment(
                                ui,
                                "navigation",
                                &mut next,
                                &[
                                    (AppTab::Effects, "Lighting"),
                                    (AppTab::Music, "Audio"),
                                    (AppTab::CustomCanvas, "Paint"),
                                    (AppTab::Keys, "Keys"),
                                    (AppTab::Hardware, "Device"),
                                ],
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(side, 40.),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(side);
                            ui.add_space(6.);
                            if !compact {
                                if let Some(level) = self
                                    .coordinator
                                    .status
                                    .as_ref()
                                    .and_then(|s| s.battery_percentage)
                                {
                                    battery(ui, level);
                                }
                            }
                            caption(ui, device_status::connection(&self.coordinator));
                        },
                    );
                });
                self.navigate(next);
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        if !self.reduce {
            ui.set_opacity(0.45 + 0.55 * self.transition.x);
            ui.add_space(6. * (1. - self.transition.x));
        }
        ui.push_id(self.current_tab, |ui| match self.current_tab {
            AppTab::Effects => {
                render_effects_studio(ui, &mut self.effects_state, &mut self.coordinator)
            }
            AppTab::Music => {
                if render_music_studio(
                    ui,
                    &mut self.music_state,
                    &mut self.coordinator,
                    &mut self.audio_worker,
                ) {
                    self.party = Some(PartyView::enter(
                        ui.ctx(),
                        self.audio_worker.visual_input(),
                        self.music_state.sensitivity,
                        self.music_state.noise_gate,
                    ));
                }
            }
            AppTab::CustomCanvas => keyboard_canvas::paint_controls(
                ui,
                &mut self.canvas_state,
                &mut self.coordinator,
                &mut self.status_message,
            ),
            AppTab::Keys => self.board.controls(ui, &self.coordinator),
            AppTab::Hardware => {
                device_status::controls(
                    ui,
                    &mut self.coordinator,
                    &mut self.sleep_seconds,
                    &mut self.reduce,
                    &mut self.status_message,
                );
                self.preferences.controls(ui, self.reduce);
            }
        });
    }

    fn preview(&mut self, ui: &mut egui::Ui, stacked: bool) {
        if self.current_tab == AppTab::Keys {
            self.board.stage(ui, &mut self.canvas_state);
            return;
        }
        let s = &self.effects_state.current_settings;
        let audio = self.audio_worker.state();
        let paint = self.current_tab == AppTab::CustomCanvas;
        let music = self.current_tab == AppTab::Music;
        let device = self.current_tab == AppTab::Hardware;
        let (heading, description) = match self.current_tab {
            AppTab::Effects => (
                effect_name(s.mode),
                if s.mode.is_typing_reactive() {
                    "Press any key to preview"
                } else {
                    "Lighting preview"
                },
            ),
            AppTab::Music => (
                music_studio::style_name(self.music_state.style),
                if audio.is_active {
                    self.music_state.audio_source.name()
                } else {
                    "Start the visualizer to see the spectrum"
                },
            ),
            AppTab::CustomCanvas => ("Paint", "Click keys or drag to select a group"),
            AppTab::Keys => unreachable!(),
            AppTab::Hardware => ("AJAZZ AK820 Max", "75% mechanical keyboard"),
        };
        let limit = if device {
            510.
        } else if stacked && !paint {
            (ui.ctx().screen_rect().height() * 0.88).max(425.)
        } else {
            1080.
        };
        let width = ui.available_width().min(limit);
        let space = if stacked {
            0.
        } else {
            (ui.available_height()
                - width * 240. / 568.
                - if music {
                    226.
                } else if device {
                    304.
                } else if paint {
                    207.
                } else {
                    160.
                })
            .max(0.)
                * 0.45
        };
        ui.add_space(space);
        if !stacked {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(tr(heading)).font(semibold(28.)));
                ui.add_space(-6.);
                caption(ui, description);
            });
            ui.add_space(28.);
        } else if paint {
            caption(ui, description);
        }
        let (clock, stream_clock) = self.paused_at.unwrap_or_else(|| {
            (
                self.start_instant.elapsed().as_secs_f32(),
                ajazz_rgb::factory::stream_clock(),
            )
        });
        let frame = if (music || device) && audio.is_active {
            audio.frame
        } else if music || device || paint {
            [Color::BLACK; TOTAL_LEDS]
        } else if s.mode.to_typing_mode().is_some() {
            FrameRenderer::render(s.mode, clock, s.custom_color, s.brightness as f32 / 5.)
        } else {
            self.effects_state.preview.frame(
                s,
                if s.mode.needs_factory_stream() {
                    stream_clock
                } else {
                    clock
                },
            )
        };
        ui.vertical_centered(|ui| {
            ui.set_max_width(width);
            keyboard_canvas::render_keyboard(ui, &mut self.canvas_state, &frame, paint);
        });
        ui.add_space(if stacked { 12. } else { 30. });
        if paint {
            keyboard_canvas::selection(ui, &mut self.canvas_state);
        } else if music {
            if stacked && !audio.is_active {
                return;
            }
            music_studio::spectrum(ui, &audio, &self.music_state);
        } else if device {
            ui.vertical_centered(|ui| {
                ui.set_max_width(width);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    device_status::details(ui, &self.coordinator)
                });
            });
        } else if !matches!(
            s.mode,
            ajazz_rgb::effects::EffectMode::Static | ajazz_rgb::effects::EffectMode::Off
        ) {
            ui.vertical_centered(|ui| {
                if ui
                    .button(if self.paused_at.is_some() {
                        "Resume Preview"
                    } else {
                        "Pause Preview"
                    })
                    .clicked()
                {
                    if self.paused_at.take().is_some() {
                        self.start_instant =
                            Instant::now() - std::time::Duration::from_secs_f32(clock);
                    } else {
                        self.paused_at = Some((clock, stream_clock));
                    }
                }
            });
        }
    }
}

fn keyboard_icon(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(26., 18.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_stroke(r, 4., egui::Stroke::new(1.5_f32, TEXT));
    for i in 0..5 {
        for j in 0..2 {
            p.circle_filled(
                r.min + vec2(5. + i as f32 * 4., 5. + j as f32 * 4.),
                1.,
                TEXT,
            );
        }
    }
    p.rect_filled(
        egui::Rect::from_center_size(r.center() + vec2(0., 4.), vec2(12., 1.6)),
        1.,
        TEXT,
    );
}

fn battery(ui: &mut egui::Ui, level: u8) {
    let (r, response) = ui.allocate_exact_size(vec2(23., 12.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_stroke(r, 3., egui::Stroke::new(1.0_f32, MUTED));
    p.rect_filled(
        egui::Rect::from_center_size(r.right_center() + vec2(2., 0.), vec2(1.5, 5.)),
        1.,
        MUTED,
    );
    let mut fill = r.shrink(2.);
    fill.set_width(fill.width() * level.min(100) as f32 / 100.);
    p.rect_filled(fill, 1.5, TEXT);
    response.on_hover_text(format!("Battery {level}%"));
    caption(ui, format!("{level}%"));
}

impl eframe::App for Ak820App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.preferences.handle_close(ctx, _frame);
        self.coordinator.sync();
        if let Some(party) = &mut self.party {
            if party.show(
                ctx,
                self.audio_worker.state(),
                &self.coordinator,
                &mut self.music_state.graphic,
                self.music_state.sensitivity,
                self.music_state.noise_gate,
            ) {
                self.party = None;
            }
            return;
        }
        if !self.audio_worker.is_active() && self.last_status_poll.elapsed().as_secs() >= 5 {
            self.last_status_poll = Instant::now();
            self.coordinator.refresh();
        }
        if self.current_tab == AppTab::Effects && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                let mode = self.effects_state.current_settings.mode;
                if mode.to_typing_mode().is_some() {
                    for key in &i.keys_down {
                        if i.key_pressed(*key) {
                            if let Some(k) = ajazz_rgb::layout::find_key_by_name(
                                &format!("{key:?}").to_lowercase(),
                            ) {
                                FrameRenderer::on_preview_key_press(
                                    k.hw_idx,
                                    k.row,
                                    k.col,
                                    k.rect.center_x(),
                                    k.rect.center_y(),
                                );
                            }
                        }
                    }
                    return;
                }
                if !mode.is_typing_reactive() || self.paused_at.is_some() {
                    return;
                }
                for event in &i.events {
                    let egui::Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        repeat: false,
                        ..
                    } = event
                    else {
                        continue;
                    };
                    let key = physical_key.unwrap_or(*key);
                    let name = match key {
                        egui::Key::Escape => "esc",
                        egui::Key::Delete => "del",
                        egui::Key::PageUp => "pgup",
                        egui::Key::PageDown => "pgdn",
                        egui::Key::Backtick => "grave",
                        egui::Key::OpenBracket => "lbracket",
                        egui::Key::CloseBracket => "rbracket",
                        egui::Key::Equals => "equal",
                        _ => key.name(),
                    };
                    if let Some(k) = ajazz_rgb::layout::find_key_by_name(name) {
                        self.effects_state.preview.press(
                            mode,
                            k,
                            self.start_instant.elapsed().as_secs_f32(),
                        );
                    }
                }
            });
        }
        self.toolbar(ctx);
        if self.current_tab == AppTab::Keys {
            self.board.poll(&self.coordinator, &mut self.sleep_seconds);
        } else {
            self.board.stop_recording();
        }
        if !self.reduce && self.transition.x < 0.999 {
            self.transition
                .step(1., ctx.input(|i| i.stable_dt.min(0.05)));
            ctx.request_repaint();
        } else {
            self.transition = Spring::settled(1.);
        }
        let narrow = ctx.screen_rect().width() < 870.;
        if !narrow {
            egui::SidePanel::right("settings")
                .default_width(320.)
                .width_range(304.0..=380.)
                .frame(egui::Frame::none().fill(PANEL))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(self.current_tab)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::none()
                                .inner_margin(24.)
                                .show(ui, |ui| self.inspector(ui));
                        });
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BACK))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("stage", self.current_tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::none()
                            .inner_margin(if narrow { 14. } else { 32. })
                            .show(ui, |ui| {
                                if narrow && self.current_tab != AppTab::Keys {
                                    egui::CollapsingHeader::new("Keyboard preview")
                                        .default_open(true)
                                        .show_unindented(ui, |ui| self.preview(ui, true));
                                } else {
                                    self.preview(ui, false);
                                }
                            });
                        if narrow {
                            egui::Frame::none()
                                .fill(PANEL)
                                .inner_margin(28.)
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    self.inspector(ui);
                                });
                        }
                    });
            });
        let live = self.audio_worker.is_active()
            || (self.current_tab == AppTab::Effects && self.paused_at.is_none());
        ctx.request_repaint_after(std::time::Duration::from_millis(if live {
            16
        } else {
            250
        }));
    }
}
