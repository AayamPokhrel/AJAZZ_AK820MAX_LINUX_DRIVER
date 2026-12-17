use ajazz_rgb::layout::*;

#[test]
fn test_key_layout_integrity() {
    assert_eq!(KEYS.len(), PHYSICAL_KEY_COUNT);
    for key in KEYS {
        assert!(key.led_idx < TOTAL_LEDS, "Key {} LED idx {} exceeds {}", key.name, key.led_idx, TOTAL_LEDS);
        assert!(key.audio_band < 10, "Key {} audio band {} exceeds 10", key.name, key.audio_band);
        assert!(key.rect.w > 0.0 && key.rect.h > 0.0);
    }
}

#[test]
fn test_key_lookup() {
    let esc = find_key_by_name("esc").expect("esc key must exist");
    assert_eq!(esc.hid_code, 0x29);
    assert_eq!(esc.led_idx, 0);
    assert_eq!(esc.hw_idx, 0);

    let space = find_key_by_name("space").expect("space key must exist");
    assert_eq!(space.hid_code, 0x2c);
    assert_eq!(space.led_idx, 35);
    assert_eq!(space.hw_idx, 35);

    let by_led = find_key_by_led(0).expect("LED 0 must be Esc");
    assert_eq!(by_led.name, "esc");
}

#[test]
fn test_windows_scancode_mapping() {
    assert_eq!(find_key_by_windows_scancode(1, false, 0x1B).unwrap().name, "esc");
    assert_eq!(find_key_by_windows_scancode(17, false, b'W' as u16).unwrap().name, "w");
    assert_eq!(find_key_by_windows_scancode(57, false, 0x20).unwrap().name, "space");
    assert_eq!(find_key_by_windows_scancode(0x1D, true, 0xA3).unwrap().name, "rctrl");
    assert_eq!(find_key_by_windows_scancode(0x38, true, 0xA5).unwrap().name, "ralt");
    assert_eq!(find_key_by_windows_scancode(0x48, true, 0x26).unwrap().name, "up");
    assert_eq!(find_key_by_windows_scancode(0x50, true, 0x28).unwrap().name, "down");
    assert_eq!(find_key_by_windows_scancode(0x4B, true, 0x25).unwrap().name, "left");
    assert_eq!(find_key_by_windows_scancode(0x4D, true, 0x27).unwrap().name, "right");
    assert_eq!(find_key_by_windows_scancode(0x53, true, 0x2E).unwrap().name, "del");
    assert_eq!(find_key_by_windows_scancode(0, false, 0x7A).unwrap().name, "f11");
}
