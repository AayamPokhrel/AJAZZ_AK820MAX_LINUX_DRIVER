use ajazz_rgb::color::Color;
use egui::{vec2, Color32, Context, FontId, Frame, Rect, RichText, Sense, Stroke, Ui};

pub const BACK: Color32 = Color32::from_rgb(10, 14, 26);
pub const PANEL: Color32 = Color32::from_rgb(21, 28, 46);
pub const WELL: Color32 = Color32::from_rgb(37, 46, 69);
pub const LINE: Color32 = Color32::from_rgb(61, 74, 98);
pub const MUTED: Color32 = Color32::from_rgb(182, 196, 218);
pub const TEXT: Color32 = Color32::from_rgb(244, 248, 255);
pub const ERROR: Color32 = Color32::from_rgb(255, 154, 148);

pub const ACCENT: Color32 = Color32::from_rgb(128, 237, 220);
const ACTIVE: Color32 = Color32::from_rgb(37, 81, 91);

fn edge() -> Color32 {
    Color32::from_white_alpha(36)
}
fn glass() -> Color32 {
    Color32::from_rgba_unmultiplied(18, 25, 43, 211)
}
pub fn surface() -> Frame {
    Frame::none()
        .rounding(20.)
        .fill(glass())
        .stroke(Stroke::new(1_f32, edge()))
}

// Adapted from lucide-static 0.468.0 (sun, audio-lines, grid-2x2,
// settings-2). See gui/LUCIDE-LICENSE.
fn nav_icon(p: &egui::Painter, name: &str, center: egui::Pos2, color: Color32) {
    let scale = 0.75;
    let at = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * scale;
    let stroke = Stroke::new(1.6_f32, color);
    match name {
        "Lighting" => {
            p.circle_stroke(center, 4. * scale, stroke);
            for i in 0..8 {
                let d = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * scale;
                p.line_segment([center + 8. * d, center + 10. * d], stroke);
            }
        }
        "Audio" => {
            for (x, y, h) in [
                (2., 10., 3.),
                (6., 6., 11.),
                (10., 3., 18.),
                (14., 8., 7.),
                (18., 5., 13.),
                (22., 10., 3.),
            ] {
                p.line_segment([at(x, y), at(x, y + h)], stroke);
            }
        }
        "Paint" => {
            p.rect_stroke(Rect::from_min_max(at(3., 3.), at(21., 21.)), 2., stroke);
            p.line_segment([at(3., 12.), at(21., 12.)], stroke);
            p.line_segment([at(12., 3.), at(12., 21.)], stroke);
        }
        "Device" => {
            for (x, y, start, end) in [(7., 7., 11., 20.), (17., 17., 5., 14.)] {
                p.circle_stroke(at(x, y), 3. * scale, stroke);
                p.line_segment([at(start, y), at(end, y)], stroke);
            }
        }
        _ => {}
    }
}

pub fn setup_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/NotoSans.ttf")),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "noto".into());
    // Latin semibold instance of the bundled Noto Sans; OFL is embedded in the font.
    fonts.font_data.insert(
        "semibold".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/StudioSemibold.ttf")),
    );
    fonts.families.insert(
        egui::FontFamily::Name("semibold".into()),
        vec!["semibold".into(), "noto".into()],
    );
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = BACK;
    v.window_fill = PANEL;
    v.extreme_bg_color = BACK;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.selection.bg_fill = ACTIVE;
    v.selection.stroke = Stroke::new(1.5_f32, TEXT);
    for (widget, fill) in [
        (&mut v.widgets.noninteractive, PANEL),
        (&mut v.widgets.inactive, WELL),
        (&mut v.widgets.hovered, LINE),
        (&mut v.widgets.active, ACTIVE),
        (&mut v.widgets.open, LINE),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke = Stroke::new(1.4_f32, TEXT);
        widget.bg_stroke = Stroke::NONE;
        widget.rounding = 8.0.into();
        widget.expansion = 0.;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MUTED);
    style.spacing.slider_rail_height = 5.;
    style.spacing.item_spacing = vec2(8., 10.);
    style.spacing.button_padding = vec2(12., 6.);
    style.spacing.interact_size = vec2(36., 32.);
    style.spacing.combo_height = 350.;
    for (role, size) in [
        (egui::TextStyle::Body, 14.),
        (egui::TextStyle::Button, 14.),
        (egui::TextStyle::Small, 12.),
        (egui::TextStyle::Heading, 22.),
    ] {
        style.text_styles.insert(role, FontId::proportional(size));
    }
    ctx.set_style(style);
}

#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub x: f32,
    velocity: f32,
}
impl Spring {
    pub fn settled(x: f32) -> Self {
        Self { x, velocity: 0. }
    }
    // Exact critically damped solution. Retarget without discarding velocity.
    pub fn step(&mut self, target: f32, dt: f32) {
        let offset = self.x - target;
        let c = self.velocity + 25. * offset;
        let decay = (-25. * dt).exp();
        self.x = target + (offset + c * dt) * decay;
        self.velocity = (self.velocity - 25. * c * dt) * decay;
    }
}
pub fn reduce_motion(ctx: &Context, reduce: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("reduce_motion"), reduce));
}
pub(crate) fn animated(ui: &Ui, id: egui::Id, target: f32) -> f32 {
    let ctx = ui.ctx();
    let dt = ctx.input(|i| i.stable_dt.min(0.1));
    let mut spring = ctx.data(|d| d.get_temp::<Spring>(id)).unwrap_or(Spring {
        x: target,
        velocity: 0.,
    });
    spring.step(target, dt);
    if ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::new("reduce_motion"))
            .unwrap_or(false)
    }) || ((spring.x - target).abs() < 0.001 && spring.velocity.abs() < 0.01)
    {
        spring = Spring {
            x: target,
            velocity: 0.,
        };
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, spring));
    spring.x
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn title(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).font(semibold(21.)));
    ui.add_space(4.);
}
pub fn caption(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label).color(MUTED).size(13.));
}
pub fn divider(ui: &mut Ui) {
    ui.add_space(4.);
    ui.separator();
    ui.add_space(4.);
}
pub fn action(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let mut button =
        egui::Button::new(RichText::new(label).font(semibold(14.)).color(if primary {
            BACK
        } else {
            TEXT
        }))
        .rounding(12.);
    if primary {
        button = button.fill(ACCENT);
    }
    ui.add_sized([ui.available_width(), 38.], button).clicked()
}
pub fn notice(ui: &mut Ui, msg: &Option<(String, bool)>) {
    if let Some((s, ok)) = msg {
        ui.label(
            RichText::new(s)
                .size(13.)
                .color(if *ok { ACCENT } else { ERROR }),
        );
    }
}

pub fn segment<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let tab = id == "navigation";
    let h = if tab { 40. } else { 34. };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let id = ui.make_persistent_id(id);
    let w = (rect.width() - 6.) / options.len() as f32;
    let cell = |i: f32| Rect::from_min_size(rect.min + vec2(3. + w * i, 3.), vec2(w, h - 6.));
    let old = *value;
    let p = ui.painter();
    let r = if tab { h / 2. } else { 10. };
    p.rect(
        rect,
        r,
        if tab { glass() } else { BACK },
        Stroke::new(1_f32, edge()),
    );
    let highlight = p.add(egui::Shape::Noop);
    for (i, &(v, name)) in options.iter().enumerate() {
        let area = cell(i as f32);
        let response = ui
            .interact(area, id.with(i), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                v == *value,
                name,
            )
        });
        if response.clicked() {
            *value = v;
        }
        if response.has_focus() {
            p.rect_stroke(area, r - 2., Stroke::new(1.0_f32, TEXT));
        }
        if response.hovered() && v != *value {
            p.rect_filled(area, r - 2., Color32::from_white_alpha(15));
        }
        let color = if v == *value || response.hovered() {
            TEXT
        } else {
            MUTED
        };
        let icons = tab && w >= 96.;
        if icons {
            nav_icon(
                p,
                name,
                area.center() - vec2(if name == "Lighting" { 32. } else { 26. }, 0.),
                if v == *value { ACCENT } else { color },
            );
        }
        p.text(
            area.center() + vec2(if icons { 12. } else { 0. }, 0.),
            egui::Align2::CENTER_CENTER,
            name,
            if v == *value {
                semibold(if tab { 14. } else { 13. })
            } else {
                FontId::proportional(if tab { 14. } else { 13. })
            },
            color,
        );
    }
    if let Some(index) = options.iter().position(|(v, _)| v == value) {
        let x = animated(ui, id, index as f32);
        p.set(highlight, egui::Shape::rect_filled(cell(x), r - 2., ACTIVE));
    }
    old != *value
}

pub fn toggle(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label)
    });
    let t = animated(ui, response.id.with(label), *on as u8 as f32);
    let p = ui.painter();
    p.text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.),
        TEXT,
    );
    let track = Rect::from_center_size(rect.right_center() - vec2(19., 0.), vec2(38., 22.));
    p.rect_filled(track, 11., if *on { ACCENT } else { LINE });
    p.circle_filled(
        track.left_center() + vec2(11. + 16. * t, 0.),
        8.5,
        if *on { BACK } else { TEXT },
    );
    if response.hovered() || response.has_focus() {
        p.rect_stroke(track.expand(2.), 13., Stroke::new(1.0_f32, MUTED));
    }
    response.clicked()
}

pub fn picker<T: Clone + PartialEq>(
    ui: &mut Ui,
    label: &str,
    current: &mut T,
    entries: &[(T, &str)],
) -> bool {
    let selected = entries
        .iter()
        .find(|(v, _)| v == current)
        .map_or("Custom", |e| e.1);
    let mut changed = false;
    let label_id = ui.label(label).id;
    ui.add_space(-4.);
    egui::ComboBox::from_id_salt(label)
        .width(ui.available_width())
        .selected_text(selected)
        .show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for (val, name) in entries {
                changed |= ui.selectable_value(current, val.clone(), *name).changed();
            }
        })
        .response
        .labelled_by(label_id);
    changed
}

pub fn slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    step: f64,
) -> bool {
    let heading = ui
        .horizontal(|ui| {
            let r = ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let s = if step >= 1. {
                    format!("{:.0}", value.to_f64())
                } else {
                    format!("{:.2}", value.to_f64())
                };
                caption(ui, s);
            });
            r.id
        })
        .inner;
    ui.add_space(-8.);
    let low = range.start().to_f64();
    let high = range.end().to_f64();
    // Keep native drag, focus and keyboard handling. Draw a slim track with a distinct thumb.
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = 24.;
            ui.set_opacity(0.);
            ui.add(
                egui::Slider::new(value, range)
                    .step_by(step)
                    .show_value(false),
            )
            .labelled_by(heading)
        })
        .inner;
    let p = ui.painter();
    let track = Rect::from_center_size(
        response.rect.center(),
        vec2(response.rect.width() - 20., 5.),
    );
    let t = ((value.to_f64() - low) / (high - low)).clamp(0., 1.) as f32;
    let center = track.lerp_inside(vec2(t, 0.5));
    p.rect_filled(track, 3., LINE);
    let mut fill = track;
    fill.max.x = center.x;
    p.rect_filled(fill, 3., ACCENT);
    if step == 1. {
        for i in 1..(high - low) as usize {
            p.circle_filled(
                track.lerp_inside(vec2(i as f32 / (high - low) as f32, 0.5)),
                1.3,
                BACK,
            );
        }
    }
    let active = response.hovered() || response.dragged();
    let thumb = Rect::from_center_size(center, vec2(if active { 15. } else { 12. }, 21.));
    p.rect(thumb, 6., TEXT, Stroke::new(1.0_f32, PANEL));
    if response.has_focus() {
        p.rect_stroke(thumb.expand(2.), 8., Stroke::new(1.0_f32, TEXT));
    }
    response.changed()
}

pub fn color_well(ui: &mut Ui, color: &mut Color) -> bool {
    let mut bytes = [color.r, color.g, color.b];
    if ui.color_edit_button_srgb(&mut bytes).changed() {
        *color = Color::new(bytes[0], bytes[1], bytes[2]);
        true
    } else {
        false
    }
}
pub fn inset(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(WELL)
        .inner_margin(14.)
        .rounding(13.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui)
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_preserves_velocity_when_target_reverses_and_settles() {
        let mut spring = Spring::settled(0.);
        spring.step(1., 0.03);
        let x = spring.x;
        spring.step(0., 0.001);
        assert!(spring.x > x);
        for _ in 0..60 {
            spring.step(0., 1. / 60.);
        }
        assert!(spring.x.abs() < 0.001);
    }

    #[test]
    fn toolbar_and_slider_respond_to_pointer_input() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        let mut choice = 0;
        let mut value = 1u8;
        let mut render = |events| {
            let mut positions = [egui::Pos2::ZERO; 2];
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(420., 240.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        segment(
                            ui,
                            "navigation",
                            &mut choice,
                            &[(0, "Lighting"), (1, "Audio")],
                        );
                        positions[0] = ui.available_rect_before_wrap().right_top() - vec2(44., 30.);
                        slider(ui, "Brightness", &mut value, 1..=5, 1.);
                        positions[1] = ui.available_rect_before_wrap().right_top() - vec2(11., 22.);
                    });
                },
            );
            positions
        };
        for pos in render(vec![]) {
            for pressed in [true, false] {
                render(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
        assert_eq!(choice, 1);
        assert_eq!(value, 5);
    }
}
