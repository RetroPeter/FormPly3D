//! The view cube in the bottom left corner: it turns with the model, its sides, edges and
//! corners can be clicked for a straight or a slanted view, and X, Y and Z run along its edges.

use crate::i18n::Text;
use cad_record::Vec3;
use cad_view::Camera;
use cad_view::vec::Vec3Ops;

use crate::style;

/// Half the cube's edge on screen, in points.
const HALF: f32 = 32.0;
/// Where a side's middle part ends (the rest of the side belongs to its edges and corners).
const INNER: f64 = 0.55;

/// Outward normal, the two directions spanning the side, and the label.
type Side = ([f64; 3], [f64; 3], [f64; 3], Text);

const SIDES: [Side; 6] = [
    ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], Text::new("Oben", "Top")),
    ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], Text::new("Unten", "Bottom")),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], Text::new("Vorne", "Front")),
    ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], Text::new("Hinten", "Back")),
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], Text::new("Rechts", "Right")),
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], Text::new("Links", "Left")),
];

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// The area the cube takes up in `view`: down in the bottom right corner, just above the line
/// with the mouse help (it stays put when that line fades out).
pub fn rect(view: egui::Rect) -> egui::Rect {
    egui::Rect::from_center_size(view.right_bottom() + egui::vec2(-80.0, -94.0), egui::vec2(140.0, 140.0))
}

/// One clickable piece of a visible side: its outline on screen and the direction it stands for.
struct Cell {
    poly: Vec<egui::Pos2>,
    dir: [f64; 3],
}

/// A point of the cube (each coordinate -1…1) on screen.
fn project(cam: &Camera, c: egui::Pos2, p: [f64; 3]) -> egui::Pos2 {
    let (r, u, _) = cam.basis();
    let v = v3(p);
    c + egui::vec2(v.dot(r) as f32, -(v.dot(u) as f32)) * HALF
}

/// The visible sides, back to front, with how much each faces the viewer.
fn visible(cam: &Camera) -> Vec<(usize, f64)> {
    let b = cam.back();
    let mut v: Vec<(usize, f64)> = SIDES.iter().enumerate().map(|(i, s)| (i, v3(s.0).dot(b))).filter(|(_, f)| *f > 1e-3).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

/// The 3×3 pieces of a side: the middle (the side itself), four edges and four corners.
fn cells(cam: &Camera, c: egui::Pos2, side: usize) -> Vec<Cell> {
    let (n, u, w, _) = SIDES[side];
    let at = |a: f64, b: f64| project(cam, c, [n[0] + u[0] * a + w[0] * b, n[1] + u[1] * a + w[1] * b, n[2] + u[2] * a + w[2] * b]);
    let cuts = [(-1.0, -INNER, -1.0), (-INNER, INNER, 0.0), (INNER, 1.0, 1.0)];
    let mut out = Vec::with_capacity(9);
    for (a0, a1, da) in cuts {
        for (b0, b1, db) in cuts {
            let dir = [0, 1, 2].map(|k| n[k] + u[k] * da + w[k] * db);
            out.push(Cell { poly: vec![at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)], dir });
        }
    }
    out
}

fn inside(poly: &[egui::Pos2], p: egui::Pos2) -> bool {
    let mut sign = 0.0f32;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        let c = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// The direction under `pos` (a side, an edge or a corner), if the pointer is on the cube.
pub fn hit(cam: &Camera, view: egui::Rect, pos: egui::Pos2) -> Option<[f64; 3]> {
    let c = rect(view).center();
    // front-most sides first
    visible(cam).into_iter().rev().find_map(|(side, _)| cells(cam, c, side).into_iter().find(|cell| inside(&cell.poly, pos)).map(|cell| cell.dir))
}

/// Draws the cube and its axes; `hover` is the pointer, when it is over the view.
pub fn paint(painter: &egui::Painter, cam: &Camera, view: egui::Rect, hover: Option<egui::Pos2>) {
    let c = rect(view).center();
    let hot = hover.and_then(|p| hit(cam, view, p));
    let line = egui::Stroke::new(1.0, style::pal().text_dim.gamma_multiply(0.55));
    // X, Y and Z along the edges from the corner at the origin side: under the cube first, so
    // edges at the back stay hidden, then the edges in sight again on top
    let o = project(cam, c, [-1.0, -1.0, -1.0]);
    let axes = [
        ([1.9, -1.0, -1.0], egui::Color32::from_rgb(0xE5, 0x48, 0x4D), "X", [2usize, 1]),
        ([-1.0, 1.9, -1.0], egui::Color32::from_rgb(0x30, 0xA4, 0x6C), "Y", [5, 1]),
        ([-1.0, -1.0, 1.9], egui::Color32::from_rgb(0x3E, 0x63, 0xDD), "Z", [5, 2]),
    ];
    for (end, col, _, _) in axes {
        painter.line_segment([o, project(cam, c, end)], egui::Stroke::new(2.0, col));
    }
    let shown = visible(cam);
    for &(side, facing) in &shown {
        let (n, u, w, label) = SIDES[side];
        let corner = |a: f64, b: f64| project(cam, c, [0, 1, 2].map(|k| n[k] + u[k] * a + w[k] * b));
        let quad = vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        // lighter the more it faces the viewer
        let [away, facing_us] = style::pal().cube.map(f64::from);
        let shade = (away + (facing_us - away) * facing) as u8;
        painter.add(egui::Shape::convex_polygon(quad, egui::Color32::from_rgba_unmultiplied(shade, shade, shade.saturating_add(3), 245), line));
        if let Some(h) = hot {
            for cell in cells(cam, c, side) {
                if cell.dir == h {
                    painter.add(egui::Shape::convex_polygon(cell.poly, style::pal().accent.gamma_multiply(0.35), egui::Stroke::NONE));
                }
            }
        }
        if facing > 0.35 {
            let size = (8.0 + 4.0 * facing) as f32;
            let col = style::pal().text.gamma_multiply((0.35 + 0.65 * facing) as f32);
            painter.text(corner(0.0, 0.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(size), col);
        }
    }
    for (end, col, name, sides) in axes {
        let e = project(cam, c, end);
        // an edge is in sight when one of its two sides is
        if sides.iter().any(|s| shown.iter().any(|(v, _)| v == s)) {
            painter.line_segment([o, e], egui::Stroke::new(2.0, col));
        }
        let away = (e - o).normalized() * 8.0;
        painter.text(e + away, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(11.0), col);
    }
}

/// The standard view for a straight side, or None for an edge or a corner.
pub fn standard(dir: [f64; 3]) -> Option<cad_view::StandardView> {
    use cad_view::StandardView as S;
    Some(match dir {
        [0.0, 0.0, 1.0] => S::Top,
        [0.0, 0.0, -1.0] => S::Bottom,
        [0.0, -1.0, 0.0] => S::Front,
        [0.0, 1.0, 0.0] => S::Back,
        [1.0, 0.0, 0.0] => S::Right,
        [-1.0, 0.0, 0.0] => S::Left,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_the_front_is_the_front() {
        let mut cam = Camera::default();
        let (yaw, pitch) = cad_view::StandardView::Front.angles();
        cam.yaw = yaw;
        cam.pitch = pitch;
        let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        assert_eq!(hit(&cam, view, rect(view).center()), Some([0.0, -1.0, 0.0]));
        // the iso view sees three sides; the corner between them is a slanted view
        let iso = Camera::default();
        let corner = project(&iso, rect(view).center(), [0.95, -0.95, 0.95]);
        let d = hit(&iso, view, corner);
        assert!(d.is_some_and(|d| d.iter().all(|v| v.abs() == 1.0)), "{d:?}");
        assert!(standard([0.0, 0.0, 1.0]).is_some() && standard([1.0, -1.0, 1.0]).is_none());
    }
}
