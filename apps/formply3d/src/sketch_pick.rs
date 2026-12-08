//! Finding the line, circle or arc of the open sketch under the pointer, in the sketch's own
//! coordinates (mm), for dimensions and constraints.

use cad_engine::Session;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Line { length: f64 },
    Circle { diameter: f64 },
    Arc { radius: f64 },
}

/// A sketch curve hit by the pointer, with a polyline of it in sketch coordinates (to highlight).
#[derive(Clone, Debug, PartialEq)]
pub struct CurveHit {
    pub id: String,
    pub shape: Shape,
    pub outline: Vec<[f64; 2]>,
}

pub fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

fn circle_outline(c: [f64; 2], r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let n = 48;
    (0..=n).map(|i| a0 + (a1 - a0) * f64::from(i) / f64::from(n)).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
}

/// Every drawn line, circle and arc of the open sketch with its size (not projected reference
/// geometry or construction lines), for dimension labels.
pub fn curves(s: &Session) -> Vec<CurveHit> {
    let Some(id) = s.active_sketch else { return Vec::new() };
    let Ok(state) = s.world_state() else { return Vec::new() };
    let Some(solved) = state.sketch(id) else { return Vec::new() };
    let sk = &solved.sketch;
    let pt = |i: usize| sk.points.get(i).map(|q| [q.pos.x, q.pos.y]);
    let mut out = Vec::new();
    for c in &sk.curves {
        if c.link.is_some() || c.construction {
            continue;
        }
        let (shape, outline) = match &c.kind {
            cad_engine::sketch::CurveKind::Line { a, b } => {
                let (Some(a), Some(b)) = (pt(*a), pt(*b)) else { continue };
                (Shape::Line { length: ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt() }, vec![a, b])
            }
            cad_engine::sketch::CurveKind::Circle { c: ci, r } => {
                let Some(cc) = pt(*ci) else { continue };
                (Shape::Circle { diameter: 2.0 * r }, circle_outline(cc, *r, 0.0, std::f64::consts::TAU))
            }
            cad_engine::sketch::CurveKind::Arc { c: ci, a, b } => {
                let (Some(cc), Some(a), Some(b)) = (pt(*ci), pt(*a), pt(*b)) else { continue };
                let r = ((a[0] - cc[0]).powi(2) + (a[1] - cc[1]).powi(2)).sqrt();
                let a0 = (a[1] - cc[1]).atan2(a[0] - cc[0]);
                let mut a1 = (b[1] - cc[1]).atan2(b[0] - cc[0]);
                if a1 <= a0 {
                    a1 += std::f64::consts::TAU;
                }
                (Shape::Arc { radius: r }, circle_outline(cc, r, a0, a1))
            }
            _ => continue,
        };
        out.push(CurveHit { id: c.id.clone(), shape, outline });
    }
    out
}

/// The curve of the open sketch nearest to `p` (sketch mm), within `tol` mm.
pub fn curve_at(s: &Session, p: [f64; 2], tol: f64) -> Option<CurveHit> {
    let id = s.active_sketch?;
    let state = s.world_state().ok()?;
    let solved = state.sketch(id)?;
    let sk = &solved.sketch;
    let pt = |i: usize| sk.points.get(i).map(|q| [q.pos.x, q.pos.y]);
    let mut best: Option<(f64, CurveHit)> = None;
    for c in &sk.curves {
        if c.link.is_some() {
            continue; // projected reference geometry is fixed
        }
        let hit = match &c.kind {
            cad_engine::sketch::CurveKind::Line { a, b } => {
                let (Some(a), Some(b)) = (pt(*a), pt(*b)) else { continue };
                let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                (seg_dist(p, a, b), Shape::Line { length }, vec![a, b])
            }
            cad_engine::sketch::CurveKind::Circle { c: ci, r } => {
                let Some(cc) = pt(*ci) else { continue };
                let d = (((p[0] - cc[0]).powi(2) + (p[1] - cc[1]).powi(2)).sqrt() - r).abs();
                (d, Shape::Circle { diameter: 2.0 * r }, circle_outline(cc, *r, 0.0, std::f64::consts::TAU))
            }
            cad_engine::sketch::CurveKind::Arc { c: ci, a, b } => {
                let (Some(cc), Some(a), Some(b)) = (pt(*ci), pt(*a), pt(*b)) else { continue };
                let r = ((a[0] - cc[0]).powi(2) + (a[1] - cc[1]).powi(2)).sqrt();
                let a0 = (a[1] - cc[1]).atan2(a[0] - cc[0]);
                let mut a1 = (b[1] - cc[1]).atan2(b[0] - cc[0]);
                if a1 <= a0 {
                    a1 += std::f64::consts::TAU;
                }
                let outline = circle_outline(cc, r, a0, a1);
                let d = outline.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f64::INFINITY, f64::min);
                (d, Shape::Arc { radius: r }, outline)
            }
            _ => continue,
        };
        let (d, shape, outline) = hit;
        if d <= tol && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, CurveHit { id: c.id.clone(), shape, outline }));
        }
    }
    best.map(|(_, h)| h)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_lines_and_circles() {
        let mut s = Session::default();
        s.execute("sketch.create", &json!({"plane": "XY"})).unwrap();
        s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [40, 20]})).unwrap();
        s.execute("sketch.circle.center", &json!({"center": [20, 10], "diameter": 8})).unwrap();
        let bottom = curve_at(&s, [20.0, 0.3], 1.0).unwrap();
        assert!(matches!(bottom.shape, Shape::Line { length } if (length - 40.0).abs() < 1e-6));
        let circle = curve_at(&s, [24.2, 10.0], 1.0).unwrap();
        assert!(matches!(circle.shape, Shape::Circle { diameter } if (diameter - 8.0).abs() < 1e-6));
        assert!(curve_at(&s, [10.0, 10.0], 1.0).is_none());
    }

    fn line_length(s: &Session, p: [f64; 2]) -> f64 {
        match curve_at(s, p, 2.0).unwrap().shape {
            Shape::Line { length } => length,
            other => panic!("not a line: {other:?}"),
        }
    }

    /// The commands the dimension and constraint tools send, with ids found by `curve_at`.
    #[test]
    fn dimensions_and_constraints_drive_the_sketch() {
        let mut s = Session::default();
        s.execute("sketch.create", &json!({"plane": "XY"})).unwrap();
        s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [40, 20]})).unwrap();
        let bottom = curve_at(&s, [20.0, 0.0], 1.0).unwrap();
        s.execute("sketch.dimension", &json!({"entities": [bottom.id], "value": "50 mm", "type": "length"})).unwrap();
        assert!((line_length(&s, [20.0, 0.0]) - 50.0).abs() < 1e-6, "rectangle follows the dimension");

        // a slanted line made horizontal, then perpendicular and equal to another
        s.execute("sketch.line", &json!({"points": [[0, 40], [30, 46]]})).unwrap();
        let slanted = curve_at(&s, [15.0, 43.0], 1.0).unwrap();
        s.execute("sketch.constraint.horizontal_vertical", &json!({"line": slanted.id})).unwrap();
        let state = s.world_state().unwrap();
        let sk = &state.sketch(s.active_sketch.unwrap()).unwrap().sketch;
        let c = sk.curves.iter().find(|c| c.id == slanted.id).unwrap();
        let cad_engine::sketch::CurveKind::Line { a, b } = c.kind else { panic!() };
        assert!((sk.points[a].pos.y - sk.points[b].pos.y).abs() < 1e-6, "line is horizontal");
        drop(state);

        s.execute("sketch.line", &json!({"points": [[60, 0], [70, 25]]})).unwrap();
        let other = curve_at(&s, [65.0, 12.5], 1.0).unwrap();
        let first = curve_at(&s, [15.0, 43.0], 3.0).unwrap();
        s.execute("sketch.constraint.perpendicular", &json!({"a": first.id, "b": other.id})).unwrap();
        s.execute("sketch.constraint.equal", &json!({"a": first.id, "b": other.id})).unwrap();
        let state = s.world_state().unwrap();
        let sk = &state.sketch(s.active_sketch.unwrap()).unwrap().sketch;
        let ends = |id: &str| {
            let c = sk.curves.iter().find(|c| c.id == id).unwrap();
            let cad_engine::sketch::CurveKind::Line { a, b } = c.kind else { panic!() };
            (sk.points[a].pos, sk.points[b].pos)
        };
        let ((a1, b1), (a2, b2)) = (ends(&first.id), ends(&other.id));
        let (d1, d2) = ((b1.x - a1.x, b1.y - a1.y), (b2.x - a2.x, b2.y - a2.y));
        assert!((d1.0 * d2.0 + d1.1 * d2.1).abs() < 1e-6, "perpendicular");
        let (l1, l2) = ((d1.0.hypot(d1.1)), (d2.0.hypot(d2.1)));
        assert!((l1 - l2).abs() < 1e-6, "equal length: {l1} vs {l2}");
    }
}
