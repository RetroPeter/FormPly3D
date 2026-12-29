//! Construction geometry: axes and points made from what is tapped on a body, and the planes,
//! axes and points of the design drawn in the view. They are features of the design, so they are
//! saved with it and can be changed in the history.

use super::*;
use crate::viewport::FacePick;
use cad_view::vec::Vec3Ops;

/// What a construction axis or point is made from.
#[derive(Clone, Debug)]
pub(super) enum Anchor {
    /// A body corner: a point there.
    Corner([f64; 3]),
    /// A spot on an edge: an axis along it (or through a round one's middle); a point at its
    /// middle (or a round one's centre).
    Edge { at: [f64; 3], straight: bool },
    /// A spot on a round face: the axis of the cylinder, the centre of the sphere.
    Face(FacePick),
}

impl Anchor {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Anchor::Corner(_) => t!("Ecke", "Corner"),
            Anchor::Edge { straight: true, .. } => t!("Gerade Kante", "Straight edge"),
            Anchor::Edge { .. } => t!("Runde Kante", "Round edge"),
            Anchor::Face(_) => t!("Runde Fläche", "Round face"),
        }
    }

    /// Where it was tapped, for its marker.
    pub(super) fn at(&self) -> [f64; 3] {
        match self {
            Anchor::Corner(at) | Anchor::Edge { at, .. } => *at,
            Anchor::Face(f) => f.point,
        }
    }

    /// The command making an axis of it (a corner makes none).
    pub(super) fn axis(&self) -> Option<(&'static str, Value)> {
        // a straight edge gives itself, a round edge or face its axis
        let on = match self {
            Anchor::Corner(_) => return None,
            Anchor::Edge { at, .. } => json!({ "edge": at }),
            Anchor::Face(f) => json!({ "face": f.point }),
        };
        Some(("construct.axis.through_cylinder", json!({ "face": on })))
    }

    /// The command making a point of it.
    pub(super) fn point(&self) -> (&'static str, Value) {
        match self {
            Anchor::Corner(at) => ("construct.point.vertex", json!({ "point": { "vertex": at } })),
            Anchor::Edge { at, straight: true } => ("construct.point.along_path", json!({ "path": { "edge": at } })),
            Anchor::Edge { at, .. } => ("construct.point.center", json!({ "of": { "edge": at } })),
            Anchor::Face(f) => ("construct.point.center", json!({ "of": { "face": f.point } })),
        }
    }
}

/// A dash-dot line's pieces in points on screen: long dash, gap, dot, gap; again every period.
const DASH_DOT: [(f64, f64); 2] = [(0.0, 16.0), (19.5, 21.0)];
const DASH_DOT_PERIOD: f64 = 24.0;

impl FormPlyApp {
    /// What a tap at `at` would make an axis or point from: a corner (only `corners`), else an
    /// edge, else a round face.
    pub(super) fn anchor_at(&self, at: egui::Pos2, corners: bool) -> Option<Anchor> {
        if corners && let Some(p) = self.view.corner_at(at) {
            return Some(Anchor::Corner(p));
        }
        if let Some(e) = self.view.edge_at(at) {
            return Some(Anchor::Edge { at: e.point, straight: self.view.edge_is_straight(&e) });
        }
        self.view.face_at(at).filter(|f| !self.view.face_is_planar(f)).map(Anchor::Face)
    }

    /// What an axis or point is made from: the one picked as a dot, the one under the pointer as
    /// a ring (or its face, faintly), so a tap can be aimed.
    pub(super) fn paint_anchors(&self, painter: &egui::Painter, picked: Option<&Anchor>, corners: bool) {
        let at = |a: &Anchor| self.view.project(cad_record::Vec3::new(a.at()[0], a.at()[1], a.at()[2]));
        let hover = painter.ctx().input(|i| i.pointer.hover_pos()).filter(|_| self.view.hovered);
        match hover.and_then(|p| self.anchor_at(p, corners)) {
            Some(Anchor::Face(f)) => self.view.draw_face(painter, &f, style::pal().accent.gamma_multiply(0.25)),
            Some(a) => {
                if let Some(p) = at(&a) {
                    painter.circle_stroke(p, 7.0, egui::Stroke::new(2.0, style::pal().accent.gamma_multiply(0.6)));
                }
            }
            None => {}
        }
        if let Some(p) = picked.and_then(at) {
            painter.circle_filled(p, 4.0, style::pal().accent);
        }
    }

    /// The construction axes to turn or repeat about: kernel name, and how a menu shows it.
    pub(super) fn axis_names(&self) -> Vec<(String, String)> {
        cad_engine::view::construction_axes(&self.session).into_iter().map(|(_, name, ..)| (name.clone(), feature_name(&name))).collect()
    }

    /// The construction points, in the plane coordinates of `frame` (for snapping in a sketch).
    pub(super) fn construction_points_in(&self, frame: &crate::direct::Frame) -> Vec<[f64; 2]> {
        let n = frame.normal();
        cad_engine::view::construction_points(&self.session)
            .into_iter()
            .filter_map(|(.., p)| {
                let rel = p - frame.origin;
                // only points lying in the sketch's plane
                (rel.dot(n).abs() < 1e-6 * n.dot(n).sqrt().max(1.0)).then(|| [rel.dot(frame.x) / frame.x.dot(frame.x), rel.dot(frame.y) / frame.y.dot(frame.y)])
            })
            .collect()
    }

    /// The construction planes, axes and points in the view, at a steady size on screen, each with
    /// its name. Where the model stands in front, a plane is left out; an axis or a point (often
    /// inside a body) shows faintly through.
    pub(super) fn paint_construction(&self, painter: &egui::Painter) {
        if self.sketching() || self.view.bare {
            return;
        }
        self.paint_construction_planes(painter);
        let half = 70.0 * self.view.mm_per_point();
        let edge = |seen: bool| egui::Stroke::new(1.4, style::pal().accent.gamma_multiply(if seen { 0.85 } else { 0.3 }));
        let name = |at: egui::Pos2, text: &str| painter.text(at + egui::vec2(6.0, -4.0), egui::Align2::LEFT_BOTTOM, feature_name(text), egui::FontId::proportional(11.5), style::pal().accent);
        for (_, label, origin, dir) in cad_engine::view::construction_axes(&self.session) {
            let len = dir.dot(dir).sqrt();
            if len < 1e-12 {
                continue;
            }
            // through the model and a little beyond, at least the steady size on screen
            let dir = dir * (1.0 / len);
            let (lo, hi) = self.view.reach_along(origin, dir).map_or((-half, half), |(lo, hi)| (lo.min(0.0) - half * 0.3, hi.max(0.0) + half * 0.3));
            let (lo, hi) = (lo.min(-half), hi.max(half));
            let along = |d: f64| origin + dir * (lo + d);
            // dash-dot, each piece as far in sight as it is
            let mm = self.view.mm_per_point();
            let steps = ((hi - lo) / (DASH_DOT_PERIOD * mm)).ceil() as usize;
            let pieces: Vec<(f64, f64)> = (0..steps).flat_map(|k| DASH_DOT.map(|(a, b)| ((k as f64 * DASH_DOT_PERIOD + a) * mm, ((k as f64 * DASH_DOT_PERIOD + b) * mm).min(hi - lo)))).filter(|(a, b)| a < b).collect();
            let seen = self.view.in_sight(&pieces.iter().map(|(a, b)| along((a + b) / 2.0)).collect::<Vec<_>>());
            for ((a, b), seen) in pieces.iter().zip(seen.iter()) {
                if let (Some(p), Some(q)) = (self.view.project(along(*a)), self.view.project(along(*b))) {
                    painter.line_segment([p, q], edge(*seen));
                }
            }
            if let Some(end) = self.view.project(along(hi - lo)) {
                name(end, &label);
            }
        }
        let points = cad_engine::view::construction_points(&self.session);
        let seen = self.view.in_sight(&points.iter().map(|(.., p)| *p).collect::<Vec<_>>());
        for ((_, label, p), seen) in points.iter().zip(seen.iter()) {
            let Some(at) = self.view.project(*p) else { continue };
            for d in [egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)] {
                painter.line_segment([at - d * 9.0, at - d * 3.5], edge(*seen));
                painter.line_segment([at + d * 3.5, at + d * 9.0], edge(*seen));
            }
            painter.circle_filled(at, 2.5, edge(*seen).color);
            // below right: an axis's name may stand above right of the same spot
            painter.text(at + egui::vec2(6.0, 4.0), egui::Align2::LEFT_TOP, feature_name(label), egui::FontId::proportional(11.5), style::pal().accent);
        }
    }

    /// A faint square of steady size on screen around each plane's point, with its name, so a
    /// plane made can be seen (and found again to sketch on).
    fn paint_construction_planes(&self, painter: &egui::Painter) {
        const CELLS: usize = 6;
        let half = 70.0 * self.view.mm_per_point();
        let fill = style::pal().accent.gamma_multiply(0.08);
        let edge = egui::Stroke::new(1.2, style::pal().accent.gamma_multiply(0.7));
        for (_, name, plane) in cad_engine::view::construction_planes(&self.session) {
            // a point of the plane at (u, v) in -1..1
            let at = |u: f64, v: f64| plane.origin + plane.x * (u * half) + plane.y * (v * half);
            let step = 2.0 / CELLS as f64;
            let grid = |i: usize| -1.0 + step * i as f64;
            let middles: Vec<_> = (0..CELLS * CELLS).map(|k| at(grid(k % CELLS) + step / 2.0, grid(k / CELLS) + step / 2.0)).collect();
            let seen = self.view.in_sight(&middles);
            if !seen.iter().any(|s| *s) {
                continue;
            }
            for (k, _) in seen.iter().enumerate().filter(|(_, s)| **s) {
                let (u, v) = (grid(k % CELLS), grid(k / CELLS));
                let quad: Vec<egui::Pos2> = [(u, v), (u + step, v), (u + step, v + step), (u, v + step)].iter().filter_map(|(a, b)| self.view.project(at(*a, *b))).collect();
                if quad.len() == 4 {
                    painter.add(egui::Shape::convex_polygon(quad, fill, egui::Stroke::NONE));
                }
            }
            // the rim, piece by piece where its cell is in sight
            let cell_seen = |i: usize, j: usize| seen[j.min(CELLS - 1) * CELLS + i.min(CELLS - 1)];
            for i in 0..CELLS {
                let rims = [((grid(i), -1.0), (grid(i + 1), -1.0), cell_seen(i, 0)), ((grid(i), 1.0), (grid(i + 1), 1.0), cell_seen(i, CELLS - 1)), ((-1.0, grid(i)), (-1.0, grid(i + 1)), cell_seen(0, i)), ((1.0, grid(i)), (1.0, grid(i + 1)), cell_seen(CELLS - 1, i))];
                for ((a, b), (c, d), shown) in rims {
                    if let (true, Some(p), Some(q)) = (shown, self.view.project(at(a, b)), self.view.project(at(c, d))) {
                        painter.line_segment([p, q], edge);
                    }
                }
            }
            if seen[(CELLS - 1) * CELLS] && let Some(corner) = self.view.project(at(-1.0, 1.0)) {
                painter.text(corner + egui::vec2(4.0, -2.0), egui::Align2::LEFT_BOTTOM, feature_name(&name), egui::FontId::proportional(11.5), style::pal().accent);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_anchor_makes_its_axis_and_point() {
        let corner = Anchor::Corner([1.0, 2.0, 3.0]);
        assert!(corner.axis().is_none());
        assert_eq!(corner.point(), ("construct.point.vertex", json!({ "point": { "vertex": [1.0, 2.0, 3.0] } })));
        let straight = Anchor::Edge { at: [0.0, 0.0, 1.0], straight: true };
        assert_eq!(straight.axis(), Some(("construct.axis.through_cylinder", json!({ "face": { "edge": [0.0, 0.0, 1.0] } }))));
        assert_eq!(straight.point().0, "construct.point.along_path");
        let round = Anchor::Edge { at: [0.0, 0.0, 1.0], straight: false };
        assert_eq!(round.point(), ("construct.point.center", json!({ "of": { "edge": [0.0, 0.0, 1.0] } })));
    }

    #[test]
    fn dash_dot_pieces_lie_in_one_period() {
        for (a, b) in DASH_DOT {
            assert!(0.0 <= a && a < b && b <= DASH_DOT_PERIOD);
        }
    }
}
