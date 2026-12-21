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
use ajazz_rgb::effects::{EffectMode, EffectSettings, FrameRenderer};
use ajazz_rgb::layout::TOTAL_LEDS;
use ajazz_rgb::storage::PersistentConfig;
use egui::{vec2, RichText};
use std::str::FromStr;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppTab {
    CustomCanvas,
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
    pub music_state: MusicStudioState,
    party: Option<PartyView>,
    pub sleep_minutes: u8,
    pub status_message: Option<(String, bool)>,
    start_instant: Instant,
    last_status_poll: Instant,
    paused_at: Option<f32>,
    paused_typing: Option<(EffectMode, [Color; TOTAL_LEDS])>,
    reduce: bool,
    transition: Spring,
}

impl Ak820App {
    pub fn new(initial_tab: Option<AppTab>) -> Self {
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

        let sleep_mins = saved_cfg.device.sleep_minutes;

        Self {
            current_tab,
            coordinator,
            audio_worker: AudioVisualizerWorker::new(),
            canvas_state,
            effects_state,
            music_state,
            party: None,
            sleep_minutes: sleep_mins,
            status_message: None,
            start_instant: Instant::now(),
            last_status_poll: Instant::now(),
            paused_at: None,
            paused_typing: None,
            reduce: false,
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
                let _ = self
                    .coordinator
                    .set_effect(&self.effects_state.current_settings);
            }
        }
        self.current_tab = next;
        self.transition = Spring::settled(0.);
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .show_separator_line(false)
            .frame(egui::Frame::none().inner_margin(18.))
            .show(ctx, |ui| {
                let width = ui.available_width();
                let compact = width < 820.;
                let mut next = self.current_tab;
                ui.horizontal_centered(|ui| {
                    ui.set_max_height(40.);
                    let nav_w = (width - 2. * if compact { 126. } else { 205. }).clamp(320., 480.);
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
                            let online =
                                self.coordinator.mode != crate::ipc::ConnectionMode::Disconnected;
                            let (dot, _) =
                                ui.allocate_exact_size(vec2(10., 10.), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                3.5,
                                if online {
                                    ACCENT
                                } else {
                                    egui::Color32::from_rgb(255, 184, 111)
                                },
                            );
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
                    self.party = Some(PartyView::enter(ui.ctx()));
                }
            }
            AppTab::CustomCanvas => keyboard_canvas::paint_controls(
                ui,
                &mut self.canvas_state,
                &mut self.coordinator,
                &mut self.status_message,
            ),
            AppTab::Hardware => device_status::controls(
                ui,
                &mut self.coordinator,
                &mut self.sleep_minutes,
                &mut self.reduce,
                &mut self.status_message,
            ),
        });
    }

    fn preview(&mut self, ui: &mut egui::Ui, stacked: bool) {
        let s = &self.effects_state.current_settings;
        let audio = self.audio_worker.state();
        let paint = self.current_tab == AppTab::CustomCanvas;
        let music = self.current_tab == AppTab::Music;
        let device = self.current_tab == AppTab::Hardware;
        let (heading, description) = match self.current_tab {
            AppTab::Effects => (
                effect_name(s.mode),
                if s.mode.to_typing_mode().is_some() {
                    "Press any key to preview"
                } else {
                    "Built-in lighting"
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

        let animated_effect = self.animated_effect();
        if !stacked {
            let controls = if music {
                252.
            } else if device {
                328.
            } else if paint {
                228.
            } else {
                266.
            };
            ui.add_space(((ui.available_height() - width * 240. / 568. - controls) * 0.46).max(0.));
        }
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                if animated_effect {
                    ui.set_width((ui.available_width() - 165.).max(160.));
                }
                ui.label(RichText::new(heading).font(semibold(if stacked { 22. } else { 30. })));
                ui.add_space(-7.);
                caption(ui, description);
            });
            if animated_effect {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(if self.paused_at.is_some() {
                            "Resume Preview"
                        } else {
                            "Pause Preview"
                        })
                        .clicked()
                    {
                        if let Some(clock) = self.paused_at.take() {
                            self.paused_typing = None;
                            self.start_instant =
                                Instant::now() - std::time::Duration::from_secs_f32(clock);
                        } else {
                            self.paused_at = Some(self.start_instant.elapsed().as_secs_f32());
                        }
                    }
                });
            }
        });
        ui.add_space(if stacked { 10. } else { 26. });
        let clock = self
            .paused_at
            .unwrap_or_else(|| self.start_instant.elapsed().as_secs_f32());
        let time = if s.mode.to_typing_mode().is_some() {
            clock
        } else {
            clock * s.speed as f32 / 4.
                * if s.direction == ajazz_rgb::effects::Direction::Left {
                    -1.
                } else {
                    1.
                }
        };
        if self
            .paused_typing
            .as_ref()
            .is_some_and(|(mode, _)| *mode != s.mode)
        {
            self.paused_typing = None;
        }
        let frame = if (music || device) && audio.is_active {
            audio.frame
        } else if music || device || paint {
            [Color::BLACK; TOTAL_LEDS]
        } else if self.paused_at.is_some() && s.mode.to_typing_mode().is_some() {
            // The typing simulator advances on every render, even at a fixed timestamp.
            let (_, frozen) = self
                .paused_typing
                .get_or_insert_with(|| (s.mode, FrameRenderer::render(s.mode, time, None, 1.)));
            frozen.map(|color| color.scale(s.brightness as f32 / 5.))
        } else {
            FrameRenderer::render(s.mode, time, s.custom_color, s.brightness as f32 / 5.)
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
            surface().inner_margin(14.).show(ui, |ui| {
                music_studio::spectrum(ui, &audio, &self.music_state);
            });
        } else if device {
            ui.vertical_centered(|ui| {
                ui.set_max_width(width);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    device_status::details(ui, &self.coordinator)
                });
            });
        } else {
            crate::views::effects_studio::shortcuts(
                ui,
                &mut self.effects_state,
                &mut self.coordinator,
            );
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
        self.show_studio(ctx);
    }
}

impl Ak820App {
    fn animated_effect(&self) -> bool {
        self.current_tab == AppTab::Effects
            && !matches!(
                self.effects_state.current_settings.mode,
                EffectMode::Static | EffectMode::Off
            )
    }

    fn show_studio(&mut self, ctx: &egui::Context) {
        if let Some(party) = &mut self.party {
            if party.show(ctx, self.audio_worker.state(), &self.coordinator) {
                self.party = None;
            }
            return;
        }
        self.coordinator.sync();
        if !self.audio_worker.is_active() && self.last_status_poll.elapsed().as_secs() >= 5 {
            self.last_status_poll = Instant::now();
            self.coordinator.refresh();
        }
        if self.current_tab == AppTab::Effects
            && self.paused_at.is_none()
            && !ctx.wants_keyboard_input()
        {
            ctx.input(|i| {
                for key in &i.keys_down {
                    if i.key_pressed(*key) {
                        if let Some(k) =
                            ajazz_rgb::layout::find_key_by_name(&format!("{key:?}").to_lowercase())
                        {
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
            });
        }
        let running = self.animated_effect() && self.paused_at.is_none();
        let live = self.audio_worker.is_active() || running;
        let phase = if self.reduce || !(self.animated_effect() || self.audio_worker.is_active()) {
            0.
        } else {
            self.paused_at
                .unwrap_or_else(|| self.start_instant.elapsed().as_secs_f32())
                * 0.18
        };
        crate::atmosphere::paint(ctx, ctx.screen_rect(), phase);
        self.toolbar(ctx);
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
                .default_width(352.)
                .width_range(332.0..=392.)
                .show_separator_line(false)
                .frame(egui::Frame::none().inner_margin(egui::Margin {
                    left: 0.,
                    right: 18.,
                    top: 0.,
                    bottom: 18.,
                }))
                .show(ctx, |ui| {
                    surface()
                        .inner_margin(egui::Margin::symmetric(6., 14.))
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            egui::ScrollArea::vertical()
                                .id_salt(self.current_tab)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    egui::Frame::none()
                                        .inner_margin(egui::Margin::symmetric(16., 4.))
                                        .show(ui, |ui| self.inspector(ui));
                                });
                        });
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("stage", self.current_tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::none()
                            .inner_margin(if narrow { 14. } else { 32. })
                            .show(ui, |ui| {
                                if narrow {
                                    egui::CollapsingHeader::new("Keyboard preview")
                                        .default_open(true)
                                        .show_unindented(ui, |ui| self.preview(ui, true));
                                } else {
                                    self.preview(ui, false);
                                }
                            });
                        if narrow {
                            surface()
                                .outer_margin(14.)
                                .inner_margin(22.)
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    self.inspector(ui);
                                });
                        }
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(if live {
            16
        } else {
            250
        }));
    }
}
