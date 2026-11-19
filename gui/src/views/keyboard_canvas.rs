use crate::theme::ThemeColors;
use ajazz_rgb::color::Color;
use ajazz_rgb::layout::{KEYS, TOTAL_LEDS};
use egui::{
    pos2, vec2, Color32, Pos2, Rect, Rounding, Sense, Stroke, Ui,
};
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
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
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
                    key.row >= 1
                        && key.row <= 4
                        && key.col >= 1
                        && !matches!(
                            key.name,
                            "backspace"
                                | "tab"
                                | "capslock"
                                | "enter"
                                | "lshift"
                                | "rshift"
                                | "home"
                                | "pgup"
                                | "pgdn"
                                | "end"
                                | "up"
                        )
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
            if (!has_selection || self.selected_keys.contains(key.name)) && key.hw_idx < TOTAL_LEDS {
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
        match theme {
            PresetTheme::Cyberpunk => {
                let c1 = Color::new(0, 242, 254);
                let c2 = Color::new(255, 0, 127);
                let c3 = Some(Color::new(168, 85, 247));
                self.apply_spatial_gradient(c1, c2, c3, GradientDirection::Diagonal, false);
            }
            PresetTheme::Synthwave => {
                let c1 = Color::new(255, 105, 180);
                let c2 = Color::new(147, 51, 234);
                let c3 = Some(Color::new(59, 130, 246));
                self.apply_spatial_gradient(c1, c2, c3, GradientDirection::Vertical, false);
            }
            PresetTheme::ThermalFlame => {
                let c1 = Color::new(255, 220, 0);
                let c2 = Color::new(255, 69, 0);
                let c3 = Some(Color::new(139, 0, 0));
                self.apply_spatial_gradient(c1, c2, c3, GradientDirection::Radial, false);
            }
            PresetTheme::OceanicIce => {
                let c1 = Color::new(125, 218, 196);
                let c2 = Color::new(56, 189, 248);
                let c3 = Some(Color::new(30, 58, 138));
                self.apply_spatial_gradient(c1, c2, c3, GradientDirection::Horizontal, false);
            }
            PresetTheme::MatrixTerminal => {
                let c1 = Color::new(0, 255, 128);
                let c2 = Color::new(0, 128, 64);
                let c3 = Some(Color::new(0, 40, 20));
                self.apply_spatial_gradient(c1, c2, c3, GradientDirection::Vertical, false);
            }
            PresetTheme::GamerWasd => {
                let wasd_red = Color::new(255, 50, 50);
                let arrow_gold = Color::new(255, 200, 0);
                let mod_purple = Color::new(138, 43, 226);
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
    }
}

/// Renders the interactive 75% 82-key AK820 Max visual keyboard canvas.
/// Returns `true` if any keys were clicked, painted, or selection modified.
pub fn render_keyboard_canvas(
    ui: &mut Ui,
    state: &mut KeyboardCanvasState,
    preview_frame: &[Color; TOTAL_LEDS],
    _audio_levels: Option<&[f32]>,
    is_custom_mode: bool,
) -> bool {
    let mut changed = false;

    ui.vertical(|ui| {
        // Preset toolbar
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Quick Select:")
                    .color(ThemeColors::ON_SURFACE_VARIANT)
                    .strong(),
            );

            if ui
                .add(egui::Button::new("WASD").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::Wasd);
            }
            if ui
                .add(egui::Button::new("Arrows").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::Arrows);
            }
            if ui
                .add(egui::Button::new("Fn Row").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::FunctionRow);
            }
            if ui
                .add(egui::Button::new("Numbers").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::NumberRow);
            }
            if ui
                .add(egui::Button::new("Alphas").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::Alphas);
            }
            if ui
                .add(egui::Button::new("Modifiers").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::Modifiers);
            }
            if ui
                .add(egui::Button::new("All Keys").rounding(Rounding::same(8.0)))
                .clicked()
            {
                state.select_preset(PresetSelection::All);
            }
            if ui
                .add(
                    egui::Button::new("Clear")
                        .fill(ThemeColors::SURFACE_CONTAINER_HIGH)
                        .rounding(Rounding::same(8.0)),
                )
                .clicked()
            {
                state.clear_selection();
            }

            ui.separator();
            ui.label(
                egui::RichText::new(format!("Selected: {} keys", state.selected_keys.len()))
                    .color(ThemeColors::PRIMARY)
                    .small()
                    .strong(),
            );
        });

        ui.add_space(8.0);

        // Layout Dimensions
        // Canonical canvas coordinates: width 590.0, height 265.0
        let available_width = ui.available_width().max(320.0);
        let canonical_w = 590.0f32;
        let canonical_h = 265.0f32;

        let scale = (available_width / canonical_w).min(1.8).max(0.5);
        let canvas_size = vec2(canonical_w * scale, canonical_h * scale);

        let (canvas_rect, response) =
            ui.allocate_exact_size(canvas_size, Sense::click_and_drag());
        let painter = ui.painter_at(canvas_rect);

        // Pointer input handling
        let pointer_pos = response.interact_pointer_pos();

        if response.drag_started() {
            state.drag_start = pointer_pos;
        }

        let mut marquee_rect: Option<Rect> = None;
        if response.dragged() {
            if let (Some(start), Some(curr)) = (state.drag_start, pointer_pos) {
                marquee_rect = Some(Rect::from_two_pos(start, curr));
            }
        }

        if response.drag_stopped() {
            if let Some(m_rect) = marquee_rect {
                for key in KEYS {
                    let kx = canvas_rect.min.x + (key.rect.x - 20.0) * scale;
                    let ky = canvas_rect.min.y + (key.rect.y - 30.0) * scale;
                    let kw = key.rect.w * scale;
                    let kh = key.rect.h * scale;
                    let k_rect = Rect::from_min_size(pos2(kx, ky), vec2(kw, kh));

                    if m_rect.intersects(k_rect) {
                        state.selected_keys.insert(key.name);
                    }
                }
            }
            state.drag_start = None;
        }

        // Draw Keyboard Case (Authentic Mechanical Chassis)
        let chassis_rounding = Rounding::same(14.0 * scale);

        // Chassis Outer Bezel
        painter.rect(
            canvas_rect,
            chassis_rounding,
            ThemeColors::SURFACE_CONTAINER_LOW,
            Stroke::new(1.5 * scale, ThemeColors::OUTLINE_VARIANT),
        );

        // Inner Switch Plate / Tray
        let inner_rect = canvas_rect.shrink(5.0 * scale);
        painter.rect(
            inner_rect,
            Rounding::same(10.0 * scale),
            ThemeColors::SURFACE_CONTAINER_LOWEST,
            Stroke::new(1.0 * scale, ThemeColors::SURFACE_CONTAINER),
        );

        // Precision Milled Rotary Volume Knob (Top-Right)
        let knob_center = pos2(
            canvas_rect.min.x + (546.0) * scale,
            canvas_rect.min.y + (22.0) * scale,
        );
        let knob_radius = 11.0 * scale;
        painter.circle(
            knob_center,
            knob_radius,
            ThemeColors::SURFACE_CONTAINER_HIGH,
            Stroke::new(1.2 * scale, ThemeColors::OUTLINE),
        );
        painter.circle_filled(
            pos2(knob_center.x, knob_center.y - 5.0 * scale),
            1.8 * scale,
            Color32::WHITE,
        );

        // Click detection on individual keys
        let clicked = response.clicked();

        // Draw Keys
        for key in KEYS {
            let kx = canvas_rect.min.x + (key.rect.x - 20.0) * scale;
            let ky = canvas_rect.min.y + (key.rect.y - 30.0) * scale;
            let kw = key.rect.w * scale;
            let kh = key.rect.h * scale;
            let key_rect = Rect::from_min_size(pos2(kx, ky), vec2(kw, kh));

            let is_selected = state.selected_keys.contains(key.name);
            let is_hovered = pointer_pos.map_or(false, |p| key_rect.contains(p));

            if clicked && is_hovered {
                if is_selected {
                    state.selected_keys.remove(key.name);
                } else {
                    state.selected_keys.insert(key.name);
                }
                changed = true;
            }

            // Determine key illumination color using exact hw_idx matrix
            let led_color = if is_custom_mode {
                state.custom_colors[key.hw_idx]
            } else {
                preview_frame[key.hw_idx]
            };

            let egui_led = Color32::from_rgb(led_color.r, led_color.g, led_color.b);

            // Keycap body color
            let keycap_fill = if is_selected {
                ThemeColors::PRIMARY_CONTAINER
            } else if is_hovered {
                ThemeColors::SURFACE_CONTAINER_HIGH
            } else {
                ThemeColors::SURFACE_CONTAINER
            };

            let rounding = Rounding::same(4.0 * scale);

            // Keycap base
            painter.rect_filled(key_rect, rounding, keycap_fill);

            // Underglow / backlight bar
            let underglow_rect = Rect::from_min_size(
                pos2(kx + 2.0 * scale, ky + 2.0 * scale),
                vec2(kw - 4.0 * scale, 3.0 * scale),
            );
            painter.rect_filled(underglow_rect, Rounding::same(1.5 * scale), egui_led);

            // Keycap border & selection indicator
            let stroke = if is_selected {
                Stroke::new(1.5 * scale, ThemeColors::PRIMARY)
            } else if is_hovered {
                Stroke::new(1.0 * scale, Color32::WHITE)
            } else {
                Stroke::new(1.0 * scale, ThemeColors::OUTLINE_VARIANT)
            };
            painter.rect_stroke(key_rect, rounding, stroke);

            // Key Legend Text (Crisp high-contrast white text for maximum readability)
            let text_color = if is_selected {
                ThemeColors::ON_PRIMARY_CONTAINER
            } else {
                Color32::WHITE
            };

            let font_size = if key.label.len() > 3 {
                (8.5 * scale).max(7.5)
            } else {
                (10.5 * scale).max(8.5)
            };

            painter.text(
                key_rect.center(),
                egui::Align2::CENTER_CENTER,
                key.label,
                egui::FontId::proportional(font_size),
                text_color,
            );
        }

        // Draw marquee drag box if active
        if let Some(m_rect) = marquee_rect {
            painter.rect(
                m_rect,
                Rounding::same(3.0),
                Color32::from_rgba_premultiplied(168, 199, 250, 35),
                Stroke::new(1.0_f32, ThemeColors::PRIMARY),
            );
        }
    });

    changed
}
