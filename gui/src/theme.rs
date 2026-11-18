use egui::{Color32, FontFamily, FontId, Margin, Rounding, Stroke, Visuals};

/// Comprehensive Material Design 3 (M3) Dark Theme Design Tokens.
/// Follows the official Material 3 tonal elevation and color system.
#[allow(dead_code)]
pub struct ThemeColors;

#[allow(dead_code)]
impl ThemeColors {
    // --- M3 Dark Surface Hierarchy ---
    pub const SURFACE: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
    pub const SURFACE_DIM: Color32 = Color32::from_rgb(0x0E, 0x0F, 0x12);
    pub const SURFACE_BRIGHT: Color32 = Color32::from_rgb(0x36, 0x38, 0x3E);

    pub const SURFACE_CONTAINER_LOWEST: Color32 = Color32::from_rgb(0x0A, 0x0B, 0x0E);
    pub const SURFACE_CONTAINER_LOW: Color32 = Color32::from_rgb(0x18, 0x1A, 0x1E);
    pub const SURFACE_CONTAINER: Color32 = Color32::from_rgb(0x1E, 0x20, 0x25);
    pub const SURFACE_CONTAINER_HIGH: Color32 = Color32::from_rgb(0x28, 0x2A, 0x30);
    pub const SURFACE_CONTAINER_HIGHEST: Color32 = Color32::from_rgb(0x33, 0x35, 0x3D);

    // --- M3 Primary Accent (Tonal Blue 80/30) ---
    pub const PRIMARY: Color32 = Color32::from_rgb(0xA8, 0xC7, 0xFA);
    pub const ON_PRIMARY: Color32 = Color32::from_rgb(0x06, 0x2E, 0x6F);
    pub const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0x20, 0x44, 0x7A);
    pub const ON_PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0xD3, 0xE3, 0xFD);

    // --- M3 Secondary & Tertiary Tokens ---
    pub const SECONDARY: Color32 = Color32::from_rgb(0xC2, 0xC7, 0xD0);
    pub const ON_SECONDARY: Color32 = Color32::from_rgb(0x1B, 0x23, 0x2D);
    pub const SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0x35, 0x3E, 0x4D);
    pub const ON_SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0xDE, 0xE3, 0xF0);

    pub const TERTIARY: Color32 = Color32::from_rgb(0x7D, 0xDA, 0xC4);
    pub const ON_TERTIARY: Color32 = Color32::from_rgb(0x00, 0x38, 0x2E);
    pub const TERTIARY_CONTAINER: Color32 = Color32::from_rgb(0x1E, 0x48, 0x3F);
    pub const ON_TERTIARY_CONTAINER: Color32 = Color32::from_rgb(0x99, 0xF7, 0xDF);

    // --- M3 Typography & Content Tokens ---
    pub const ON_SURFACE: Color32 = Color32::from_rgb(0xE2, 0xE2, 0xE6);
    pub const ON_SURFACE_VARIANT: Color32 = Color32::from_rgb(0x94, 0x99, 0xA6);
    pub const OUTLINE: Color32 = Color32::from_rgb(0x5E, 0x62, 0x70);
    pub const OUTLINE_VARIANT: Color32 = Color32::from_rgb(0x36, 0x38, 0x42);

    // --- M3 Semantic Status Tokens ---
    pub const STATUS_SUCCESS: Color32 = Color32::from_rgb(0x8C, 0xD6, 0x9B);
    pub const ON_SUCCESS: Color32 = Color32::from_rgb(0x0A, 0x38, 0x18);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x66);
    pub const STATUS_ERROR: Color32 = Color32::from_rgb(0xF2, 0xB8, 0xB5);
    pub const ON_ERROR: Color32 = Color32::from_rgb(0x60, 0x14, 0x10);

    // --- Legacy / Convenience Aliases for Clean Migration ---
    pub const BG_MAIN: Color32 = Self::SURFACE;
    pub const BG_PANEL: Color32 = Self::SURFACE_CONTAINER_LOW;
    pub const BG_CARD: Color32 = Self::SURFACE_CONTAINER;
    pub const BG_CARD_HOVER: Color32 = Self::SURFACE_CONTAINER_HIGH;
    pub const BG_KEYCAP_IDLE: Color32 = Self::SURFACE_CONTAINER;
    pub const BG_KEYCAP_SELECTED: Color32 = Self::PRIMARY_CONTAINER;

    pub const BORDER_MUTED: Color32 = Self::OUTLINE_VARIANT;
    pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x27, 0x29, 0x30);
    pub const BORDER_ACTIVE: Color32 = Self::PRIMARY;

    pub const TEXT_PRIMARY: Color32 = Self::ON_SURFACE;
    pub const TEXT_SECONDARY: Color32 = Self::ON_SURFACE_VARIANT;
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x73, 0x77, 0x85);

    pub const ACCENT_CYAN: Color32 = Self::PRIMARY;
    pub const ACCENT_PURPLE: Color32 = Self::PRIMARY_CONTAINER;
    pub const ACCENT_PINK: Color32 = Self::TERTIARY;
    pub const ACCENT_BLUE: Color32 = Self::PRIMARY;

    // Refined 16-Band Calibrated Frequency Gradient (Subtle M3 Tonal Spectrum)
    pub const EQUALIZER_GRADIENT: [Color32; 16] = [
        Color32::from_rgb(0x7D, 0xDA, 0xC4), // 30 Hz (Teal 80)
        Color32::from_rgb(0x82, 0xDC, 0xD0), // 60 Hz
        Color32::from_rgb(0x88, 0xDF, 0xDC), // 110 Hz
        Color32::from_rgb(0x8E, 0xE2, 0xE8), // 180 Hz
        Color32::from_rgb(0x94, 0xDC, 0xF2), // 280 Hz
        Color32::from_rgb(0x9D, 0xD4, 0xFA), // 450 Hz
        Color32::from_rgb(0xA8, 0xC7, 0xFA), // 700 Hz (Primary Blue 80)
        Color32::from_rgb(0xB4, 0xC2, 0xFA), // 1.1 kHz
        Color32::from_rgb(0xC0, 0xBD, 0xFA), // 1.8 kHz
        Color32::from_rgb(0xCF, 0xB7, 0xF5), // 2.8 kHz
        Color32::from_rgb(0xDE, 0xB2, 0xEE), // 4.2 kHz
        Color32::from_rgb(0xEB, 0xAD, 0xE5), // 6 kHz
        Color32::from_rgb(0xF2, 0xAA, 0xDA), // 8.5 kHz
        Color32::from_rgb(0xF4, 0xB0, 0xC8), // 11.5 kHz
        Color32::from_rgb(0xF2, 0xB8, 0xB5), // 14 kHz (Error Coral 80)
        Color32::from_rgb(0xF2, 0xC9, 0x66), // 18 kHz (Warm Amber 80)
    ];
}

/// Applies Material Design 3 styling to egui.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // Dark visuals base
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(ThemeColors::ON_SURFACE);
    visuals.panel_fill = ThemeColors::SURFACE;
    visuals.window_fill = ThemeColors::SURFACE_CONTAINER_LOW;
    visuals.faint_bg_color = ThemeColors::SURFACE_CONTAINER;
    visuals.extreme_bg_color = ThemeColors::SURFACE_DIM;
    visuals.window_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT);

    // Inactive Widgets
    visuals.widgets.inactive.bg_fill = ThemeColors::SURFACE_CONTAINER;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);

    // Hovered Widgets (Tonal surface elevation, subtle outline - NO neon borders!)
    visuals.widgets.hovered.bg_fill = ThemeColors::SURFACE_CONTAINER_HIGH;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);

    // Active / Pressed Widgets
    visuals.widgets.active.bg_fill = ThemeColors::PRIMARY_CONTAINER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_PRIMARY_CONTAINER);
    visuals.widgets.active.rounding = Rounding::same(8.0);

    // Open Widgets (e.g. dropdowns, popups)
    visuals.widgets.open.bg_fill = ThemeColors::SURFACE_CONTAINER_HIGH;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.open.rounding = Rounding::same(8.0);

    // Selection highlight (Soft primary tint)
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(168, 199, 250, 40);
    visuals.selection.stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);

    // Spacing & padding
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.slider_width = 180.0;
    style.spacing.window_margin = Margin::same(16.0);

    // Typography scale
    style.text_styles = [
        (egui::TextStyle::Heading, FontId::new(18.0, FontFamily::Proportional)),
        (egui::TextStyle::Name("Subheading".into()), FontId::new(14.0, FontFamily::Proportional)),
        (egui::TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (egui::TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (egui::TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
        (egui::TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ].into();

    style.visuals = visuals;
    ctx.set_style(style);
}
