//! Render the background as two soft light bands in screen space. The same
//! meshes work with native glow and software renderers, without extra textures.
use egui::{vec2, Color32, Context, Mesh, Rect};

pub fn paint(ctx: &Context, bounds: Rect, phase: f32) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(bounds, 0., crate::theme::BACK);
    for (index, rgb) in [[99, 81, 218], [14, 163, 180]].into_iter().enumerate() {
        let mut mesh = Mesh::default();
        let k = index as f32;
        // Extra samples around the crest retain a narrow, luminous edge.
        let profile = [
            (-0.52, 0),
            (-0.27, 22),
            (-0.13, 48),
            (-0.05, 76),
            (-0.01, 90),
            (0., 105),
            (0.018, 67),
            (0.08, 39),
            (0.22, 14),
            (0.4, 0),
        ];
        let stride = profile.len() as u32;
        for i in 0..=64 {
            let x = i as f32 / 64.;
            let wave = (x * 6. + phase + k * 2.).sin();
            let y = 0.28 + k * 0.37 + 0.14 * wave + 0.08 * (x * 9. - phase * 0.7).cos();
            for (j, (offset, alpha)) in profile.iter().enumerate() {
                let pos = bounds.lerp_inside(vec2(x, y + offset * (1. + 0.38 * wave)));
                let [r, g, b] = rgb;
                mesh.colored_vertex(pos, Color32::from_rgba_unmultiplied(r, g, b, *alpha));
                if i > 0 && j > 0 {
                    let n = i * stride + j as u32;
                    mesh.add_triangle(n - stride - 1, n - stride, n);
                    mesh.add_triangle(n - stride - 1, n, n - 1);
                }
            }
        }
        painter.add(mesh);
    }
}
