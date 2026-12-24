use ajazz_hid::protocol::*;
use ajazz_rgb::color::{Color, PaletteColor};
use ajazz_rgb::effects::{Direction, EffectMode, EffectSettings};
use ajazz_rgb::layout::TOTAL_LEDS;
use ajazz_rgb::storage::PersistentConfig;

#[test]
fn test_persistent_config_roundtrip() {
    let mut cfg = PersistentConfig::default();
    cfg.active_category = "canvas".to_string();
    cfg.lighting.mode = EffectMode::SineWave;
    cfg.lighting.brightness = 4;
    cfg.lighting.speed = 3;
    cfg.lighting.direction = Direction::Left;
    cfg.lighting.custom_color = Some(Color::new(255, 69, 0));
    cfg.canvas.is_active = true;
    cfg.canvas.brightness = 5;
    cfg.canvas.colors[0] = "#FF007F".to_string();
    cfg.device.sleep_minutes = 10;

    let json = serde_json::to_string_pretty(&cfg).expect("Must serialize to JSON");
    let loaded: PersistentConfig = serde_json::from_str(&json).expect("Must deserialize from JSON");

    assert_eq!(cfg, loaded);
    assert_eq!(loaded.active_category, "canvas");
    assert_eq!(loaded.lighting.mode, EffectMode::SineWave);
    assert_eq!(loaded.lighting.custom_color, Some(Color::new(255, 69, 0)));
    assert_eq!(loaded.canvas.colors[0], "#FF007F");
    assert_eq!(loaded.device.sleep_minutes, 10);
}

#[test]
fn test_palette_closest_matcher() {
    assert_eq!(PaletteColor::closest(Color::new(255, 0, 0)), PaletteColor::Red);
    assert_eq!(PaletteColor::closest(Color::new(0, 255, 0)), PaletteColor::Green);
    assert_eq!(PaletteColor::closest(Color::new(0, 0, 255)), PaletteColor::Blue);
    assert_eq!(PaletteColor::closest(Color::new(0, 255, 255)), PaletteColor::Cyan);
    assert_eq!(PaletteColor::closest(Color::new(255, 255, 0)), PaletteColor::Yellow);
    assert_eq!(PaletteColor::closest(Color::new(255, 0, 255)), PaletteColor::Magenta);
    assert_eq!(PaletteColor::closest(Color::new(255, 255, 255)), PaletteColor::White);
    assert_eq!(PaletteColor::closest(Color::new(255, 50, 50)), PaletteColor::Red);
    assert_eq!(PaletteColor::closest(Color::new(0, 240, 250)), PaletteColor::Cyan);
}

#[test]
fn test_effect_mode_hardware_id_mappings() {
    use EffectMode::*;
    // First column of LedOpt in the AK820 MAX Wired and Thr KB.ini profiles.
    for (mode, id, solid) in [
        (Static, 1, true), (Breathing, 2, true), (Spectrum, 3, false),
        (Ejection, 4, true), (Rain, 5, true), (Kaleidoscope, 6, true),
        (Ripple, 7, true), (Starry, 8, true), (KeyBreathing, 12, true),
        (RetroSnake, 10, true), (NeonStream, 11, true), (SineWave, 13, true), (Windmill, 15, false),
        (TopBottom, 16, false), (Cross, 17, false),
    ] {
        assert_eq!(mode.mode_id(), id);
        assert_eq!(EffectMode::from_name(mode.name()), Some(mode));
        let settings = EffectSettings {
            mode, brightness: 3, speed: 2, direction: Direction::Left,
            custom_color: Some(Color::new(0, 245, 15)), ..Default::default()
        };
        let palette = if solid { 1 } else { 7 };
        let mut expected = [0x42; 128];
        let pkt = bycombo_wired_set_led_packet(Some(&expected), &settings);
        expected[9] = 0;
        expected[10] = id;
        expected[56..58].fill(0xff);
        let slot = 58 + 2 * usize::from(id - 1);
        expected[slot..slot + 2].copy_from_slice(&[2, 0x10 | palette]);
        expected[126..].copy_from_slice(&[0x5a, 0xa5]);
        assert_eq!(&pkt[8..136], &expected, "{mode:?}");
        let wireless = bycombo_wireless_lighting_packet(&settings);
        assert_eq!(&wireless[4..9], &[id, 2, 1, 0, palette]);
    }
    for legacy in ["RippleUd", "RippleLr"] {
        let mode: EffectMode = serde_json::from_value(serde_json::json!(legacy)).unwrap();
        assert_eq!(mode, Ripple);
    }
    for alias in ["ripple-lr", "ripple-ud"] {
        assert_eq!(EffectMode::from_name(alias), Some(Ripple));
    }
    assert_eq!(EffectMode::Music.mode_id(), 22);
    assert_eq!(EffectMode::Custom.mode_id(), 24);
    assert_eq!(EffectMode::Off.mode_id(), 0);

    // Interactive Typing Modes
    assert!(EffectMode::TypingSplash.is_typing_reactive());
    assert!(EffectMode::TypingSplash.is_software_stream());
    assert!(EffectMode::TypingRoulette.is_software_stream());
    assert!(EffectMode::TypingShockwave.is_software_stream());
    assert!(EffectMode::TypingHeatmap.is_software_stream());
    assert!(EffectMode::TypingMatrix.is_software_stream());
    assert!(EffectMode::TypingLaser.is_software_stream());
    assert!(EffectMode::TypingSparks.is_software_stream());
    assert!(EffectMode::TypingAurora.is_software_stream());

    // Aliases
    assert_eq!(EffectMode::from_name("Rainbow"), Some(EffectMode::Spectrum));
    assert_eq!(EffectMode::from_name("Respire"), Some(EffectMode::Breathing));
    assert_eq!(EffectMode::from_name("Waterfall"), Some(EffectMode::TopBottom));
    assert_eq!(EffectMode::from_name("Storm"), Some(EffectMode::Galloping));
    assert_eq!(EffectMode::from_name("Raindrops"), Some(EffectMode::Rain));
    assert_eq!(EffectMode::from_name("Stars_twinkle"), Some(EffectMode::Starry));
    assert_eq!(EffectMode::from_name("Lights Off"), Some(EffectMode::Off));
    assert_eq!(EffectMode::from_name("randomgradient"), Some(EffectMode::TypingSplash));
    assert_eq!(EffectMode::from_name("chaos"), Some(EffectMode::TypingRoulette));
    assert_eq!(EffectMode::from_name("shockwave"), Some(EffectMode::TypingShockwave));
    assert_eq!(EffectMode::from_name("heatmap"), Some(EffectMode::TypingHeatmap));
    assert_eq!(EffectMode::from_name("matrix"), Some(EffectMode::TypingMatrix));
}

#[test]
fn test_typing_engine_simulation() {
    use ajazz_rgb::typing::{TypingEngine, TypingMode};
    let mut engine = TypingEngine::new(TypingMode::RandomGradientSplash);

    // Test keypress triggers
    engine.on_key_down(0, 0, 0, 29.0, 41.0);
    let frame1 = engine.update(0.016);
    assert_ne!(frame1[0], Color::BLACK);

    // Test shockwave mode
    engine.set_mode(TypingMode::ShockwaveRipple);
    engine.on_key_down(35, 5, 3, 153.0, 212.0); // Spacebar
    let frame2 = engine.update(0.016);
    assert_ne!(frame2[35], Color::BLACK);

    // Test heatmap mode
    engine.set_mode(TypingMode::ThermalHeatmap);
    for _ in 0..5 {
        engine.on_key_down(21, 3, 3, 153.0, 148.0); // D key
    }
    let frame_thermal = engine.update(0.016);
    assert!(frame_thermal[21].r > 200); // Hot fire color
}


#[test]
fn test_live_music_packet_framing() {
    let mut matrix = [Color::BLACK; TOTAL_LEDS];
    matrix[0] = Color::new(255, 0, 0);   // Key 0 Red
    matrix[1] = Color::new(0, 255, 0);   // Key 1 Green
    matrix[2] = Color::new(0, 0, 255);   // Key 2 Blue

    let pkt = bycombo_wired_live_music_packet(&matrix);
    assert_eq!(pkt.len(), 520);
    assert_eq!(pkt[0], 0x06); // Report ID 6
    assert_eq!(pkt[1], 0x08); // cmd = 0x08
    assert_eq!(pkt[2], 0x01); // Write
    assert_eq!(pkt[4], 0x01); // 1 chunk
    assert_eq!(pkt[6], 0x7A); // 378 bytes total length (0x017A)
    assert_eq!(pkt[7], 0x01);

    // Key 0 RGB at offset 8
    assert_eq!(pkt[8], 255);
    assert_eq!(pkt[9], 0);
    assert_eq!(pkt[10], 0);

    // Key 1 RGB at offset 11
    assert_eq!(pkt[11], 0);
    assert_eq!(pkt[12], 255);
    assert_eq!(pkt[13], 0);

    // Key 2 RGB at offset 14
    assert_eq!(pkt[14], 0);
    assert_eq!(pkt[15], 0);
    assert_eq!(pkt[16], 255);
}

#[test]
fn test_bycombo_wired_set_led_packet_format() {
    let settings = EffectSettings {
        mode: EffectMode::SineWave,
        brightness: 5,
        speed: 3,
        direction: Direction::Left,
        palette_color: PaletteColor::Rainbow,
        custom_color: None,
    };

    let pkt = bycombo_wired_set_led_packet(None, &settings);
    assert_eq!(pkt.len(), 520);
    assert_eq!(pkt[0], 0x06); // Report ID 6
    assert_eq!(pkt[1], 0x04); // cmd = 0x04 (SetLED)
    assert_eq!(pkt[2], 0); // SetLED subcommand
    assert_eq!(pkt[6], 0x80); // 128 bytes length
    assert_eq!(pkt[8 + 10], 13); // Sine wave
    assert_eq!(pkt[8 + 126], 0x5A); // magic trailer
    assert_eq!(pkt[8 + 127], 0xA5);
}

#[test]
fn factory_previews_follow_keyboard_geometry_and_palette() {
    use ajazz_rgb::{factory::FactoryPreview, find_key_by_name, KEYS};
    use EffectMode::*;
    let mut preview = FactoryPreview::default();
    let frame = |mode, t| {
        let settings = EffectSettings { mode, ..Default::default() };
        FactoryPreview::default().frame(&settings, t)
    };
    let first = |name| find_key_by_name(name).unwrap().hw_idx;
    let static_frame = frame(Static, 0.);
    assert_eq!(static_frame, frame(Static, 1.));
    assert!(KEYS.iter().all(|k| static_frame[k.hw_idx] != Color::BLACK));
    let solid = EffectSettings {
        mode: Static, custom_color: Some(Color::new(245, 18, 0)), ..Default::default()
    };
    let red = preview.frame(&solid, 0.);
    assert!(KEYS.iter().all(|k| red[k.hw_idx] == Color::RED));
    let spectrum = frame(Spectrum, 1.);
    assert!(KEYS.iter().all(|k| spectrum[k.hw_idx] == spectrum[first("g")]));
    let waterfall = frame(TopBottom, 1.);
    assert_eq!(waterfall[first("a")], waterfall[first("j")]);
    assert_ne!(waterfall[first("a")], waterfall[first("q")]);
    let mut seen = Vec::new();
    for mode in [Spectrum, Breathing, Windmill, SineWave, TopBottom, Galloping,
                 Rain, Cross, Starry, Kaleidoscope, Scroll] {
        let a = frame(mode, 0.3);
        assert!(a.iter().any(|&c| c != Color::BLACK), "{mode:?}");
        assert_ne!(a, frame(mode, 1.1), "{mode:?}");
        assert!(!seen.contains(&a), "{mode:?} shares a preview");
        seen.push(a);
    }
}

#[test]
fn factory_key_effects_have_distinct_triggers_and_decay() {
    use ajazz_rgb::{factory::FactoryPreview, find_key_by_name};
    use EffectMode::*;
    let key = |name| find_key_by_name(name).unwrap();
    let mut preview = FactoryPreview::default();
    let dark = [Color::BLACK; TOTAL_LEDS];
    for mode in [KeyBreathing, Ejection, Ripple] {
        let settings = EffectSettings { mode, ..Default::default() };
        assert_eq!(preview.frame(&settings, 0.), dark);
        preview.press(mode, key("g"), 0.);
        let f = preview.frame(&settings, 0.08);
        assert_eq!(f[key("h").hw_idx] != Color::BLACK, mode != KeyBreathing);
        assert_eq!(f[key("t").hw_idx] != Color::BLACK, mode == Ripple);
        if mode == KeyBreathing {
            assert_ne!(f[key("g").hw_idx], Color::BLACK);
            assert_eq!(f.iter().filter(|&&c| c != Color::BLACK).count(), 1);
        }
        assert_eq!(preview.frame(&settings, 2.), dark);
    }
}

#[test]
fn masked_storm_and_scroll_stream_animated_frames_at_every_speed() {
    use ajazz_rgb::factory::FactoryPreview;
    for name in ["storm", "scroll"] {
        let mode = EffectMode::from_name(name).unwrap();
        assert_eq!(mode.name(), name);
        assert!(mode.requires_daemon());
        assert_eq!(mode.mode_id(), EffectMode::Music.mode_id());
        assert!(!mode.is_typing_reactive());
        for speed in 1..=5 {
            let settings = EffectSettings {
                mode, speed, brightness: 3, custom_color: Some(Color::BLUE),
                ..Default::default()
            };
            let mut preview = FactoryPreview::default();
            let first = preview.frame(&settings, 0.);
            let mut keyboard = FactoryPreview::default();
            assert_ne!(keyboard.frame(&settings, 0.25), first);
            for t in [0.25, 1.5, 19.75, 119.5] {
                let frame = keyboard.frame(&settings, t);
                assert_eq!(frame, preview.frame(&settings, t));
                assert!(frame.iter().any(|c| c.b > 60));
                assert!(frame.iter().all(|c| c.r == 0 && c.g == 0 && c.b <= 153));
                let packet = bycombo_wired_live_music_packet(&frame);
                assert_eq!(packet[1], 0x08);
                assert!(packet[8..].iter().any(|&v| v > 0));
            }
        }
    }
    assert!(!EffectMode::Static.requires_daemon());
}

#[test]
fn sleep_time_preserves_half_minutes_and_loads_old_preferences() {
    let old: ajazz_rgb::DeviceSavedConfig =
        serde_json::from_str(r#"{"sleep_minutes":5,"debounce_ms":2}"#).unwrap();
    assert_eq!(old.sleep_seconds(), 300);
    let mut device = old;
    device.sleep_minutes = 0;
    device.sleep_extra_30s = true;
    let json = serde_json::to_string(&device).unwrap();
    let loaded: ajazz_rgb::DeviceSavedConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.sleep_seconds(), 30);
}
