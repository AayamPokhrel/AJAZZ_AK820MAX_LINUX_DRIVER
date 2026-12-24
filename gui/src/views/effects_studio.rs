use crate::ipc::HardwareCoordinator;
use crate::theme::*;
use ajazz_rgb::color::{Color, PaletteColor};
use ajazz_rgb::effects::{EffectMode, EffectSettings};
use ajazz_rgb::factory::FactoryPreview;
use egui::{vec2, Ui};
use std::str::FromStr;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::SystemTime;

pub struct EffectsStudioState {
    pub current_settings: EffectSettings,
    pub preview: FactoryPreview,
    pub is_custom_color: bool,
    pub hex_input: String,
    pub status_message: Option<(String, bool)>, // (message, is_success)
    pending: Option<Receiver<Result<(), String>>>,
    confirm_apply: bool,
    rng_seed: u32,
}

impl Default for EffectsStudioState {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_micros() as u32)
            .unwrap_or(0xFEED_FACE);

        Self {
            current_settings: EffectSettings::default(),
            preview: FactoryPreview::default(),
            is_custom_color: false,
            hex_input: Color::WHITE.to_hex(),
            status_message: None,
            pending: None,
            confirm_apply: false,
            rng_seed: seed,
        }
    }
}

impl EffectsStudioState {
    pub fn apply(&mut self, coordinator: &HardwareCoordinator, confirm: bool) {
        self.pending = Some(coordinator.set_effect(&self.current_settings));
        self.confirm_apply = confirm;
        self.status_message = None;
    }

    fn poll_apply(&mut self) {
        let Some(reply) = &self.pending else { return };
        self.status_message = match reply.try_recv() {
            Ok(Ok(())) => self
                .confirm_apply
                .then(|| ("Lighting sent to keyboard.".into(), true)),
            Ok(Err(error)) => Some((error, false)),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Some(("Lighting worker stopped.".into(), false)),
        };
        self.pending = None;
    }

    pub fn random_color(&mut self) -> Color {
        self.rng_seed = self.rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let h = (self.rng_seed >> 8) as f32 / 16777216.0;
        Color::from_hsv(h, 0.85, 1.0)
    }
}

pub const QUICK_SWATCHES: &[(&str, Color)] = &[
    ("Primary Blue", Color::new(168, 199, 250)),
    ("Teal", Color::new(125, 218, 196)),
    ("Sage Green", Color::new(140, 214, 155)),
    ("Warm Amber", Color::new(242, 201, 102)),
    ("Coral Pink", Color::new(242, 184, 181)),
    ("Lavender", Color::new(208, 188, 255)),
    ("Cyan", Color::new(0, 220, 240)),
    ("Emerald", Color::new(46, 204, 113)),
    ("Sky", Color::new(56, 189, 248)),
    ("Indigo", Color::new(99, 102, 241)),
    ("Rose", Color::new(244, 114, 182)),
    ("Orange", Color::new(249, 115, 22)),
    ("Ice Blue", Color::new(200, 235, 255)),
    ("Pure White", Color::new(255, 255, 255)),
];

const BUILT_IN: &[(EffectMode, &str)] = &[
    (EffectMode::Spectrum, "Spectrum"),
    (EffectMode::Static, "Static"),
    (EffectMode::Breathing, "Breathing"),
    (EffectMode::Windmill, "Windmill"),
    (EffectMode::SineWave, "Sine wave"),
    (EffectMode::TopBottom, "Waterfall"),
    (EffectMode::Galloping, "Storm"),
    (EffectMode::Rain, "Raindrops"),
    (EffectMode::Ripple, "Ripple"),
    (EffectMode::Cross, "Blossom"),
    (EffectMode::KeyBreathing, "Key reactive"),
    (EffectMode::Starry, "Twinkle"),
    (EffectMode::Ejection, "Flash away"),
    (EffectMode::Kaleidoscope, "Kaleidoscope"),
    (EffectMode::RetroSnake, "Retro snake"),
    (EffectMode::NeonStream, "Neon stream"),
    (EffectMode::Scroll, "Scroll"),
    (EffectMode::Off, "Off"),
];
const TYPING: &[(EffectMode, &str)] = &[
    (EffectMode::TypingSplash, "Gradient splash"),
    (EffectMode::TypingRoulette, "Chaos roulette"),
    (EffectMode::TypingShockwave, "Shockwave"),
    (EffectMode::TypingHeatmap, "Heatmap"),
    (EffectMode::TypingMatrix, "Matrix rain"),
    (EffectMode::TypingLaser, "Crossfire"),
    (EffectMode::TypingSparks, "Sparks"),
    (EffectMode::TypingAurora, "Aurora"),
];

pub fn effect_name(mode: EffectMode) -> &'static str {
    BUILT_IN
        .iter()
        .chain(TYPING)
        .find(|e| e.0 == mode)
        .map_or(mode.name(), |e| e.1)
}

const FACTORY_SWATCHES: &[(&str, Color)] = &[
    ("Red", Color::RED),
    ("Green", Color::GREEN),
    ("Blue", Color::BLUE),
    ("Yellow", Color::YELLOW),
    ("Magenta", Color::MAGENTA),
    ("Cyan", Color::CYAN),
    ("White", Color::WHITE),
];

pub fn swatches(ui: &mut Ui, selected: Option<Color>) -> Option<Color> {
    color_swatches(ui, selected, QUICK_SWATCHES)
}

/// User swatches are shared between Lighting and Paint, separate from firmware presets.
pub fn saved_swatches(ui: &mut Ui, color: Color) -> Option<Color> {
    let path = ajazz_rgb::PersistentConfig::config_path()?.with_file_name("colors.json");
    let id = egui::Id::new("saved-colors");
    let mut colors = ui
        .data(|data| data.get_temp::<Vec<Color>>(id))
        .unwrap_or_else(|| {
            let mut list: Vec<Color> = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();
            list.truncate(35);
            ui.data_mut(|data| data.insert_temp(id, list.clone()));
            list
        });
    let selected = ui.push_id(id, |ui| {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if colors.contains(&color) {
                if ui.small_button(tr("Remove saved color")).clicked() {
                    colors.retain(|&c| c != color);
                    changed = true;
                }
            } else if ui
                .add_enabled(
                    colors.len() < 35,
                    egui::Button::new(tr("Save color")).small(),
                )
                .clicked()
            {
                colors.push(color);
                changed = true;
            }
        });
        if changed {
            let result = std::fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| std::fs::write(&path, serde_json::to_vec_pretty(&colors)?));
            if result.is_ok() {
                ui.data_mut(|data| data.insert_temp(id, colors.clone()));
            } else {
                ui.colored_label(ERROR, "Could not save colors.");
            }
        }
        if colors.is_empty() {
            return None;
        }
        let labels: Vec<_> = colors.iter().map(|c| c.to_hex()).collect();
        let items: Vec<_> = labels.iter().map(String::as_str).zip(colors).collect();
        color_swatches(ui, Some(color), &items)
    });
    selected.inner
}

fn color_swatches(ui: &mut Ui, selected: Option<Color>, colors: &[(&str, Color)]) -> Option<Color> {
    let mut result = None;
    let width = ui.available_width() / 7.;
    let height = colors.len().div_ceil(7) as f32 * 36.;
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    for (i, &(label, c)) in colors.iter().enumerate() {
        let center = rect.min
            + vec2(
                (i % 7) as f32 * width + width / 2.,
                (i / 7) as f32 * 36. + 18.,
            );
        let r = egui::Rect::from_center_size(center, vec2(width.min(34.), 34.));
        let resp = ui
            .interact(
                r,
                ui.make_persistent_id(("swatch", i)),
                egui::Sense::click(),
            )
            .on_hover_text(label);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                selected == Some(c),
                label,
            )
        });
        let radius = (width * 0.35).min(12.);
        ui.painter()
            .circle_filled(center, radius, egui::Color32::from_rgb(c.r, c.g, c.b));
        if resp.hovered() || resp.has_focus() || selected == Some(c) {
            ui.painter()
                .circle_stroke(center, radius + 3., egui::Stroke::new(1.5_f32, TEXT));
        }
        if resp.clicked() {
            result = Some(c);
        }
    }
    result
}

pub fn render_effects_studio(
    ui: &mut Ui,
    state: &mut EffectsStudioState,
    coordinator: &mut HardwareCoordinator,
) {
    title(ui, "Lighting");
    let mut typing = state.current_settings.mode.to_typing_mode().is_some();
    let mut changed = segment(
        ui,
        "family",
        &mut typing,
        &[(false, "Built-in"), (true, "Typing")],
    );
    let effects = if typing { TYPING } else { BUILT_IN };
    let s = &mut state.current_settings;
    if changed {
        s.mode = effects[0].0;
    }
    changed |= picker(ui, "Effect", &mut s.mode, effects);
    if s.mode != EffectMode::Off {
        divider(ui);
        changed |= slider(ui, "Brightness", &mut s.brightness, 1..=5, 1.);
        if !typing {
            if s.mode != EffectMode::Static {
                changed |= slider(ui, "Speed", &mut s.speed, 1..=5, 1.);
            }
            if s.mode.needs_factory_stream() {
                caption(ui, "This effect runs through ak820d in the background.");
            }
            if s.mode.is_typing_reactive() {
                caption(
                    ui,
                    "Press a key while this window is focused to preview the effect.",
                );
            }
        }
        if typing {
            caption(
                ui,
                "Typing effects use ak820d, which starts automatically when needed.",
            );
        } else if s.mode.supports_solid() {
            divider(ui);
            ui.label(tr("Color"));
            if segment(
                ui,
                "color_mode",
                &mut state.is_custom_color,
                &[(false, "Rainbow"), (true, "Solid")],
            ) {
                s.custom_color = state
                    .is_custom_color
                    .then(|| Color::from_str(&state.hex_input).unwrap_or(Color::WHITE));
                s.palette_color = PaletteColor::Rainbow;
                changed = true;
            }
            if state.is_custom_color {
                let mut c = s.custom_color.unwrap_or(Color::WHITE);
                let mut picked = false;
                if let Some(next) =
                    color_swatches(ui, s.hardware_palette().to_color(), FACTORY_SWATCHES)
                {
                    c = next;
                    picked = true;
                }
                ui.horizontal(|ui| {
                    picked |= color_well(ui, &mut c);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut state.hex_input)
                            .desired_width(82.)
                            .char_limit(7),
                    );
                    if field.changed() {
                        if let Ok(next) = Color::from_str(&state.hex_input) {
                            c = next;
                            changed = true;
                        }
                    }
                    if ui.button(tr("Random")).clicked() {
                        c = state.random_color();
                        picked = true;
                    }
                });
                if let Some(saved) = saved_swatches(ui, c) {
                    c = saved;
                    picked = true;
                }
                if picked {
                    state.hex_input = c.to_hex();
                    changed = true;
                }
                state.current_settings.custom_color = Some(c);
                if Color::from_str(&state.hex_input).is_err() {
                    ui.colored_label(ERROR, "Enter a hex color like #4080FF.");
                } else if PaletteColor::closest(c).to_color() != Some(c) {
                    let palette = state.current_settings.hardware_palette();
                    caption(
                        ui,
                        &format!("Nearest keyboard preset is {}.", palette.name()),
                    );
                }
            }
        }
    }
    ui.add_space(8.);
    let apply = action(ui, "Apply to Keyboard", true);
    if changed || apply {
        state.apply(coordinator, apply);
    }
    state.poll_apply();
    notice(ui, &state.status_message);
}
