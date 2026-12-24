//! Preview of the AK820 MAX firmware animations. Geometry follows the vendor
//! lighting groups. Timing is local since the keyboard doesn't report its phase.
use crate::{Color, EffectMode, EffectSettings, KeyDef, KEYS, TOTAL_LEDS};
use std::f32::consts::TAU;

/// Both processes sample the same clock, including after the GUI is reopened.
/// With 1/4 speed steps, 120 seconds spans whole cycles of both animations.
/// Reduce before converting to f32 so individual frames remain distinct.
pub fn stream_clock() -> f32 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (elapsed.as_secs() % 120) as f32 + elapsed.subsec_nanos() as f32 * 1e-9
}

#[derive(Default)]
pub struct FactoryPreview {
    mode: Option<EffectMode>,
    presses: Vec<(&'static KeyDef, f32)>,
}

impl FactoryPreview {
    fn select(&mut self, mode: EffectMode) {
        if self.mode != Some(mode) {
            self.presses.clear();
            self.mode = Some(mode);
        }
    }

    pub fn press(&mut self, mode: EffectMode, key: &'static KeyDef, clock: f32) {
        self.select(mode);
        if mode.is_typing_reactive() && mode.to_typing_mode().is_none() {
            self.presses.retain(|(k, _)| k.hw_idx != key.hw_idx);
            self.presses.push((key, clock));
        }
    }

    pub fn frame(&mut self, settings: &EffectSettings, clock: f32) -> [Color; TOTAL_LEDS] {
        self.select(settings.mode);
        let rate = settings.speed.clamp(1, 5) as f32 / 4.;
        self.presses
            .retain(|(_, start)| (clock - start) * rate < 1.6);
        let color = settings.hardware_palette().to_color();
        let brightness = settings.brightness.clamp(1, 5) as f32 / 5.;
        let mut frame = render(settings.mode, clock * rate, color, brightness);
        for &(origin, start) in &self.presses {
            let age = (clock - start) * rate;
            let hue = origin.hw_idx as f32 * 0.618 + start * 0.23;
            for key in KEYS {
                let dx = (key.rect.center_x() - origin.rect.center_x()) / 35.;
                let dy = (key.rect.center_y() - origin.rect.center_y()) / 35.;
                let strength = match settings.mode {
                    EffectMode::KeyBreathing if key.hw_idx == origin.hw_idx => 1. - age,
                    EffectMode::Ejection if key.row == origin.row => {
                        1. - (dx.abs() - age * 16.).abs() / 2.
                    }
                    EffectMode::Ripple => 1. - (dx.hypot(dy) - age * 12.).abs() / 1.6,
                    _ => continue,
                };
                if strength > 0. {
                    let flash = color.unwrap_or_else(|| Color::from_hsv(hue, 1., 1.));
                    let pixel = &mut frame[key.hw_idx];
                    *pixel = pixel.add(flash.scale(strength * brightness));
                }
            }
        }
        frame
    }
}

// Stable per-key phases avoid randomizing the frame on every repaint.
fn phase(index: usize) -> f32 {
    (index as f32 * 0.618034).fract()
}

pub(crate) fn render(
    mode: EffectMode,
    t: f32,
    color: Option<Color>,
    brightness: f32,
) -> [Color; TOTAL_LEDS] {
    let mut frame = [Color::BLACK; TOTAL_LEDS];
    let solid = color.filter(|_| mode.supports_solid());
    for key in KEYS {
        // Key pitches from the U/J axis, with positive y toward the spacebar.
        let x = (key.rect.center_x() - 293.) / 35.;
        let y = (key.rect.center_y() - 131.) / 35.;
        let radius = x.hypot(y);
        let angle = y.atan2(x) / TAU;
        let seed = phase(key.hw_idx);
        let (hue, light) = match mode {
            EffectMode::Off
            | EffectMode::KeyBreathing
            | EffectMode::Ejection
            | EffectMode::Ripple => continue,
            EffectMode::Static => (radius.min(8.) / 12., 1.),
            EffectMode::Spectrum => (t * 0.15, 1.),
            EffectMode::Breathing => {
                let hue = 2. / 3. - (x + 7.).clamp(0., 14.) / 28.;
                (hue, 0.5 + 0.5 * (t * 2.).cos())
            }
            EffectMode::Windmill => ((angle * 12.).floor() / 6. - t * 0.45, 1.),
            EffectMode::Kaleidoscope => {
                let spoke = (angle * 18.).floor() / 18. - t * 0.22;
                (spoke, 0.65 + 0.35 * (TAU * spoke * 3.).cos())
            }
            EffectMode::Cross => ((x - 1.).hypot(y).floor() / 8. - t * 0.36, 1.),
            EffectMode::TopBottom => (key.row as f32 / 6. - t * 0.45, 1.),
            EffectMode::Rain => {
                let column = phase(key.col * 9 + 3);
                let drop = t * (0.7 + column * 0.5) + column * 3.;
                let trail = (drop * 10. - key.row as f32).rem_euclid(10.);
                (
                    column + (drop - key.row as f32 / 10.).floor() * 0.27,
                    (1. - trail / 3.).max(0.),
                )
            }
            EffectMode::Starry => {
                let cycle = t * (0.35 + 0.25 * seed) + phase(key.hw_idx * 13);
                (
                    seed + cycle.floor() * 0.38,
                    (cycle * std::f32::consts::PI).sin().powi(6),
                )
            }
            EffectMode::SineWave => {
                let wave = x / 13. - t * 0.38;
                let dist = y - 0.5 - 2.35 * (wave * TAU).sin();
                (wave, (1. - dist.abs() / 1.6).max(0.))
            }
            EffectMode::Scroll => {
                let scan = (t * TAU / 3.).sin() * 7.5;
                (t * 0.2 + x / 16., (1. - (x - scan).abs() / 3.).max(0.))
            }
            EffectMode::Galloping => {
                let spiral = angle * 2. + radius / 5. - t * 0.9;
                (spiral, (0.5 + 0.5 * (TAU * spiral).cos()).powi(2))
            }
            EffectMode::RetroSnake => {
                let across = if key.row % 2 == 0 { x + 8. } else { 8. - x };
                let tail = (t * 26. - (key.row as f32 * 16. + across)).rem_euclid(96.);
                (tail / 26. + t * 0.17, (1. - tail / 30.).max(0.))
            }
            EffectMode::NeonStream => {
                let wave = x / 16. - t * 0.28;
                (
                    wave,
                    if solid.is_some() {
                        0.6 + 0.4 * (wave * TAU).cos()
                    } else {
                        1.
                    },
                )
            }
            _ => (t * 0.2 + key.rect.center_x() / 600., 1.),
        };
        let base = solid.unwrap_or_else(|| Color::from_hsv(hue, 1., 1.));
        frame[key.hw_idx] = base.scale(light * brightness);
    }
    frame
}
