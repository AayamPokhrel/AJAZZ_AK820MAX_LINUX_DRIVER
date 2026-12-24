use super::{level_at, paint_ball_with, paint_lights, rgb, sample, Graphic, Palette};
use ajazz_audio::{reaction::Reaction, AUDIO_BANDS};
use ajazz_rgb::color::Color;
use egui::{vec2, Color32, Mesh, Painter, Pos2, Rect, Vec2};
use std::f32::consts::{PI, TAU};

/// Display-rate motion combined with the palette from the keyboard renderer.
pub(super) struct Scene<'a> {
    pub rect: Rect,
    pub colors: &'a Palette,
    pub classic_colors: &'a Palette,
    pub phase: f32,
    pub energy: f32,
    pub kick: f32,
    pub beat: f32,
    pub guitar: f32,
    pub vocal: f32,
    pub guitar_phase: f32,
    pub vocal_phase: f32,
    pub layers: Reaction,
    pub mid_phase: f32,
    pub high_phase: f32,
    pub classic_phase: f32,
    pub classic_energy: f32,
    pub classic_kick: f32,
    pub classic_hit: f32,
    pub classic_levels: [f32; AUDIO_BANDS],
}

impl Scene<'_> {
    #[inline]
    fn beat_drive(&self) -> f32 {
        self.beat.max(self.kick)
    }

    /// Map Tier 3 Significant Vocal aura onto the active Chaos center.
    fn vocal_crown(&self, mesh: &mut Mesh, center: Pos2, radius: f32) {
        if self.vocal <= 0.01 {
            return;
        }
        let v = self.vocal;
        let c = self
            .color(0.5 + 0.14 * self.vocal_phase.sin())
            .lerp(Color::WHITE, 0.55);
        glow(
            mesh,
            center,
            Vec2::splat(radius * (1.2 + 0.45 * v)),
            c,
            0.42 * v,
        );
        for i in 0..48 {
            let a0 = i as f32 / 48.0 * TAU + self.vocal_phase * 0.35;
            let a1 = (i + 1) as f32 / 48.0 * TAU + self.vocal_phase * 0.35;
            let wave0 = 1.0 + 0.07 * (a0 * 3.0 + self.vocal_phase * 2.0).sin() * v;
            let wave1 = 1.0 + 0.07 * (a1 * 3.0 + self.vocal_phase * 2.0).sin() * v;
            let p0 = center + Vec2::angled(a0) * (radius * wave0);
            let p1 = center + Vec2::angled(a1) * (radius * wave1);
            stroke(
                mesh,
                p0,
                p1,
                self.size() * (0.002 + 0.006 * v),
                light(c, 0.75 * v),
                light(c, 0.75 * v),
            );
        }
    }

    pub fn paint(&self, p: &Painter, graphic: Graphic) {
        let render = match graphic {
            Graphic::Chaos => {
                paint_lights(
                    p,
                    self.rect,
                    self.colors,
                    self.phase,
                    self.energy,
                    self.beat_drive(),
                );
                paint_ball_with(
                    p,
                    self.rect,
                    self.colors,
                    &self.layers.bands,
                    self.beat_drive(),
                    0.126,
                    0.081,
                );
                let mut mesh = Mesh::default();
                self.orbits(&mut mesh);
                self.vocal_crown(
                    &mut mesh,
                    self.rect.center(),
                    self.size() * (0.145 + 0.06 * self.vocal + 0.04 * self.beat_drive()),
                );
                p.add(mesh);
                return;
            }
            Graphic::Chaos2 => {
                // Exact first version of Chaos (commit 4a3e745): larger sphere (0.163 + 0.044*kick),
                // smooth energy phase, classic beat pulse, raw keyboard zone palette, & spectrum meters.
                paint_lights(
                    p,
                    self.rect,
                    self.classic_colors,
                    self.classic_phase,
                    self.classic_energy,
                    self.classic_kick,
                );
                paint_ball_with(
                    p,
                    self.rect,
                    self.classic_colors,
                    &self.classic_levels,
                    self.classic_kick,
                    0.163,
                    0.044,
                );
                return;
            }
            Graphic::Silk => Self::silk,
            Graphic::Horizon => Self::horizon,
            Graphic::Warp => Self::warp,
        };
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(self.rect, Color32::from_rgb(3, 4, 10));
        render(self, &mut mesh);
        p.add(mesh);
    }

    fn color(&self, t: f32) -> Color {
        // Sweep the actual keyboard hues through the scene. Reflect at the
        // outer zones to avoid a hard seam when the left and right keys differ.
        let shift =
            (self.mid_phase * 0.78 + t * 3.).sin() * (0.09 * self.energy + 0.15 * self.layers.snap);
        let u = 1. - (1. - (t + shift).rem_euclid(2.)).abs();
        let c = sample(self.colors, u);
        let peak = c.r.max(c.g).max(c.b) as f32;
        let gain = 1. + (255. / peak.max(72.) - 1.) * (0.68 * self.energy + 0.32 * self.kick);
        let channel = |v: u8| (v as f32 * gain).round() as u8;
        Color::new(channel(c.r), channel(c.g), channel(c.b))
    }

    fn classic_color(&self, t: f32) -> Color {
        // Sweep the actual keyboard hues through the scene. Reflect at the
        // outer zones to avoid a hard seam when the left and right keys differ.
        let shift = (self.classic_phase * 0.78 + t * 3.).sin()
            * (0.09 * self.classic_energy + 0.15 * self.classic_hit);
        let u = 1. - (1. - (t + shift).rem_euclid(2.)).abs();
        let c = sample(self.classic_colors, u);
        let peak = c.r.max(c.g).max(c.b) as f32;
        let gain = 1.
            + (255. / peak.max(72.) - 1.) * (0.68 * self.classic_energy + 0.32 * self.classic_kick);
        let channel = |v: u8| (v as f32 * gain).round() as u8;
        Color::new(channel(c.r), channel(c.g), channel(c.b))
    }

    fn band(&self, t: f32) -> f32 {
        level_at(&self.layers.bands, t.clamp(0., 1.))
    }

    fn classic_band(&self, t: f32) -> f32 {
        level_at(&self.classic_levels, t.clamp(0., 1.))
    }

    fn treble(&self) -> f32 {
        let highs = &self.layers.bands[AUDIO_BANDS * 3 / 4..];
        let energy = highs.iter().sum::<f32>() / highs.len() as f32;
        (energy.max(0.65 * self.layers.highs) + 0.58 * self.layers.sparkle).min(1.)
    }

    fn classic_treble(&self) -> f32 {
        let highs = &self.classic_levels[AUDIO_BANDS * 3 / 4..];
        highs.iter().sum::<f32>() / highs.len() as f32
    }

    fn at(&self, u: f32, v: f32) -> Pos2 {
        self.rect.lerp_inside(vec2(u, v))
    }

    fn size(&self) -> f32 {
        self.rect.size().min_elem()
    }

    // Tier 1 Beat ring, Tier 2 Guitar dual ribbons, Snap rim, Sparkle rays.
    fn orbits(&self, mesh: &mut Mesh) {
        let size = self.size();
        let center = self.rect.center();
        let guitar = self.guitar;
        let snap = self.layers.snap.sqrt();
        let ring = 0.126 + 0.088 * self.beat_drive();
        for strand in 0..2 {
            let sign = if strand == 0 { 1. } else { -1. };
            let mut previous = center;
            let mut ink = Color32::TRANSPARENT;
            for i in 0..=128 {
                let angle = TAU * i as f32 / 128.;
                let t = 0.5 + 0.5 * (angle + self.guitar_phase * sign).cos();
                let displacement = (3. * angle + sign * self.guitar_phase).sin() * 0.16
                    + (5. * angle - self.guitar_phase).cos() * 0.075;
                let r = ring * (0.38 + 0.1 * sign + guitar * (0.24 + displacement));
                let point = center + Vec2::angled(angle) * (size * r);
                let c = self.color(t);
                let next = light(c, (0.14 + 0.95 * guitar) * (0.32 + self.band(0.25 + t * 0.3)));
                if i > 0 {
                    stroke(
                        mesh,
                        previous,
                        point,
                        size * 0.011,
                        light(c, guitar * 0.14),
                        light(c, guitar * 0.14),
                    );
                    stroke(
                        mesh,
                        previous,
                        point,
                        size * (0.001 + 0.0024 * guitar),
                        ink,
                        next,
                    );
                }
                previous = point;
                ink = next;
            }
        }
        if snap > 0.045 {
            let radius = size * (0.18 + 0.34 * (1. - snap));
            for i in 0..112 {
                let u = i as f32 / 112.;
                let c = self
                    .color(0.5 + 0.5 * (TAU * u).cos())
                    .lerp(Color::WHITE, 0.28);
                let start = center + Vec2::angled(u * TAU) * radius;
                let end = center + Vec2::angled((u + 1. / 112.) * TAU) * radius;
                stroke(
                    mesh,
                    start,
                    end,
                    size * 0.016,
                    light(c, snap * 0.18),
                    light(c, snap * 0.18),
                );
                stroke(
                    mesh,
                    start,
                    end,
                    size * 0.002,
                    light(c, snap),
                    light(c, snap),
                );
            }
        }
        let air = self.treble();
        if air > 0.025 {
            for i in 0..120 {
                let dir = Vec2::angled(i as f32 * 2.399963 + self.high_phase * 0.16);
                let travel = (noise(i, 31) + self.high_phase * 0.19).fract();
                let pos = center + dir * size * (ring + 0.07 + 0.48 * travel);
                let c = self.color(noise(i, 32)).lerp(Color::WHITE, 0.38);
                let gain = air * (PI * travel).sin();
                stroke(
                    mesh,
                    pos - dir * size * (0.005 + 0.056 * self.layers.sparkle),
                    pos,
                    size * (0.001 + 0.002 * air),
                    Color32::TRANSPARENT,
                    light(c, gain * 1.5),
                );
            }
        }
    }

    fn dust(&self, mesh: &mut Mesh, bottom: f32) {
        let sparkle = self.classic_treble();
        for i in 0..340 {
            let u = noise(i, 1);
            let v = noise(i, 2) * bottom;
            let flicker = (self.classic_phase * 1.4 + 91. * u).sin() * 0.5 + 0.5;
            let c = self.classic_color(u).lerp(Color::WHITE, 0.35);
            let r = self.size() * (0.00045 + 0.0012 * noise(i, 3).powi(5));
            let gain = (0.14 + 1.25 * sparkle + self.classic_hit * 0.48)
                * (0.23 + flicker)
                * (1. - 0.65 * v);
            let drift = (u * 15. + self.classic_phase).sin() * self.classic_energy * 0.032;
            mesh.add_colored_rect(
                Rect::from_center_size(
                    self.at(u, v + drift),
                    Vec2::splat((2. + 2. * self.classic_hit) * r),
                ),
                light(c, gain),
            );
        }
    }

    // A family of slightly different travelling waves forms each folded sheet.
    // The local frequency envelope displaces both edges and the internal threads.
    fn silk(&self, mesh: &mut Mesh) {
        const STEPS: usize = 192;
        const THREADS: usize = 20;
        let size = self.size();
        let t = self.classic_phase;
        let treble = self.classic_treble();
        self.dust(mesh, 1.);
        for j in 0..5 {
            let u = (j as f32 + 0.5) / 5.;
            glow(
                mesh,
                self.at(u, 0.5 + 0.19 * (t + u * 7.).sin()),
                self.rect.size() * vec2(0.36, 0.60),
                self.classic_color(u),
                0.035 + 0.32 * self.classic_band(u) + 0.17 * self.classic_kick,
            );
        }
        for layer in 0..3 {
            let k = layer as f32;
            let phase = [t, -0.77 * t + 2.4, 0.58 * t + 4.7][layer];
            let mut last = [Pos2::ZERO; THREADS + 1];
            let mut last_ink = Color32::TRANSPARENT;
            for i in 0..=STEPS {
                let u = i as f32 / STEPS as f32;
                // Average neighboring bins so narrow peaks bend the fabric smoothly.
                let level = (self.classic_band(u - 0.035)
                    + 2. * self.classic_band(u)
                    + self.classic_band(u + 0.035))
                    * 0.25;
                let edge = (PI * u).sin().max(0.).sqrt();
                // Each hit pushes two bright folds out from the middle.
                let wave = ((2. * u - 1.).abs() - (1. - self.classic_hit.sqrt()) * 1.28) * 7.;
                let crest = self.classic_hit.sqrt() * (-wave * wave).exp();
                let amplitude = 0.035 + edge * (0.03 + 0.135 * level + 0.134 * self.classic_kick);
                let ripple = (u * 28. - 2. * phase).sin() * treble * 0.064;
                let c = self.classic_color(u + 0.11 * (u * 6. + phase).sin() + (k - 1.) * 0.12);
                let strength = (0.31 + 0.86 * level + 0.52 * self.classic_kick + 1.1 * crest)
                    * (0.68 + 0.16 * k);
                let mut row = [Pos2::ZERO; THREADS + 1];
                for (j, point) in row.iter_mut().enumerate() {
                    let v = j as f32 / THREADS as f32;
                    let a =
                        u * (7.4 + k * 1.35) + phase + v * (1.4 + self.classic_kick) + 0.65 * crest;
                    let b = u * 4.1 - 0.65 * phase - v * 1.15 + k;
                    let y = amplitude * (a.sin() + 0.57 * b.cos())
                        + ripple
                        + (k - 1.) * (0.035 + 0.082 * crest)
                        + 0.035 * (v - 0.5);
                    *point = self.at(u, 0.5) + vec2(0., size * 0.5 * (2. * y).tanh());
                }
                // Thread density increases at the folds. Blend light there instead
                // of sorting translucent surfaces or drawing opaque intersections.
                let ink = light(c, strength * 0.22);
                if i > 0 {
                    for j in 0..THREADS {
                        let strength =
                            strength * (0.065 + 0.54 * (1. - j as f32 / THREADS as f32).powi(5));
                        let fill = light(c, strength);
                        quad(mesh, last[j], row[j], row[j + 1], last[j + 1], [fill; 4]);
                        if j % 2 == 0 {
                            stroke(mesh, last[j], row[j], size * 0.0011, last_ink, ink);
                        }
                    }
                    let hot = light(c.lerp(Color::WHITE, 0.48), strength);
                    let halo = light(c, strength * 0.24);
                    // Align the glow vertically so adjacent pieces share their ends.
                    for side in [-1., 1.] {
                        let edge = vec2(0., side * size * 0.035);
                        quad(
                            mesh,
                            last[0],
                            row[0],
                            row[0] + edge,
                            last[0] + edge,
                            [halo, halo, Color32::TRANSPARENT, Color32::TRANSPARENT],
                        );
                    }
                    stroke(
                        mesh,
                        last[0],
                        row[0],
                        size * (0.0019 + crest * 0.005),
                        hot,
                        hot,
                    );
                    stroke(mesh, last[THREADS], row[THREADS], size * 0.0013, ink, ink);
                }
                last = row;
                last_ink = ink;
            }
        }
    }

    fn horizon(&self, mesh: &mut Mesh) {
        let size = self.size();
        let t = self.classic_phase;
        let skyline = 0.615;
        let sun = self.at(0.5, skyline) - vec2(0., (0.132 + 0.067 * self.classic_kick) * size);
        let radius = size * (0.128 + 0.037 * self.classic_energy + 0.095 * self.classic_kick);
        let gold = self.classic_color(0.36);
        let horizon = self.at(0.5, skyline);
        glow(
            mesh,
            horizon,
            self.rect.size() * vec2(1., 0.7),
            self.classic_color(0.73),
            0.38 + self.classic_energy * 0.32,
        );
        glow(
            mesh,
            sun,
            Vec2::splat(radius * 2.7),
            gold,
            0.43 + 0.72 * self.classic_kick,
        );
        self.dust(mesh, skyline);
        // Rising spectrum beams behind the peaks.
        for i in 0..64 {
            let u = (i as f32 + 0.5) / 64.;
            let power = self.classic_band(u);
            let c = self.classic_color(u);
            let base = self.at(u, skyline);
            let top = base - vec2(0., size * (0.16 + 0.32 * power + 0.09 * self.classic_hit));
            let beam = light(c, power * (0.62 + 0.55 * self.classic_hit));
            stroke(
                mesh,
                base,
                top,
                self.rect.width() * 0.017,
                beam,
                Color32::TRANSPARENT,
            );
            stroke(
                mesh,
                base,
                top,
                self.rect.width() * 0.001,
                beam,
                Color32::TRANSPARENT,
            );
        }

        // The top of the sun is continuous. The gaps get wider near the horizon.
        let point = |v: f32| {
            let angle = PI * v;
            let y = -angle.cos();
            let c = gold
                .lerp(self.classic_color(0.03), (y + 1.) * 0.5)
                .lerp(Color::WHITE, (1. - y) * 0.28);
            let center = sun + vec2(0., radius * y);
            let dx = vec2(radius * angle.sin(), 0.);
            (
                center - dx,
                center + dx,
                rgb(c, 1.12 + 0.38 * self.classic_kick),
            )
        };
        for i in 0..200 {
            let a = i as f32 / 200.;
            let (l, r, c) = point(a);
            let (l2, r2, c2) = point(a + 0.005);
            if a > 0.4 && (i - 80) % 10 < (i - 80) / 16 + 1 {
                continue;
            }
            quad(mesh, l, r, r2, l2, [c, c, c2, c2]);
        }

        // Three overlapping ridgelines. Frequency bands lift the peaks while
        // the middle stays low enough to see the sun and the vanishing point.
        for layer in 0..3 {
            let k = layer as f32;
            let mut prev = self.at(0., skyline);
            let mut prev_base = prev;
            for j in 0..=88 {
                let u = j as f32 / 88.;
                let distance = (2. * u - 1.).abs();
                let env = (distance * 1.6).min(1.);
                let h = 0.015
                    + env
                        * (0.14 - k * 0.043
                            + 0.20 * self.classic_band(u)
                            + 0.065 * self.classic_kick
                            + 0.046 * (u * 18. + k * 3.8 + 0.16 * t).sin()
                            + 0.044 * (u * 43. - k * 2.1).cos()
                            + 0.06 * noise(j, layer + 5));
                let peak = self.at(u, skyline) - vec2(0., size * h);
                let base = self.at(u + 0.036 * (u * TAU).sin(), skyline);
                let c = self.classic_color(u);
                if j > 0 {
                    let slope = ((prev.y - peak.y) / size * 6.).clamp(-0.5, 0.5);
                    let shade = (0.32 - k * 0.112) * (1. + slope) * (1. + 0.95 * self.classic_kick);
                    let top = rgb(c, shade);
                    let bottom = rgb(c, shade * 0.16);
                    quad(
                        mesh,
                        prev,
                        peak,
                        base,
                        prev_base,
                        [top, rgb(c, shade * 0.66), bottom, rgb(c, shade * 0.33)],
                    );
                    let edge = light(c, 0.31 + 0.65 * self.classic_band(u));
                    stroke(
                        mesh,
                        prev,
                        base,
                        size * 0.00095,
                        light(c, 0.25),
                        Color32::TRANSPARENT,
                    );
                    stroke(mesh, prev, peak, size * 0.013, light(c, 0.1), light(c, 0.1));
                    stroke(mesh, prev, peak, size * 0.0015, edge, edge);
                }
                prev = peak;
                prev_base = base;
            }
        }

        // Project equally spaced lines on the ground plane. Advance the grid
        // in world space so the front rows sweep past faster than distant ones.
        let dark = Color32::from_rgb(4, 3, 12);
        let haze = rgb(self.classic_color(0.75), 0.16);
        quad(
            mesh,
            self.at(0., skyline),
            self.at(1., skyline),
            self.at(1., 1.),
            self.at(0., 1.),
            [haze, haze, dark, dark],
        );
        glow(
            mesh,
            horizon,
            vec2(self.rect.width() * 0.86, size * 0.09),
            gold,
            0.82,
        );
        for i in -24..=24 {
            let u = 0.5 + i as f32 / 12.;
            let c = self.classic_color(0.5 + i as f32 / 48.);
            stroke(
                mesh,
                horizon,
                self.at(u, 1.),
                size * (0.0018 + 0.002 * self.classic_kick),
                light(c, 0.12),
                light(c, 0.8),
            );
        }
        // One sweep across the road. Drawing a halo for each perspective
        // line would add them all together and wash out the horizon.
        let sweep = (1. - self.classic_hit.sqrt()) * 1.4;
        let y = skyline + (1. - skyline) * sweep;
        for i in 0..24 {
            let u = i as f32 / 24.;
            let v = (i + 1) as f32 / 24.;
            let gain = 0.52 * self.classic_hit.sqrt();
            stroke(
                mesh,
                self.at(u, y),
                self.at(v, y),
                size * 0.038,
                light(self.classic_color(u), gain),
                light(self.classic_color(v), gain),
            );
        }
        for j in 0..34 {
            let depth = 1. / (1. + (j as f32 - (t * 1.55).fract()) * 0.55);
            let y = skyline + (1. - skyline) * depth;
            let c = self.classic_color(depth);
            let front = ((depth - sweep) * 8.).powi(2);
            let surge = self.classic_hit.sqrt() * (-front).exp() * (depth * 2.5).min(1.);
            let value =
                (0.12 + depth * 0.60 + self.classic_kick * 0.35 + surge) * (depth * 5.).min(1.);
            stroke(
                mesh,
                self.at(0., y),
                self.at(1., y),
                size * (0.0015 + surge * 0.004),
                light(c, value),
                light(c, value),
            );
        }
        // Broken, shimmering reflections on the road.
        for i in 0..130 {
            let d = (noise(i, 17) + t * 0.055).fract();
            let y = skyline + d * d * 0.38;
            let dx = (noise(i, 18) - 0.5) * (0.22 + d * 0.35);
            let w = size * (0.008 + 0.08 * noise(i, 19));
            let mid = self.at(0.5, y) + vec2(size * dx, 0.);
            let ink = light(gold, (1. - d) * (0.15 + 0.6 * self.classic_band(d)));
            stroke(
                mesh,
                mid - vec2(w, 0.),
                mid + vec2(w, 0.),
                size * 0.0025,
                ink,
                ink,
            );
        }
    }

    fn warp(&self, mesh: &mut Mesh) {
        let t = self.classic_phase;
        let size = self.size();
        let center = self.at(
            0.5 + 0.085 * (t * 0.55).sin(),
            0.5 + 0.09 * (t * 0.42).cos(),
        );
        let high = self.classic_treble();
        // Each lane has its own depth. Perspective gives the field a long,
        // dense core and turns nearby pinpoints into streaks on the beat.
        for i in 0..12 {
            let u = i as f32 / 12.;
            let dir = Vec2::angled(u * TAU + 0.14 * t);
            let c = self.classic_color(u);
            let offset = 0.26 + 0.16 * (t * 0.6 + i as f32).sin();
            glow(
                mesh,
                center + dir * (offset * size),
                Vec2::splat(size * (0.40 + 0.16 * self.classic_kick)),
                c,
                0.015 + 0.19 * self.classic_band(u) + 0.11 * self.classic_hit,
            );
        }
        let reach = self.rect.size().length() * 0.88;
        for i in 0..1150 {
            let u = noise(i, 21);
            let level = self.classic_band(u);
            let depth = (noise(i, 22) + t * (0.19 + 0.21 * noise(i, 23))).fract();
            let lane = Vec2::angled(TAU * u + t * 0.13 + 0.16 * depth * self.classic_kick);
            let distance = 0.009 * size + reach * depth.powi(3) * (1. + 0.48 * self.classic_hit);
            let head = center + lane * distance;
            let length =
                (0.005 + 0.19 * level + 0.54 * self.classic_kick) * distance * depth + size * 0.001;
            let tail = head - lane * length;
            if !self.rect.expand(size * 0.06).contains(tail) {
                continue;
            }
            let width = size
                * (0.00075 + (0.0027 + 0.003 * self.classic_kick) * depth.powi(2) * noise(i, 25));
            let c = self.classic_color(u);
            let strength = (depth * 6.).min(1.)
                * (0.18 + level * 0.92 + 0.38 * high + 0.45 * self.classic_kick);
            let halo = light(c, 0.32 * strength);
            stroke(mesh, tail, head, width * 7., Color32::TRANSPARENT, halo);
            stroke(
                mesh,
                head,
                head + lane * width * 7.,
                width * 7.,
                halo,
                Color32::TRANSPARENT,
            );
            stroke(
                mesh,
                tail,
                head,
                width,
                light(c, 0.02),
                light(c.lerp(Color::WHITE, 0.24), 1.8 * strength),
            );
            if i % 4 == 0 {
                glow(mesh, head, Vec2::splat(width * 7.), c, strength * 0.85);
            }
        }
        let flare = self.classic_color(0.55);
        glow(
            mesh,
            center,
            Vec2::splat(size * (0.06 + self.classic_kick * 0.20)),
            flare,
            0.25 + self.classic_kick * 0.58,
        );
        glow(
            mesh,
            center,
            vec2(
                size * (0.22 + high * 0.55 + 0.23 * self.classic_kick),
                size * (0.003 + 0.009 * high),
            ),
            flare,
            0.36 + high * 0.77,
        );
        glow(
            mesh,
            center,
            Vec2::splat(size * 0.028),
            flare.lerp(Color::WHITE, 0.6),
            0.72 + self.classic_kick,
        );
    }
}

fn noise(index: u32, seed: u32) -> f32 {
    let mut x = index ^ seed.wrapping_mul(0x9e3779b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

// Egui blends premultiplied color. Zero alpha lets overlapping lights add.
fn light(c: Color, gain: f32) -> Color32 {
    let col = rgb(c, gain);
    Color32::from_rgb_additive(col.r(), col.g(), col.b())
}

fn quad(mesh: &mut Mesh, a: Pos2, b: Pos2, c: Pos2, d: Pos2, colors: [Color32; 4]) {
    let start = mesh.vertices.len() as u32;
    for (pos, ink) in [a, b, c, d].into_iter().zip(colors) {
        mesh.colored_vertex(pos, ink);
    }
    mesh.add_triangle(start, start + 1, start + 2);
    mesh.add_triangle(start, start + 2, start + 3);
}

fn stroke(mesh: &mut Mesh, a: Pos2, b: Pos2, width: f32, from: Color32, to: Color32) {
    let d = (b - a).normalized().rot90() * width;
    let clear = Color32::TRANSPARENT;
    let n = mesh.vertices.len() as u32;
    for (pos, color) in [
        (a - d, clear),
        (b - d, clear),
        (a, from),
        (b, to),
        (a + d, clear),
        (b + d, clear),
    ] {
        mesh.colored_vertex(pos, color);
    }
    for i in n..n + 4 {
        mesh.add_triangle(i, i + 1, i + 2);
    }
}

fn glow(mesh: &mut Mesh, center: Pos2, radii: Vec2, c: Color, gain: f32) {
    const N: u32 = 24;
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, light(c, gain));
    for i in 0..N {
        let dir = Vec2::angled(TAU * i as f32 / N as f32) * radii;
        let a = first + 1 + i * 3;
        let b = first + 1 + (i + 1) % N * 3;
        mesh.colored_vertex(center + dir * 0.24, light(c, gain * 0.55));
        mesh.colored_vertex(center + dir * 0.58, light(c, gain * 0.15));
        mesh.colored_vertex(center + dir, Color32::TRANSPARENT);
        mesh.add_triangle(first, a, b);
        for j in 0..2 {
            mesh.add_triangle(a + j, b + j, b + j + 1);
            mesh.add_triangle(a + j, b + j + 1, a + j + 1);
        }
    }
}
