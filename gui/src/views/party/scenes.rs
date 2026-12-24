use super::{level_at, paint_ball, paint_lights, rgb, sample, Graphic, Palette};
use ajazz_audio::{reaction::Reaction, AUDIO_BANDS};
use ajazz_rgb::color::Color;
use egui::{vec2, Color32, Mesh, Painter, Pos2, Rect, Vec2};
use std::f32::consts::{PI, TAU};

/// Display-rate motion combined with the palette from the keyboard renderer.
pub(super) struct Scene<'a> {
    pub rect: Rect,
    pub colors: &'a Palette,
    pub phase: f32,
    pub energy: f32,
    pub kick: f32,
    pub layers: Reaction,
    pub mid_phase: f32,
    pub high_phase: f32,
}

impl Scene<'_> {
    pub fn paint(&self, p: &Painter, graphic: Graphic) {
        let render = match graphic {
            Graphic::Chaos => {
                paint_lights(
                    p,
                    self.rect,
                    self.colors,
                    self.phase,
                    self.energy,
                    self.kick,
                );
                paint_ball(p, self.rect, self.colors, &self.layers.bands, self.kick);
                let mut mesh = Mesh::default();
                self.orbits(&mut mesh);
                p.add(mesh);
                return;
            }
            Graphic::Silk => Self::silk,
            Graphic::Horizon => Self::horizon,
            Graphic::Warp => Self::warp,
            Graphic::Bloom => Self::bloom,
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

    fn band(&self, t: f32) -> f32 {
        level_at(&self.layers.bands, t.clamp(0., 1.))
    }

    fn treble(&self) -> f32 {
        let highs = &self.layers.bands[AUDIO_BANDS * 3 / 4..];
        let energy = highs.iter().sum::<f32>() / highs.len() as f32;
        (energy.max(0.65 * self.layers.highs) + 0.58 * self.layers.sparkle).min(1.)
    }

    fn at(&self, u: f32, v: f32) -> Pos2 {
        self.rect.lerp_inside(vec2(u, v))
    }

    fn size(&self) -> f32 {
        self.rect.size().min_elem()
    }

    // A midrange trace inside the bass ring, an expanding percussion rim
    // and short treble rays beyond the spectrum. Each has its own clock.
    fn orbits(&self, mesh: &mut Mesh) {
        let size = self.size();
        let center = self.rect.center();
        let mids = self.layers.mids;
        let snap = self.layers.snap.sqrt();
        let ring = 0.126 + 0.081 * self.kick;
        for strand in 0..2 {
            let sign = if strand == 0 { 1. } else { -1. };
            let mut previous = center;
            let mut ink = Color32::TRANSPARENT;
            for i in 0..=128 {
                let angle = TAU * i as f32 / 128.;
                let t = 0.5 + 0.5 * (angle + self.mid_phase * sign).cos();
                let displacement = (3. * angle + sign * self.mid_phase).sin() * 0.14
                    + (5. * angle - self.mid_phase).cos() * 0.068;
                let r = ring * (0.38 + 0.1 * sign + mids * (0.19 + displacement));
                let point = center + Vec2::angled(angle) * (size * r);
                let c = self.color(t);
                let next = light(c, (0.16 + 0.9 * mids) * (0.32 + self.band(0.25 + t * 0.3)));
                if i > 0 {
                    stroke(
                        mesh,
                        previous,
                        point,
                        size * 0.011,
                        light(c, mids * 0.12),
                        light(c, mids * 0.12),
                    );
                    stroke(
                        mesh,
                        previous,
                        point,
                        size * (0.001 + 0.002 * mids),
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
        let sparkle = self.treble();
        for i in 0..340 {
            let u = noise(i, 1);
            let v = noise(i, 2) * bottom;
            let flicker = (self.high_phase * 1.4 + 91. * u).sin() * 0.5 + 0.5;
            let c = self.color(u).lerp(Color::WHITE, 0.35);
            let r = self.size() * (0.00045 + 0.0012 * noise(i, 3).powi(5));
            let gain = (0.14 + 1.25 * sparkle + self.layers.sparkle * 0.85)
                * (0.23 + flicker)
                * (1. - 0.65 * v);
            let drift = (u * 15. + self.phase).sin() * self.energy * 0.032;
            mesh.add_colored_rect(
                Rect::from_center_size(
                    self.at(u, v + drift),
                    Vec2::splat((2. + 3. * self.layers.sparkle) * r),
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
        let t = self.phase;
        let treble = self.treble();
        self.dust(mesh, 1.);
        for j in 0..5 {
            let u = (j as f32 + 0.5) / 5.;
            glow(
                mesh,
                self.at(u, 0.5 + 0.19 * (t + u * 7.).sin()),
                self.rect.size() * vec2(0.36, 0.60),
                self.color(u),
                0.035 + 0.32 * self.band(u) + 0.17 * self.kick,
            );
        }
        for layer in 0..3 {
            let k = layer as f32;
            let phase = [
                t,
                -0.77 * self.mid_phase + 2.4,
                0.58 * self.high_phase + 4.7,
            ][layer];
            let drive = [self.kick, self.layers.mids, treble][layer];
            let mut last = [Pos2::ZERO; THREADS + 1];
            let mut last_ink = Color32::TRANSPARENT;
            for i in 0..=STEPS {
                let u = i as f32 / STEPS as f32;
                // Average neighboring bins so narrow peaks bend the fabric smoothly.
                let level =
                    (self.band(u - 0.035) + 2. * self.band(u) + self.band(u + 0.035)) * 0.25;
                let edge = (PI * u).sin().max(0.).sqrt();
                // Each hit pushes two bright folds out from the middle.
                let wave = ((2. * u - 1.).abs() - (1. - self.layers.snap.sqrt()) * 1.28) * 7.;
                let crest = self.layers.snap.sqrt() * (-wave * wave).exp();
                let amplitude = 0.035 + edge * (0.03 + 0.115 * level + 0.17 * drive);
                let ripple =
                    (u * 28. - 2. * self.high_phase + k).sin() * treble * (0.016 + 0.026 * k);
                let c = self.color(u + 0.11 * (u * 6. + phase).sin() + (k - 1.) * 0.12);
                let strength =
                    (0.31 + 0.86 * level + 0.58 * drive + 1.1 * crest) * (0.68 + 0.16 * k);
                let mut row = [Pos2::ZERO; THREADS + 1];
                for (j, point) in row.iter_mut().enumerate() {
                    let v = j as f32 / THREADS as f32;
                    let a = u * (7.4 + k * 1.35) + phase + v * (1.4 + drive) + 0.65 * crest;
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
        let t = self.phase;
        let skyline = 0.615;
        let sun = self.at(0.5, skyline) - vec2(0., (0.132 + 0.067 * self.kick) * size);
        let radius = size * (0.128 + 0.037 * self.energy + 0.095 * self.kick);
        let gold = self.color(0.36);
        let horizon = self.at(0.5, skyline);
        glow(
            mesh,
            horizon,
            self.rect.size() * vec2(1., 0.7),
            self.color(0.73),
            0.38 + self.energy * 0.32,
        );
        glow(
            mesh,
            sun,
            Vec2::splat(radius * 2.7),
            gold,
            0.43 + 0.72 * self.kick,
        );
        self.dust(mesh, skyline);
        // Rising spectrum beams behind the peaks.
        for i in 0..64 {
            let u = (i as f32 + 0.5) / 64.;
            let power = self.band(u);
            let c = self.color(u);
            let base = self.at(u, skyline);
            let top = base - vec2(0., size * (0.16 + 0.30 * power + 0.14 * self.layers.mids));
            let beam = light(c, power * (0.62 + 0.55 * self.layers.snap));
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
                .lerp(self.color(0.03), (y + 1.) * 0.5)
                .lerp(Color::WHITE, (1. - y) * 0.28);
            let center = sun + vec2(0., radius * y);
            let dx = vec2(radius * angle.sin(), 0.);
            (center - dx, center + dx, rgb(c, 1.12 + 0.38 * self.kick))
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
                            + 0.16 * self.band(u)
                            + 0.105 * self.layers.mids
                            + 0.035 * self.layers.snap
                            + 0.046 * (u * 18. + k * 3.8 + 0.16 * self.mid_phase).sin()
                            + 0.044 * (u * 43. - k * 2.1).cos()
                            + 0.06 * noise(j, layer + 5));
                let peak = self.at(u, skyline) - vec2(0., size * h);
                let base = self.at(u + 0.036 * (u * TAU).sin(), skyline);
                let c = self.color(u);
                if j > 0 {
                    let slope = ((prev.y - peak.y) / size * 6.).clamp(-0.5, 0.5);
                    let shade = (0.32 - k * 0.112) * (1. + slope) * (1. + 0.95 * self.kick);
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
                    let edge = light(c, 0.31 + 0.65 * self.band(u));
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
        let haze = rgb(self.color(0.75), 0.16);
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
            let c = self.color(0.5 + i as f32 / 48.);
            stroke(
                mesh,
                horizon,
                self.at(u, 1.),
                size * (0.0018 + 0.002 * self.kick),
                light(c, 0.12),
                light(c, 0.8),
            );
        }
        // One sweep across the road. Drawing a halo for each perspective
        // line would add them all together and wash out the horizon.
        let sweep = (1. - self.layers.snap.sqrt()) * 1.4;
        let y = skyline + (1. - skyline) * sweep;
        for i in 0..24 {
            let u = i as f32 / 24.;
            let v = (i + 1) as f32 / 24.;
            let gain = 0.52 * self.layers.snap.sqrt();
            stroke(
                mesh,
                self.at(u, y),
                self.at(v, y),
                size * 0.038,
                light(self.color(u), gain),
                light(self.color(v), gain),
            );
        }
        for j in 0..34 {
            let depth = 1. / (1. + (j as f32 - (t * 1.55).fract()) * 0.55);
            let y = skyline + (1. - skyline) * depth;
            let c = self.color(depth);
            let front = ((depth - sweep) * 8.).powi(2);
            let surge = self.layers.snap.sqrt() * (-front).exp() * (depth * 2.5).min(1.);
            let value = (0.12 + depth * 0.60 + self.kick * 0.35 + surge) * (depth * 5.).min(1.);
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
            let ink = light(
                gold,
                (1. - d) * (0.15 + 0.42 * self.band(d) + 0.92 * self.treble()),
            );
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
        let t = self.phase;
        let size = self.size();
        let center = self.at(
            0.5 + (0.055 + 0.09 * self.layers.mids) * (self.mid_phase * 0.55).sin(),
            0.5 + 0.09 * (self.mid_phase * 0.42).cos(),
        );
        let high = self.treble();
        // Each lane has its own depth. Perspective gives the field a long,
        // dense core and turns nearby pinpoints into streaks on the beat.
        for i in 0..12 {
            let u = i as f32 / 12.;
            let dir = Vec2::angled(u * TAU + 0.14 * t);
            let c = self.color(u);
            let offset = 0.26 + 0.16 * (t * 0.6 + i as f32).sin();
            glow(
                mesh,
                center + dir * (offset * size),
                Vec2::splat(size * (0.40 + 0.16 * self.kick)),
                c,
                0.015 + 0.19 * self.band(u) + 0.11 * self.layers.snap,
            );
        }
        let reach = self.rect.size().length() * 0.88;
        for i in 0..1150 {
            let u = noise(i, 21);
            let level = self.band(u);
            let depth = (noise(i, 22) + t * (0.19 + 0.21 * noise(i, 23))).fract();
            let lane =
                Vec2::angled(TAU * u + self.mid_phase * 0.13 + 0.28 * depth * self.layers.mids);
            let distance = 0.009 * size + reach * depth.powi(3);
            let head = center + lane * distance;
            let length = (0.005 + 0.19 * level + 0.48 * self.kick + 0.21 * self.layers.snap)
                * distance
                * depth
                + size * 0.001;
            let tail = head - lane * length;
            if !self.rect.expand(size * 0.06).contains(tail) {
                continue;
            }
            let width = size
                * (0.00075 + (0.0027 + 0.003 * self.layers.sparkle) * depth.powi(2) * noise(i, 25));
            let c = self.color(u);
            let strength =
                (depth * 6.).min(1.) * (0.18 + level * 0.92 + 0.38 * high + 0.45 * self.kick);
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
        let flare = self.color(0.55);
        glow(
            mesh,
            center,
            Vec2::splat(size * (0.06 + self.kick * 0.20)),
            flare,
            0.25 + self.kick * 0.58,
        );
        glow(
            mesh,
            center,
            vec2(
                size * (0.22 + high * 0.23 + 0.55 * self.layers.snap),
                size * (0.003 + 0.014 * self.layers.snap),
            ),
            flare,
            0.36 + high * 0.77,
        );
        glow(
            mesh,
            center,
            Vec2::splat(size * 0.028),
            flare.lerp(Color::WHITE, 0.6),
            0.72 + self.kick,
        );
    }

    fn bloom(&self, mesh: &mut Mesh) {
        let t = self.phase;
        let center = self.rect.center();
        let size = self.size();
        let high = self.treble();
        self.dust(mesh, 1.);
        for side in [-1., 1.] {
            let tint = self.color(0.5 + side * 0.45);
            glow(
                mesh,
                center + vec2(side * size * 0.32, 0.),
                Vec2::splat(size * 0.68),
                tint,
                0.06 + 0.24 * self.energy + 0.22 * self.kick,
            );
        }
        // Release sparks from the flower on each attack. Their travel follows
        // the decay of the impact, so a sustained tone doesn't fire new bursts.
        let burst = self.layers.snap.sqrt();
        for i in 0..180 {
            let u = noise(i, 27);
            let ray = Vec2::angled(u * TAU + t * 0.18);
            let radius = size * (0.22 + (1. - burst) * (0.27 + 0.66 * noise(i, 28)));
            let end = center + ray * radius;
            let color = self.color(u);
            stroke(
                mesh,
                end - ray * size * (0.02 + 0.14 * burst),
                end,
                size * 0.0025,
                Color32::TRANSPARENT,
                light(color, burst * 1.3),
            );
            glow(mesh, end, Vec2::splat(size * 0.012), color, burst);
        }
        // Counter-rotating whorls with tapered, twisting veins. Opposing
        // petals share a band so the flower keeps its bilateral symmetry.
        for (layer, count) in [16, 12, 8].into_iter().enumerate() {
            let k = layer as f32;
            let turn = [0.14, -0.22, 0.33][layer];
            let orbit = [t, self.mid_phase, self.high_phase][layer];
            let drive = [self.kick, self.layers.mids, high][layer];
            let rotation = turn * orbit + 0.4 * k;
            let base = [0.38, 0.26, 0.16][layer];
            for petal in 0..count {
                let u = (petal % (count / 2)) as f32 / (count / 2 - 1) as f32;
                let level = self.band(u);
                let c = self.color(u);
                let angle = TAU * petal as f32 / count as f32 + rotation;
                let axis = Vec2::angled(angle);
                let length = size * base * (0.49 + 0.32 * level + 0.46 * drive);
                let twist = (0.19 + 0.2 * self.layers.mids) * (orbit * 0.74 + k + u * 2.5).sin();
                let spread = (0.19 + 0.085 * k) * (0.53 + drive * 0.67 + self.layers.snap * 0.34);
                let root = size * (0.026 + (2. - k) * 0.02 + 0.043 * self.kick);
                let mut previous = [center + axis * root; 13];
                let mut ink = [Color32::TRANSPARENT; 13];
                let fill = light(c, 0.06 + level * 0.29 + 0.17 * self.kick);
                let shade = light(c, 0.03);
                for j in 1..=28 {
                    let x = j as f32 / 28.;
                    let curve = (PI * x).sin().max(0.);
                    let normal = axis.rot90() * (length * curve);
                    let mid =
                        center + axis * egui::lerp(root..=length, x) + normal * (twist * (1. - x));
                    let half = normal * (spread * (0.35 + x));
                    quad(
                        mesh,
                        previous[0],
                        mid - half,
                        mid + half,
                        previous[12],
                        [fill, fill, shade, shade],
                    );
                    for vein in 0..previous.len() {
                        let fraction = vein as f32 / 6. - 1.;
                        let pos = mid + half * fraction;
                        let gain = (0.21 + 0.56 * fraction.abs().powi(5))
                            * (0.65 + level)
                            * (0.17 + 0.83 * curve);
                        let next = light(
                            c.lerp(Color::WHITE, 0.26 * x),
                            gain * (1. + 0.35 * self.layers.snap),
                        );
                        stroke(mesh, previous[vein], pos, size * 0.0018, ink[vein], next);
                        previous[vein] = pos;
                        ink[vein] = next;
                    }
                }
                let tip = center + axis * length;
                glow(
                    mesh,
                    tip,
                    Vec2::splat(size * (0.019 + 0.021 * level + 0.023 * self.layers.sparkle)),
                    c,
                    0.5 + level,
                );
                glow(
                    mesh,
                    tip,
                    Vec2::splat(size * 0.005),
                    Color::WHITE,
                    0.4 + high,
                );
            }
        }
        let core = size * (0.025 + 0.046 * self.kick);
        glow(mesh, center, Vec2::splat(core * 2.1), self.color(0.5), 0.36);
        for i in 0..144 {
            let a = i as f32 / 144.;
            let pos = center + Vec2::angled(i as f32 * 2.399963 - t * 0.65) * (core * a.sqrt());
            let ink = light(self.color(a).lerp(Color::WHITE, 0.5), 0.65 + high);
            mesh.add_colored_rect(Rect::from_center_size(pos, Vec2::splat(size * 0.0028)), ink);
        }
    }
}

// Stable per-particle values without an RNG or a per-frame particle allocation.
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
