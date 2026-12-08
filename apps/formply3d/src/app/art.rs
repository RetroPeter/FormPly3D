//! Small line drawings in the accent colour: the template tiles and the Tipps animations.

use crate::style;
use egui::{Painter, Pos2, Rect, Stroke, pos2, vec2};

/// Isometric projection of (x, y, z) into `r`, `s` points per unit, about `o`.
pub(super) struct Iso {
    pub o: Pos2,
    pub s: f32,
}

impl Iso {
    pub fn new(r: Rect, s: f32, lift: f32) -> Self {
        Iso { o: r.center() + vec2(0.0, lift), s }
    }

    pub fn p(&self, x: f32, y: f32, z: f32) -> Pos2 {
        let c = 0.866;
        self.o + vec2((x - y) * c, (x + y) * 0.5 - z) * self.s
    }

    /// A box's visible outline from (x0,y0,z0) to (x1,y1,z1).
    pub fn cuboid(&self, p: &Painter, a: [f32; 3], b: [f32; 3], fill: egui::Color32) {
        let [x0, y0, z0] = a;
        let [x1, y1, z1] = b;
        let top = vec![self.p(x0, y0, z1), self.p(x1, y0, z1), self.p(x1, y1, z1), self.p(x0, y1, z1)];
        let left = vec![self.p(x0, y1, z0), self.p(x1, y1, z0), self.p(x1, y1, z1), self.p(x0, y1, z1)];
        let right = vec![self.p(x1, y0, z0), self.p(x1, y1, z0), self.p(x1, y1, z1), self.p(x1, y0, z1)];
        for (pts, k) in [(left, 0.75), (right, 0.6), (top, 1.0)] {
            p.add(egui::Shape::convex_polygon(pts, fill.gamma_multiply(k), stroke()));
        }
    }

    /// An upright cylinder's outline: centre (x, y), radius, from z0 to z1.
    pub fn cylinder(&self, p: &Painter, c: [f32; 2], r: f32, z: [f32; 2], fill: egui::Color32) {
        let ring = |zz: f32| (0..=32).map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            self.p(c[0] + r * a.cos(), c[1] + r * a.sin(), zz)
        }).collect::<Vec<_>>();
        let (bottom, top) = (ring(z[0]), ring(z[1]));
        // the side: left and right extremes of the ellipse joined
        let lx = top.iter().map(|q| q.x).fold(f32::MAX, f32::min);
        let rx = top.iter().map(|q| q.x).fold(f32::MIN, f32::max);
        let dz = (z[1] - z[0]) * self.s;
        let mid = self.p(c[0], c[1], z[1]);
        // the side down to the front half of the bottom ellipse (a straight bottom edge left the
        // round part unfilled: it read as a white box)
        let mut front: Vec<Pos2> = bottom.iter().copied().filter(|q| q.y >= mid.y + dz - 0.01).collect();
        front.sort_by(|a, b| b.x.total_cmp(&a.x));
        let mut side = vec![pos2(lx, mid.y), pos2(rx, mid.y)];
        side.extend(front.iter().copied());
        p.add(egui::Shape::convex_polygon(side, fill.gamma_multiply(0.65), Stroke::NONE));
        p.add(egui::Shape::line(front, stroke()));
        p.line_segment([pos2(lx, mid.y), pos2(lx, mid.y + dz)], stroke());
        p.line_segment([pos2(rx, mid.y), pos2(rx, mid.y + dz)], stroke());
        p.add(egui::Shape::convex_polygon(top, fill, stroke()));
    }
}

pub(super) fn stroke() -> Stroke {
    Stroke::new(1.3, style::ACCENT)
}

pub(super) fn fill() -> egui::Color32 {
    egui::Color32::from_rgb(246, 226, 230)
}
