use crate::ipc::HardwareCoordinator;
use crate::theme::*;
use ajazz_rgb::color::{Color, PaletteColor};
use ajazz_rgb::effects::{Direction, EffectMode, EffectSettings};
use egui::{vec2, Ui};
use std::str::FromStr;
use std::time::SystemTime;

pub struct EffectsStudioState {
    pub current_settings: EffectSettings,
    pub is_custom_color: bool,
    pub hex_input: String,
    pub status_message: Option<(String, bool)>, // (message, is_success)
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
            is_custom_color: false,
            hex_input: "#A8C7FA".to_string(),
            status_message: None,
            rng_seed: seed,
        }
    }
}

impl EffectsStudioState {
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
    (EffectMode::RippleLr, "Horizontal ripple"),
    (EffectMode::RippleUd, "Vertical ripple"),
    (EffectMode::Cross, "Blossom"),
    (EffectMode::KeyBreathing, "Key reactive"),
    (EffectMode::Starry, "Twinkle"),
    (EffectMode::Ejection, "Flash away"),
    (EffectMode::Kaleidoscope, "Kaleidoscope"),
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

pub fn swatches(ui: &mut Ui, selected: Option<Color>) -> Option<Color> {
    let mut result = None;
    let width = ui.available_width() / 7.;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.), egui::Sense::hover());
    for (i, &(label, c)) in QUICK_SWATCHES.iter().enumerate() {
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
                ui.label("Direction");
                changed |= segment(
                    ui,
                    "direction",
                    &mut s.direction,
                    &[(Direction::Left, "Left"), (Direction::Right, "Right")],
                );
            }
            divider(ui);
            ui.label("Color");
            if segment(
                ui,
                "color_mode",
                &mut state.is_custom_color,
                &[(false, "Rainbow"), (true, "Solid")],
            ) {
                s.custom_color = state
                    .is_custom_color
                    .then(|| Color::from_str(&state.hex_input).unwrap_or(QUICK_SWATCHES[0].1));
                s.palette_color = PaletteColor::Rainbow;
                changed = true;
            }
            if state.is_custom_color {
                let mut c = s.custom_color.unwrap_or(QUICK_SWATCHES[0].1);
                let mut picked = false;
                if let Some(next) = swatches(ui, Some(c)) {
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
                    if ui.button("Random").clicked() {
                        c = state.random_color();
                        picked = true;
                    }
                });
                if picked {
                    state.hex_input = c.to_hex();
                    changed = true;
                }
                state.current_settings.custom_color = Some(c);
                if Color::from_str(&state.hex_input).is_err() {
                    ui.colored_label(ERROR, "Enter a hex color like #4080FF.");
                }
            }
        } else {
            caption(
                ui,
                "Run the background daemon for typing effects on the keyboard.",
            );
        }
    }
    ui.add_space(8.);
    let apply = action(ui, "Apply to Keyboard", true);
    if changed || apply {
        send(state, coordinator, apply);
    }
    notice(ui, &state.status_message);
}

fn send(state: &mut EffectsStudioState, coordinator: &mut HardwareCoordinator, apply: bool) {
    state.status_message = match coordinator.set_effect(&state.current_settings) {
        Ok(()) if apply => Some(("Lighting sent to keyboard.".into(), true)),
        Ok(()) => None,
        Err(_) => Some(("Preview only. Connect a keyboard to apply.".into(), false)),
    };
}

/// A small, static sample of each built-in pattern. Use the same renderer as
/// the main preview, independently of the user's current brightness and tint.
pub fn shortcuts(ui: &mut Ui, state: &mut EffectsStudioState, hw: &mut HardwareCoordinator) {
    if let Some(mode) = pattern_row(ui, state.current_settings.mode) {
        state.current_settings.mode = mode;
        send(state, hw, false);
    }
}

fn pattern_row(ui: &mut Ui, current: EffectMode) -> Option<EffectMode> {
    let mut next = None;
    use ajazz_rgb::{effects::FrameRenderer, layout::KEYS};
    use egui::{Color32, Rect, Sense, Stroke};
    const PATTERNS: [EffectMode; 4] = [
        EffectMode::Spectrum,
        EffectMode::SineWave,
        EffectMode::RippleLr,
        EffectMode::Starry,
    ];
    static SAMPLES: std::sync::OnceLock<[[Color; ajazz_rgb::layout::TOTAL_LEDS]; 4]> =
        std::sync::OnceLock::new();
    let samples =
        SAMPLES.get_or_init(|| PATTERNS.map(|mode| FrameRenderer::render(mode, 1.2, None, 1.)));
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::hover());
    let width = (row.width() - 30.) / 4.;
    for (i, mode) in PATTERNS.into_iter().enumerate() {
        let tile = Rect::from_min_size(
            row.min + vec2((width + 10.) * i as f32, 0.),
            vec2(width, row.height()),
        );
        let selected = current == mode;
        let name = effect_name(mode);
        let response = ui
            .interact(tile, ui.make_persistent_id(("pattern", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, name)
        });
        if response.clicked() && !selected {
            next = Some(mode);
        }
        let p = ui.painter();
        let focus = response.hovered() || response.has_focus();
        let lift = animated(ui, response.id.with("lift"), if focus { 1. } else { 0. });
        // The hit target stays fixed while its surface rises.
        let tile = tile.translate(vec2(0., -4. * lift));
        p.rect(
            tile,
            14.,
            if focus {
                WELL
            } else {
                Color32::from_rgba_unmultiplied(14, 20, 36, 202)
            },
            Stroke::new(
                if selected { 1.6_f32 } else { 1. },
                if focus {
                    TEXT
                } else if selected {
                    ACCENT
                } else {
                    LINE
                },
            ),
        );
        let sample = &samples[i];
        let area = tile.shrink2(vec2(12., 13.));
        for key in KEYS {
            let c = sample[key.hw_idx];
            let pos = area.min
                + vec2(
                    (key.rect.center_x() - 16.) / 568. * area.width(),
                    (key.rect.center_y() - 28.) / 240. * 42.,
                );
            let radius = (area.width() / 45.).min(2.4);
            let ink = Color32::from_rgb(c.r, c.g, c.b);
            p.circle_filled(pos, radius * 1.7, ink.gamma_multiply(0.18));
            p.circle_filled(pos, radius, ink);
        }
        p.text(
            tile.center_bottom() - vec2(0., 20.),
            egui::Align2::CENTER_CENTER,
            if mode == EffectMode::RippleLr && width < 138. {
                "Ripple"
            } else {
                name
            },
            semibold(13.),
            if selected { ACCENT } else { TEXT },
        );
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, PointerButton, RawInput, Rect};

    #[test]
    fn miniatures_select_the_displayed_effect_at_compact_and_desktop_widths() {
        for width in [410., 760.] {
            let ctx = Context::default();
            setup_fonts(&ctx);
            let mut current = EffectMode::TypingAurora;
            let mut render = |events| {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 120.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::none())
                            .show(ctx, |ui| {
                                if let Some(mode) = pattern_row(ui, current) {
                                    current = mode;
                                }
                            });
                    },
                );
                current
            };
            assert_eq!(render(vec![]), EffectMode::TypingAurora);
            for (index, mode) in [
                EffectMode::Spectrum,
                EffectMode::SineWave,
                EffectMode::RippleLr,
                EffectMode::Starry,
            ]
            .into_iter()
            .enumerate()
            {
                let pos = egui::pos2(width * (index as f32 + 0.5) / 4., 46.);
                let click = |pressed| {
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]
                };
                render(click(true));
                assert_eq!(render(click(false)), mode);
            }
        }
    }
}
