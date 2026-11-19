use egui::{Color32, FontFamily, FontId, Margin, Rounding, Stroke, Visuals};

/// Material 3 & System Icon Glyphs (rendered crisply via embedded Symbols font)
#[allow(dead_code)]
pub mod icons {
    pub const KEYBOARD: &str = "\u{f11c}";      //  Keyboard
    pub const LIGHTING: &str = "\u{f0eb}";      //  Lightbulb
    pub const MUSIC: &str = "\u{f001}";         //  Music Note
    pub const CANVAS: &str = "\u{f03d8}";       // 󰏘 Material Palette
    pub const HARDWARE: &str = "\u{f013}";      //  Gear / Settings
    pub const REFRESH: &str = "\u{f021}";       //  Refresh / Sync
    pub const BATTERY_CHARGING: &str = "\u{f0084}"; // 󰂄 Battery Charging
    pub const BATTERY_FULL: &str = "\u{f0079}"; // 󰁹 Battery 100%
    pub const BATTERY_MED: &str = "\u{f007d}";  // 󰁽 Battery 50%
    pub const BATTERY_LOW: &str = "\u{f007b}";  // 󰁻 Battery Low
    pub const USB: &str = "\u{f0553}";          // 󰕓 USB
    pub const WIRELESS: &str = "\u{f05a9}";     // 󰖩 Wireless 2.4G
    pub const BLUETOOTH: &str = "\u{f00af}";    // 󰂯 Bluetooth
    pub const PLAY: &str = "\u{f04b}";          //  Play
    pub const STOP: &str = "\u{f04d}";          //  Stop
    pub const DICE: &str = "\u{f011b}";         // 󰄛 Dice
    pub const SAVE: &str = "\u{f0c7}";          //  Save
    pub const CLEAR: &str = "\u{f014}";         //  Trash / Clear
    pub const CHECK: &str = "\u{f00c}";         //  Checkmark
    pub const SLIDERS: &str = "\u{f1de}";       //  Sliders / Tune
    pub const SPARKLES: &str = "\u{f005}";      //  Sparkle / Star
    pub const WAVE: &str = "\u{f0386}";         // 󰎆 Sound Wave
    pub const MIC: &str = "\u{f130}";           //  Microphone
    pub const DESKTOP: &str = "\u{f108}";       //  Desktop / Loopback
    pub const BEAT: &str = "\u{f0e7}";          //  Transient / Beat
    pub const BRIGHTNESS: &str = "\u{f185}";    //  Sun / Brightness
    pub const SPEED: &str = "\u{f0e4}";         //  Tachometer / Speed
    pub const SHUFFLE: &str = "\u{f074}";       //  Shuffle
    pub const BULLET: &str = "•";
    pub const DOT_FILLED: &str = "●";
    pub const DOT_OUTLINE: &str = "○";
}

/// Comprehensive Material Design 3 (M3) Dark Theme Design Tokens.
/// Follows the official Material 3 tonal elevation and WCAG AAA high-contrast standards.
#[allow(dead_code)]
pub struct ThemeColors;

#[allow(dead_code)]
impl ThemeColors {
    // --- M3 Dark Surface Hierarchy (Deep Charcoal / Slate Canvas) ---
    pub const SURFACE: Color32 = Color32::from_rgb(0x10, 0x12, 0x16);
    pub const SURFACE_DIM: Color32 = Color32::from_rgb(0x0C, 0x0E, 0x11);
    pub const SURFACE_BRIGHT: Color32 = Color32::from_rgb(0x35, 0x39, 0x42);

    pub const SURFACE_CONTAINER_LOWEST: Color32 = Color32::from_rgb(0x08, 0x0A, 0x0D);
    pub const SURFACE_CONTAINER_LOW: Color32 = Color32::from_rgb(0x15, 0x18, 0x1E);
    pub const SURFACE_CONTAINER: Color32 = Color32::from_rgb(0x1C, 0x20, 0x27);
    pub const SURFACE_CONTAINER_HIGH: Color32 = Color32::from_rgb(0x25, 0x2A, 0x34);
    pub const SURFACE_CONTAINER_HIGHEST: Color32 = Color32::from_rgb(0x30, 0x35, 0x42);

    // --- M3 Primary Accent (Tonal Google Blue 80/30) ---
    pub const PRIMARY: Color32 = Color32::from_rgb(0xA8, 0xC7, 0xFA);
    pub const ON_PRIMARY: Color32 = Color32::from_rgb(0x04, 0x2B, 0x66);
    pub const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0x1E, 0x3F, 0x73);
    pub const ON_PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0xEC, 0xF2, 0xFF);

    // --- M3 Secondary & Tertiary Tokens ---
    pub const SECONDARY: Color32 = Color32::from_rgb(0xC4, 0xCA, 0xD6);
    pub const ON_SECONDARY: Color32 = Color32::from_rgb(0x14, 0x1D, 0x2A);
    pub const SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0x2E, 0x36, 0x46);
    pub const ON_SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0xE0, 0xE5, 0xF2);

    pub const TERTIARY: Color32 = Color32::from_rgb(0x7D, 0xDA, 0xC4);
    pub const ON_TERTIARY: Color32 = Color32::from_rgb(0x00, 0x38, 0x2D);
    pub const TERTIARY_CONTAINER: Color32 = Color32::from_rgb(0x1B, 0x45, 0x3D);
    pub const ON_TERTIARY_CONTAINER: Color32 = Color32::from_rgb(0x99, 0xF7, 0xDF);

    // --- M3 High-Legibility Typography & Content Tokens ---
    // High-contrast crisp white text (Contrast > 17:1 on dark surfaces)
    pub const ON_SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF6, 0xFA);
    // Highly readable secondary text (Contrast > 9:1)
    pub const ON_SURFACE_VARIANT: Color32 = Color32::from_rgb(0xD0, 0xD4, 0xDE);
    // Clearly legible metadata & hint text (Contrast > 5.5:1)
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA2, 0xA8, 0xB6);

    // Structural dividers & outlines
    pub const OUTLINE: Color32 = Color32::from_rgb(0x56, 0x5C, 0x6C);
    pub const OUTLINE_VARIANT: Color32 = Color32::from_rgb(0x38, 0x3D, 0x49);

    // --- M3 Semantic Status Tokens ---
    pub const STATUS_SUCCESS: Color32 = Color32::from_rgb(0x8C, 0xD6, 0x9B);
    pub const ON_SUCCESS: Color32 = Color32::from_rgb(0x06, 0x33, 0x14);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x66);
    pub const ON_WARNING: Color32 = Color32::from_rgb(0x3B, 0x2D, 0x00);
    pub const STATUS_ERROR: Color32 = Color32::from_rgb(0xF2, 0xB8, 0xB5);
    pub const ON_ERROR: Color32 = Color32::from_rgb(0x60, 0x14, 0x10);

    // --- Compatibility Aliases ---
    pub const BG_MAIN: Color32 = Self::SURFACE;
    pub const BG_PANEL: Color32 = Self::SURFACE_CONTAINER_LOW;
    pub const BG_CARD: Color32 = Self::SURFACE_CONTAINER;
    pub const BG_CARD_HOVER: Color32 = Self::SURFACE_CONTAINER_HIGH;
    pub const BG_KEYCAP_IDLE: Color32 = Self::SURFACE_CONTAINER;
    pub const BG_KEYCAP_SELECTED: Color32 = Self::PRIMARY_CONTAINER;

    pub const BORDER_MUTED: Color32 = Self::OUTLINE_VARIANT;
    pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x27, 0x2B, 0x35);
    pub const BORDER_ACTIVE: Color32 = Self::PRIMARY;

    pub const TEXT_PRIMARY: Color32 = Self::ON_SURFACE;
    pub const TEXT_SECONDARY: Color32 = Self::ON_SURFACE_VARIANT;

    pub const ACCENT_CYAN: Color32 = Self::PRIMARY;
    pub const ACCENT_PURPLE: Color32 = Self::PRIMARY_CONTAINER;
    pub const ACCENT_PINK: Color32 = Self::TERTIARY;
    pub const ACCENT_BLUE: Color32 = Self::PRIMARY;

    // Refined 16-Band Calibrated Frequency Gradient (Smooth M3 Tonal Spectrum)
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
        Color32::from_rgb(0xF2, 0xB8, 0xB5), // 14 kHz (Coral 80)
        Color32::from_rgb(0xF2, 0xC9, 0x66), // 18 kHz (Warm Amber 80)
    ];
}

/// Configures custom high-definition typography and icon font fallbacks.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Embed Noto Sans for clean, modern Material Design typography
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/NotoSans.ttf")),
    );

    // Embed Symbols font for authentic Material & system glyphs
    fonts.font_data.insert(
        "symbols".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/SymbolsNerdFont-Regular.ttf")),
    );

    // Priority order for proportional text:
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "noto_sans".to_owned());
        prop.push("symbols".to_owned());
    }

    // Priority order for monospace text:
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.push("symbols".to_owned());
    }

    ctx.set_fonts(fonts);
}

/// Applies Material Design 3 visual styling to egui.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // Base visuals
    let mut visuals = Visuals::dark();
    // Do NOT set override_text_color: setting it breaks button text colors and state styling
    visuals.override_text_color = None;

    visuals.panel_fill = ThemeColors::SURFACE;
    visuals.window_fill = ThemeColors::SURFACE_CONTAINER_LOW;
    visuals.faint_bg_color = ThemeColors::SURFACE_CONTAINER;
    visuals.extreme_bg_color = ThemeColors::SURFACE_CONTAINER_LOWEST;
    visuals.window_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT);

    // Noninteractive labels
    visuals.widgets.noninteractive.bg_fill = ThemeColors::SURFACE_CONTAINER;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    // Inactive Widgets
    visuals.widgets.inactive.bg_fill = ThemeColors::SURFACE_CONTAINER;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);

    // Hovered Widgets
    visuals.widgets.hovered.bg_fill = ThemeColors::SURFACE_CONTAINER_HIGH;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ThemeColors::OUTLINE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);

    // Active / Pressed Widgets
    visuals.widgets.active.bg_fill = ThemeColors::PRIMARY_CONTAINER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_PRIMARY_CONTAINER);
    visuals.widgets.active.rounding = Rounding::same(8.0);

    // Open Widgets
    visuals.widgets.open.bg_fill = ThemeColors::SURFACE_CONTAINER_HIGH;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, ThemeColors::ON_SURFACE);
    visuals.widgets.open.rounding = Rounding::same(8.0);

    // Selection highlight
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(168, 199, 250, 45);
    visuals.selection.stroke = Stroke::new(1.0_f32, ThemeColors::PRIMARY);

    // Spacing & padding
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.slider_width = 190.0;
    style.spacing.window_margin = Margin::same(16.0);

    // Refined Typography Scale with Noto Sans
    style.text_styles = [
        (egui::TextStyle::Heading, FontId::new(19.0, FontFamily::Proportional)),
        (egui::TextStyle::Name("Subheading".into()), FontId::new(15.0, FontFamily::Proportional)),
        (egui::TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (egui::TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
        (egui::TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (egui::TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ].into();

    style.visuals = visuals;
    ctx.set_style(style);
}
