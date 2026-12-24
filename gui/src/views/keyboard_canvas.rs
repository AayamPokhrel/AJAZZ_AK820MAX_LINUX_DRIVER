use crate::{ipc::HardwareCoordinator, theme::*, views::effects_studio::swatches};
use ajazz_rgb::color::Color;
use ajazz_rgb::layout::{KEYS, TOTAL_LEDS};
use egui::{vec2, Color32, Pos2, Rect, Sense, Stroke, Ui};
use std::collections::HashSet;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetSelection {
    Wasd,
    Arrows,
    FunctionRow,
    NumberRow,
    Alphas,
    Modifiers,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientDirection {
    Horizontal,
    Vertical,
    Radial,
    Diagonal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetTheme {
    Cyberpunk,
    Synthwave,
    ThermalFlame,
    OceanicIce,
    MatrixTerminal,
    GamerWasd,
}

pub struct KeyboardCanvasState {
    tool: Tool,
    brush: Color,
    /// Currently selected key names
    pub selected_keys: HashSet<&'static str>,
    /// Per-key custom painted colors indexed by key.hw_idx (0..108)
    pub custom_colors: [Color; TOTAL_LEDS],
    /// Marquee drag selection box start position
    drag_start: Option<Pos2>,
    /// Gradient Generator State
    pub gradient_c1: Color,
    pub gradient_c2: Color,
    pub gradient_c3: Option<Color>,
    pub gradient_dir: GradientDirection,
    pub gradient_selected_only: bool,
    /// Live Mirroring toggle: immediately push to physical hardware
    pub live_mirror: bool,
    /// Internal PRNG state
    rng_state: u32,
}

impl Default for KeyboardCanvasState {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_micros() as u32)
            .unwrap_or(0xCAFE_BABE);

        Self {
            tool: Tool::Solid,
            brush: Color::new(168, 199, 250),
            selected_keys: HashSet::new(),
            custom_colors: [Color::new(168, 199, 250); TOTAL_LEDS],
            drag_start: None,
            gradient_c1: Color::new(168, 199, 250), // M3 Primary
            gradient_c2: Color::new(125, 218, 196), // M3 Tertiary
            gradient_c3: None,
            gradient_dir: GradientDirection::Horizontal,
            gradient_selected_only: false,
            live_mirror: true,
            rng_state: seed,
        }
    }
}

impl KeyboardCanvasState {
    pub fn next_rand(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        (self.rng_state >> 8) as f32 / 16777216.0
    }

    pub fn select_preset(&mut self, preset: PresetSelection) {
        self.selected_keys.clear();
        for key in KEYS {
            let matches = match preset {
                PresetSelection::Wasd => matches!(key.name, "w" | "a" | "s" | "d"),
                PresetSelection::Arrows => matches!(key.name, "up" | "down" | "left" | "right"),
                PresetSelection::FunctionRow => key.row == 0,
                PresetSelection::NumberRow => key.row == 1,
                PresetSelection::Alphas => {
                    key.name.len() == 1 && key.name.as_bytes()[0].is_ascii_alphabetic()
                }
                PresetSelection::Modifiers => matches!(
                    key.name,
                    "lctrl" | "rctrl" | "lalt" | "ralt" | "lwin" | "fn" | "lshift" | "rshift"
                ),
                PresetSelection::All => true,
            };
            if matches {
                self.selected_keys.insert(key.name);
            }
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_keys.clear();
    }

    pub fn paint_selected(&mut self, color: Color) {
        let has_selection = !self.selected_keys.is_empty();
        for key in KEYS {
            if (!has_selection || self.selected_keys.contains(key.name)) && key.hw_idx < TOTAL_LEDS
            {
                self.custom_colors[key.hw_idx] = color;
            }
        }
    }

    pub fn randomize_all(&mut self) {
        for key in KEYS {
            let h = self.next_rand();
            let s = 0.80 + self.next_rand() * 0.20;
            let v = 0.95;
            self.custom_colors[key.hw_idx] = Color::from_hsv(h, s, v);
        }
    }

    pub fn randomize_selected(&mut self) {
        let has_selection = !self.selected_keys.is_empty();
        for key in KEYS {
            if !has_selection || self.selected_keys.contains(key.name) {
                let h = self.next_rand();
                let s = 0.80 + self.next_rand() * 0.20;
                let v = 0.95;
                self.custom_colors[key.hw_idx] = Color::from_hsv(h, s, v);
            }
        }
    }

    pub fn apply_spatial_gradient(
        &mut self,
        c1: Color,
        c2: Color,
        c3_opt: Option<Color>,
        dir: GradientDirection,
        selected_only: bool,
    ) {
        let min_x = 20.0f32;
        let max_x = 570.0f32;
        let min_y = 30.0f32;
        let max_y = 230.0f32;

        let center_x = (min_x + max_x) * 0.5;
        let center_y = (min_y + max_y) * 0.5;
        let max_radius = ((max_x - center_x).powi(2) + (max_y - center_y).powi(2)).sqrt();

        for key in KEYS {
            if selected_only && !self.selected_keys.contains(key.name) {
                continue;
            }

            let kx = key.rect.center_x();
            let ky = key.rect.center_y();

            let factor = match dir {
                GradientDirection::Horizontal => ((kx - min_x) / (max_x - min_x)).clamp(0.0, 1.0),
                GradientDirection::Vertical => ((ky - min_y) / (max_y - min_y)).clamp(0.0, 1.0),
                GradientDirection::Radial => {
                    let dist = ((kx - center_x).powi(2) + (ky - center_y).powi(2)).sqrt();
                    (dist / max_radius).clamp(0.0, 1.0)
                }
                GradientDirection::Diagonal => {
                    let norm_x = ((kx - min_x) / (max_x - min_x)).clamp(0.0, 1.0);
                    let norm_y = ((ky - min_y) / (max_y - min_y)).clamp(0.0, 1.0);
                    ((norm_x + norm_y) * 0.5).clamp(0.0, 1.0)
                }
            };

            let color = match c3_opt {
                None => c1.lerp(c2, factor),
                Some(c3) => {
                    if factor < 0.5 {
                        c1.lerp(c2, factor * 2.0)
                    } else {
                        c2.lerp(c3, (factor - 0.5) * 2.0)
                    }
                }
            };

            if key.hw_idx < TOTAL_LEDS {
                self.custom_colors[key.hw_idx] = color;
            }
        }
    }

    pub fn randomize_gradient(&mut self, selected_only: bool) {
        let c1 = Color::from_hsv(self.next_rand(), 0.85, 1.0);
        let c2 = Color::from_hsv((self.next_rand() + 0.3) % 1.0, 0.85, 1.0);
        let c3 = if self.next_rand() > 0.5 {
            Some(Color::from_hsv((self.next_rand() + 0.6) % 1.0, 0.85, 1.0))
        } else {
            None
        };

        let dirs = [
            GradientDirection::Horizontal,
            GradientDirection::Vertical,
            GradientDirection::Radial,
            GradientDirection::Diagonal,
        ];
        let dir = dirs[(self.next_rand() * 4.0) as usize % 4];

        self.gradient_c1 = c1;
        self.gradient_c2 = c2;
        self.gradient_c3 = c3;
        self.gradient_dir = dir;

        self.apply_spatial_gradient(c1, c2, c3, dir, selected_only);
    }

    pub fn apply_preset_theme(&mut self, theme: PresetTheme) {
        let ([c1, c2, c3], dir) = theme.colors();
        if theme != PresetTheme::GamerWasd {
            self.apply_spatial_gradient(c1, c2, Some(c3), dir, false);
            return;
        }
        let [wasd_red, arrow_gold, mod_purple] = [c1, c2, c3];
        let alpha_cyan = Color::new(50, 150, 255);
        for key in KEYS {
            let col = if matches!(key.name, "w" | "a" | "s" | "d") {
                wasd_red
            } else if matches!(key.name, "up" | "down" | "left" | "right") {
                arrow_gold
            } else if matches!(
                key.name,
                "lctrl"
                    | "rctrl"
                    | "lalt"
                    | "ralt"
                    | "lwin"
                    | "fn"
                    | "lshift"
                    | "rshift"
                    | "esc"
                    | "enter"
                    | "backspace"
                    | "tab"
                    | "capslock"
            ) {
                mod_purple
            } else {
                alpha_cyan
            };
            self.custom_colors[key.hw_idx] = col;
        }
    }
}

impl PresetTheme {
    fn colors(self) -> ([Color; 3], GradientDirection) {
        match self {
            Self::Cyberpunk => (
                [
                    Color::new(0, 242, 254),
                    Color::new(255, 0, 127),
                    Color::new(168, 85, 247),
                ],
                GradientDirection::Diagonal,
            ),
            Self::Synthwave => (
                [
                    Color::new(255, 105, 180),
                    Color::new(147, 51, 234),
                    Color::new(59, 130, 246),
                ],
                GradientDirection::Vertical,
            ),
            Self::ThermalFlame => (
                [
                    Color::new(255, 220, 0),
                    Color::new(255, 69, 0),
                    Color::new(139, 0, 0),
                ],
                GradientDirection::Radial,
            ),
            Self::OceanicIce => (
                [
                    Color::new(125, 218, 196),
                    Color::new(56, 189, 248),
                    Color::new(30, 58, 138),
                ],
                GradientDirection::Horizontal,
            ),
            Self::MatrixTerminal => (
                [
                    Color::new(0, 255, 128),
                    Color::new(0, 128, 64),
                    Color::new(0, 40, 20),
                ],
                GradientDirection::Vertical,
            ),
            Self::GamerWasd => (
                [
                    Color::new(255, 50, 50),
                    Color::new(255, 200, 0),
                    Color::new(138, 43, 226),
                ],
                GradientDirection::Horizontal,
            ),
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tool {
    #[default]
    Solid,
    Gradient,
    Themes,
}

pub fn render_keyboard(
    ui: &mut Ui,
    state: &mut KeyboardCanvasState,
    frame: &[Color; TOTAL_LEDS],
    custom: bool,
) {
    draw_keyboard(ui, state, frame, custom, None);
}

pub fn draw_keyboard(
    ui: &mut Ui,
    state: &mut KeyboardCanvasState,
    frame: &[Color; TOTAL_LEDS],
    custom: bool,
    mut assignment: Option<&mut usize>,
) {
    let width = ui.available_width();
    let scale = (width / 568.).min(1.95);
    let size = vec2(568., 240.) * scale;
    let (slot, response) = ui.allocate_exact_size(
        vec2(width, size.y),
        if assignment.is_some() {
            Sense::click()
        } else if custom {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let rect = Rect::from_center_size(slot.center(), size);
    let p = ui.painter();
    let point = |x, y| rect.min + vec2(x, y) * scale;
    for i in 1..=12 {
        p.rect_filled(
            rect.translate(vec2(0., 8. * scale)).expand(i as f32 * 1.5),
            16. + i as f32,
            Color32::from_black_alpha(11),
        );
    }
    p.rect(
        rect,
        14. * scale,
        Color32::from_gray(56),
        Stroke::new(1.0_f32, Color32::from_gray(105)),
    );
    p.rect_filled(rect.shrink(2. * scale), 12. * scale, Color32::from_gray(32));
    p.rect_filled(rect.shrink(7. * scale), 8. * scale, Color32::from_gray(10));

    let knob = point(537., 29.);
    p.circle_filled(knob, 18. * scale, Color32::BLACK);
    for i in 0..48 {
        let d = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 48.);
        p.line_segment(
            [knob + d * 14. * scale, knob + d * 16. * scale],
            Stroke::new(scale, Color32::from_gray(131)),
        );
    }
    p.circle(knob, 14. * scale, LINE, Stroke::new(scale, MUTED));
    p.line_segment(
        [knob - vec2(0., 7. * scale), knob - vec2(0., 12. * scale)],
        Stroke::new(1.8 * scale, TEXT),
    );

    let pointer = response.interact_pointer_pos();
    if response.drag_started() {
        state.drag_start = ui.input(|i| i.pointer.press_origin());
    }
    let marquee = state
        .drag_start
        .zip(pointer)
        .map(|(a, b)| Rect::from_two_pos(a, b).intersect(rect));
    let hover = response.hover_pos();
    if let Some(slot) = assignment.as_deref_mut() {
        if response.clicked() && hover.is_some_and(|pt| pt.distance(knob) < 18. * scale) {
            *slot = ajazz_hid::board::KNOB;
        }
        if *slot == ajazz_hid::board::KNOB {
            p.circle_stroke(knob, 18. * scale, Stroke::new(2.0_f32, TEXT));
        }
    }
    for key in KEYS {
        let k = key.rect;
        let cap = Rect::from_min_size(point(k.x - 16., k.y - 28.), vec2(k.w, k.h) * scale)
            .shrink(2.1 * scale);
        let over = (custom || assignment.is_some()) && hover.is_some_and(|pos| cap.contains(pos));
        if over && response.clicked() {
            if let Some(slot) = assignment.as_deref_mut() {
                *slot = key.hw_idx;
            }
        }
        if custom && over && response.clicked() && !state.selected_keys.remove(key.name) {
            state.selected_keys.insert(key.name);
        }
        if custom && response.drag_stopped() && marquee.is_some_and(|m| m.intersects(cap)) {
            state.selected_keys.insert(key.name);
        }
        let selected = (custom && state.selected_keys.contains(key.name))
            || assignment.as_deref() == Some(&key.hw_idx);
        let led = if custom {
            state.custom_colors[key.hw_idx]
        } else {
            frame[key.hw_idx]
        };
        let tint = |base: u8, x: f32| {
            let c = Color::new(base, base, base).lerp(led, x);
            Color32::from_rgb(c.r, c.g, c.b)
        };
        let radius = 4. * scale;
        let glow = Color32::from_rgb(led.r, led.g, led.b);
        p.rect_filled(cap.expand(1.1 * scale), radius, glow.gamma_multiply(0.34));
        p.rect_filled(cap, radius, tint(39, 0.68));
        let top = cap
            .shrink2(vec2(0.8, 1.6) * scale)
            .translate(vec2(0., -0.8 * scale));
        p.rect(
            top,
            radius,
            tint(if over { 85 } else { 45 }, if custom { 0.42 } else { 0.11 }),
            Stroke::new(0.7 * scale, tint(82, 0.36)),
        );
        if selected || over {
            p.rect_stroke(
                cap.expand(0.6 * scale),
                radius,
                Stroke::new(if selected { 2.0_f32 } else { 1. }, TEXT),
            );
        }
        if matches!(key.name, "up" | "down" | "left" | "right") {
            let d = match key.name {
                "left" => vec2(-1., 0.),
                "right" => vec2(1., 0.),
                "up" => vec2(0., -1.),
                _ => vec2(0., 1.),
            };
            let tip = top.center() + d * 4.5 * scale;
            let stroke = Stroke::new(1.2 * scale, TEXT);
            p.line_segment([top.center() - d * 4.5 * scale, tip], stroke);
            for sign in [-1., 1.] {
                p.line_segment([tip, tip + (-d + d.rot90() * sign) * 3.5 * scale], stroke);
            }
        } else if key.name == "space" {
            p.rect_filled(
                Rect::from_center_size(top.center(), vec2(23., 1.6) * scale),
                1.,
                tint(205, 0.42),
            );
        } else {
            let len = key.label.chars().count();
            let label = if len == 2 && key.label.is_ascii() && key.row != 0 && key.name != "fn" {
                &key.label[..1]
            } else {
                key.label
            };
            let font = if len > 3 {
                8.5
            } else if len == 1 {
                11.5
            } else {
                10.
            };
            p.text(
                top.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional((font * scale).clamp(7., 17.)),
                tint(252, 0.16),
            );
        }
    }
    if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
        state.drag_start = None;
    }
    if response.dragged() {
        if let Some(m) = marquee {
            p.rect(
                m,
                3.,
                Color32::from_white_alpha(28),
                Stroke::new(1.0_f32, TEXT),
            );
        }
    }
}

pub fn selection(ui: &mut Ui, s: &mut KeyboardCanvasState) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = 8.;
        if ui.available_width() > 580. {
            ui.add_space((ui.available_width() - 580.) / 2.);
        }
        for (name, preset) in [
            ("WASD", PresetSelection::Wasd),
            ("Arrows", PresetSelection::Arrows),
            ("F keys", PresetSelection::FunctionRow),
            ("Numbers", PresetSelection::NumberRow),
            ("Letters", PresetSelection::Alphas),
            ("Modifiers", PresetSelection::Modifiers),
            ("All", PresetSelection::All),
        ] {
            if ui.button(name).clicked() {
                s.select_preset(preset);
            }
        }
        if ui.button(tr("Deselect")).clicked() {
            s.clear_selection();
        }
    });
}

pub fn paint_controls(
    ui: &mut Ui,
    s: &mut KeyboardCanvasState,
    hw: &mut HardwareCoordinator,
    msg: &mut Option<(String, bool)>,
) {
    title(ui, "Key Colors");
    segment(
        ui,
        "paint_tool",
        &mut s.tool,
        &[
            (Tool::Solid, "Solid"),
            (Tool::Gradient, "Gradient"),
            (Tool::Themes, "Themes"),
        ],
    );
    let before = s.custom_colors;
    let n = s.selected_keys.len();
    let selected = n > 0;
    let scope = if selected {
        format!("{} selected", n)
    } else {
        "All keys".into()
    };
    ui.add_space(4.);
    match s.tool {
        Tool::Solid => {
            caption(ui, scope);
            if let Some(c) = swatches(ui, Some(s.brush)) {
                s.brush = c;
                s.paint_selected(c);
            }
            ui.horizontal(|ui| {
                if color_well(ui, &mut s.brush) {
                    s.paint_selected(s.brush);
                }
                ui.label(s.brush.to_hex());
                if ui.button(tr("Paint")).clicked() {
                    s.paint_selected(s.brush);
                }
            });
            if let Some(saved) = super::effects_studio::saved_swatches(ui, s.brush) {
                s.brush = saved;
                s.paint_selected(saved);
            }
            divider(ui);
            if selected && action(ui, "Randomize Selection", false) {
                s.randomize_selected();
            }
            if action(ui, "Randomize All", false) {
                s.randomize_all();
            }
            if action(ui, "Turn All Keys Off", false) {
                s.custom_colors = [Color::BLACK; TOTAL_LEDS];
            }
        }
        Tool::Gradient => {
            picker(
                ui,
                "Direction",
                &mut s.gradient_dir,
                &[
                    (GradientDirection::Horizontal, "Horizontal"),
                    (GradientDirection::Vertical, "Vertical"),
                    (GradientDirection::Diagonal, "Diagonal"),
                    (GradientDirection::Radial, "Radial"),
                ],
            );
            ui.label(tr("Colors"));
            ui.horizontal(|ui| {
                color_well(ui, &mut s.gradient_c1);
                color_well(ui, &mut s.gradient_c2);
                if let Some(c) = &mut s.gradient_c3 {
                    color_well(ui, c);
                }
            });
            let mut third = s.gradient_c3.is_some();
            if toggle(ui, "Third color", &mut third) {
                s.gradient_c3 = third.then_some(Color::ORANGE);
            }
            if selected {
                toggle(ui, "Selected keys only", &mut s.gradient_selected_only);
            }
            let only = selected && s.gradient_selected_only;
            if action(
                ui,
                if only {
                    "Fill Selection"
                } else {
                    "Fill Keyboard"
                },
                false,
            ) {
                s.apply_spatial_gradient(
                    s.gradient_c1,
                    s.gradient_c2,
                    s.gradient_c3,
                    s.gradient_dir,
                    only,
                );
            }
            if action(ui, "Random Gradient", false) {
                s.randomize_gradient(only);
            }
        }
        Tool::Themes => {
            caption(ui, "Applies to all keys");
            for (theme, name) in [
                (PresetTheme::Cyberpunk, "Neon Twilight"),
                (PresetTheme::Synthwave, "Sunset Drift"),
                (PresetTheme::ThermalFlame, "Thermal Flame"),
                (PresetTheme::OceanicIce, "Arctic Ice"),
                (PresetTheme::MatrixTerminal, "Matrix Terminal"),
                (PresetTheme::GamerWasd, "WASD Highlight"),
            ] {
                let row = ui.add_sized(
                    [ui.available_width(), 38.],
                    egui::Button::new(name).wrap_mode(egui::TextWrapMode::Extend),
                );
                let (palette, _) = theme.colors();
                for (i, c) in palette.iter().enumerate() {
                    let pos = row.rect.right_center() - vec2(45. - i as f32 * 14., 0.);
                    ui.painter()
                        .circle_filled(pos, 6., Color32::from_rgb(c.r, c.g, c.b));
                }
                if row.clicked() {
                    s.apply_preset_theme(theme);
                }
            }
        }
    }
    divider(ui);
    let toggled = toggle(ui, "Live preview on keyboard", &mut s.live_mirror);
    if toggled || s.custom_colors != before {
        *msg = None;
        if s.live_mirror {
            hw.update_custom_live(&s.custom_colors, 5);
        }
    }
    if action(ui, "Save to Keyboard", true) {
        *msg = Some(match hw.upload_custom_matrix(&s.custom_colors, 5) {
            Ok(()) => ("Colors sent to keyboard.".into(), true),
            Err(e) => (e, false),
        });
    }
    notice(ui, msg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_select_only_letter_keys() {
        let mut state = KeyboardCanvasState::default();
        state.select_preset(PresetSelection::Alphas);
        assert_eq!(state.selected_keys.len(), 26);
    }

    #[test]
    fn marquee_commits_selection_on_release() {
        let mut state = KeyboardCanvasState::default();
        let ctx = egui::Context::default();
        let start = pos2(18., 18.);
        let end = pos2(112., 50.);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(start), button(start, true)],
            vec![egui::Event::PointerMoved(end)],
            vec![button(end, false)],
        ] {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(584., 280.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        render_keyboard(ui, &mut state, &[Color::BLACK; TOTAL_LEDS], true)
                    });
                },
            );
        }
        assert!(state.selected_keys.contains("esc") && state.selected_keys.contains("f1"));
        assert!(!state.selected_keys.contains("tab"));
    }
    use egui::pos2;
}
