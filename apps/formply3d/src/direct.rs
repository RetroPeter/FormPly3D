//! Direct editing on the model, without going through a menu first:
//! - the shapes of the open sketch, each with its centre to drag it by,
//! - the closed regions of the sketches on screen, to extrude with an arrow,
//! - snapping to 0.1 mm, to the grid lines and to the points already drawn,
//! - dimension labels drawn at the geometry.

use cad_engine::Session;
use cad_engine::geom::{Loop2Geom, Region2Geom};
use cad_engine::sketch::CurveKind;
use cad_record::{Region2, Vec2, Vec3};
use cad_view::vec::Vec3Ops;

use crate::style;

/// The colour of a shape's centre point: sunflower yellow.
pub const SUNFLOWER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xBF, 0x1F);

/// A shape of the open sketch: curves joined by shared points (a rectangle's four lines, a
/// circle on its own, a closed line chain).
#[derive(Clone, Debug)]
pub struct Shape {
    /// The curve ids, for `sketch.move`.
    pub curves: Vec<String>,
    /// The middle of the shape's extent (a circle's centre, a rectangle's middle).
    pub center: [f64; 2],
    /// The curves as polylines, for previews.
    pub outline: Vec<Vec<[f64; 2]>>,
    /// The sketch points of its curves (ends, corners, centres), to snap other shapes to.
    pub points: Vec<[f64; 2]>,
    /// Its circles and arcs, to snap onto their rims.
    pub rounds: Vec<Round>,
    /// What it is, for the list of a sketch's shapes.
    pub kind: ShapeKind,
    /// Its sketch's plane (the outline's coordinates are on it).
    pub frame: Frame,
}

/// What a shape is, by its curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeKind {
    Line { length: f64 },
    Circle { diameter: f64 },
    Arc { radius: f64 },
    /// Four lines at right angles: width and height.
    Rectangle { width: f64, height: f64 },
    /// Lines (and arcs) joined: how many curves.
    Chain { curves: usize },
}

/// A circle or an arc: centre, radius, start angle and sweep (radians, counterclockwise; a
/// circle sweeps a full turn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub c: [f64; 2],
    pub r: f64,
    pub a0: f64,
    pub sweep: f64,
}

impl Round {
    fn at(&self, a: f64) -> [f64; 2] {
        [self.c[0] + self.r * a.cos(), self.c[1] + self.r * a.sin()]
    }

    /// Whether the direction `a` (radians) lies on the arc.
    fn spans(&self, a: f64) -> bool {
        let tau = std::f64::consts::TAU;
        self.sweep >= tau - 1e-9 || ((a - self.a0) % tau + tau) % tau <= self.sweep + 1e-9
    }

    /// The point of the rim nearest to `p` (none for the centre itself, or off the arc).
    pub fn nearest(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        let (dx, dy) = (p[0] - self.c[0], p[1] - self.c[1]);
        if dx.hypot(dy) < 1e-12 {
            return None;
        }
        let a = dy.atan2(dx);
        self.spans(a).then(|| self.at(a))
    }

    /// Its top, bottom, left and right points that lie on it.
    pub fn quadrants(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        (0..4).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_2).filter(|a| self.spans(*a)).map(|a| self.at(a))
    }

    /// Where a line from `from` touches it: the tangent points on it (none from inside).
    pub fn tangents_from(&self, from: [f64; 2]) -> Vec<[f64; 2]> {
        let (dx, dy) = (from[0] - self.c[0], from[1] - self.c[1]);
        let d = dx.hypot(dy);
        if d <= self.r + 1e-9 {
            return Vec::new();
        }
        let (base, off) = (dy.atan2(dx), (self.r / d).acos());
        [base + off, base - off].into_iter().filter(|a| self.spans(*a)).map(|a| self.at(a)).collect()
    }
}

fn circle(c: [f64; 2], r: f64, a0: f64, sweep: f64) -> Vec<[f64; 2]> {
    let n = ((sweep.abs() / std::f64::consts::TAU) * 64.0).ceil().max(8.0) as usize;
    (0..=n).map(|i| a0 + sweep * i as f64 / n as f64).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
}

/// The shapes of the open sketch (none outside a sketch).
pub fn shapes(s: &Session) -> Vec<Shape> {
    s.active_sketch.map_or_else(Vec::new, |id| shapes_of(s, id))
}

/// The shapes of sketch `id`.
pub fn shapes_of(s: &Session, id: u64) -> Vec<Shape> {
    let Ok(state) = s.world_state() else { return Vec::new() };
    let Some(solved) = state.sketch(id) else { return Vec::new() };
    let frame = Frame { origin: solved.plane.origin, x: solved.plane.x, y: solved.plane.y };
    let sk = &solved.sketch;
    let pt = |i: usize| sk.points.get(i).map(|q| [q.pos.x, q.pos.y]);
    // each drawn curve: its points and its polyline
    let mut items: Vec<(String, Vec<usize>, Vec<[f64; 2]>, Option<Round>)> = Vec::new();
    let mut kinds: Vec<ShapeKind> = Vec::new();
    // construction circles: a polygon's corners sit on one, and it goes where the polygon goes
    let mut helpers: Vec<(String, [f64; 2], f64)> = Vec::new();
    for c in &sk.curves {
        if c.construction
            && c.link.is_none()
            && let CurveKind::Circle { c: ci, r } = &c.kind
            && let Some(cc) = pt(*ci)
        {
            helpers.push((c.id.clone(), cc, *r));
        }
        if c.link.is_some() || c.construction {
            continue;
        }
        let round = match &c.kind {
            CurveKind::Circle { c: ci, r } => pt(*ci).map(|cc| Round { c: cc, r: *r, a0: 0.0, sweep: std::f64::consts::TAU }),
            CurveKind::Arc { c: ci, a, b } => match (pt(*ci), pt(*a), pt(*b)) {
                (Some(cc), Some(pa), Some(pb)) => {
                    let a0 = (pa[1] - cc[1]).atan2(pa[0] - cc[0]);
                    let sweep = ((pb[1] - cc[1]).atan2(pb[0] - cc[0]) - a0).rem_euclid(std::f64::consts::TAU);
                    Some(Round { c: cc, r: (pa[0] - cc[0]).hypot(pa[1] - cc[1]), a0, sweep: if sweep < 1e-9 { std::f64::consts::TAU } else { sweep } })
                }
                _ => None,
            },
            _ => None,
        };
        let item = match (&c.kind, round) {
            (CurveKind::Line { a, b }, _) => pt(*a).zip(pt(*b)).map(|(pa, pb)| (vec![*a, *b], vec![pa, pb])),
            (CurveKind::Circle { c: ci, .. }, Some(r)) => Some((vec![*ci], circle(r.c, r.r, r.a0, r.sweep))),
            (CurveKind::Arc { c: ci, a, b }, Some(r)) => Some((vec![*ci, *a, *b], circle(r.c, r.r, r.a0, r.sweep))),
            _ => None,
        };
        if let Some((points, line)) = item {
            let kind = match &c.kind {
                CurveKind::Circle { r, .. } => ShapeKind::Circle { diameter: 2.0 * r },
                CurveKind::Arc { .. } => ShapeKind::Arc { radius: round.map_or(0.0, |r| r.r) },
                _ => ShapeKind::Line { length: ((line[1][0] - line[0][0]).powi(2) + (line[1][1] - line[0][1]).powi(2)).sqrt() },
            };
            items.push((c.id.clone(), points, line, round));
            kinds.push(kind);
        }
    }
    // join curves that share a point (union-find over the items)
    let mut parent: Vec<usize> = (0..items.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            if items[i].1.iter().any(|p| items[j].1.contains(p)) {
                let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Shape> = std::collections::BTreeMap::new();
    for (i, (id, pts, line, round)) in items.iter().enumerate() {
        let r = root(&mut parent, i);
        let g = groups.entry(r).or_insert_with(|| Shape { curves: Vec::new(), center: [0.0, 0.0], outline: Vec::new(), points: Vec::new(), rounds: Vec::new(), kind: kinds[i], frame });
        g.curves.push(id.clone());
        g.rounds.extend(*round);
        g.outline.push(line.clone());
        for q in pts.iter().filter_map(|&k| pt(k)) {
            if !g.points.contains(&q) {
                g.points.push(q);
            }
        }
    }
    groups
        .into_values()
        .map(|mut g| {
            let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
            for p in g.outline.iter().flatten() {
                lo = [lo[0].min(p[0]), lo[1].min(p[1])];
                hi = [hi[0].max(p[0]), hi[1].max(p[1])];
            }
            g.center = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            g.kind = group_kind(&g, lo, hi);
            // the construction circle all its corners lie on is part of it
            for (id, c, r) in &helpers {
                let tol = 1e-6 * (1.0 + r);
                if g.points.len() >= 3 && g.points.iter().all(|p| ((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs() < tol) {
                    g.curves.push(id.clone());
                }
            }
            g
        })
        .collect()
}

/// What a group of curves is: one curve keeps its own kind; four lines that run along the
/// sides of their box are a rectangle; anything else is a polyline.
fn group_kind(g: &Shape, lo: [f64; 2], hi: [f64; 2]) -> ShapeKind {
    if g.curves.len() == 1 {
        return g.kind;
    }
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let tol = 1e-6 * (1.0 + w.abs() + h.abs());
    let along_side = |l: &Vec<[f64; 2]>| {
        l.len() == 2 && (((l[0][0] - l[1][0]).abs() < tol && ((l[0][0] - lo[0]).abs() < tol || (l[0][0] - hi[0]).abs() < tol)) || ((l[0][1] - l[1][1]).abs() < tol && ((l[0][1] - lo[1]).abs() < tol || (l[0][1] - hi[1]).abs() < tol)))
    };
    if g.curves.len() == 4 && g.outline.iter().all(along_side) {
        return ShapeKind::Rectangle { width: w, height: h };
    }
    ShapeKind::Chain { curves: g.curves.len() }
}

/// The points to snap to: those of the given shapes, their centres, the quadrant points of their
/// circles and arcs, and the sketch origin.
pub fn snap_points<'a>(shapes: impl IntoIterator<Item = &'a Shape>) -> Vec<[f64; 2]> {
    let mut pts = vec![[0.0, 0.0]];
    for sh in shapes {
        pts.extend(sh.points.iter().copied());
        pts.push(sh.center);
        for r in &sh.rounds {
            pts.extend(r.quadrants());
        }
    }
    pts
}

/// Something worked out once per design revision (and open sketch).
pub type Cached<T> = Option<((u64, Option<u64>), std::rc::Rc<Vec<T>>)>;

/// A plane in space with its own 2D coordinates (a sketch plane).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}

impl Frame {
    pub fn at(&self, q: [f64; 2]) -> Vec3 {
        self.origin + self.x * q[0] + self.y * q[1]
    }

    pub fn normal(&self) -> Vec3 {
        self.x.cross(self.y)
    }

    /// Where a ray meets the plane: the plane coordinates and the ray parameter.
    pub fn hit(&self, o: Vec3, d: Vec3) -> Option<([f64; 2], f64)> {
        let n = self.normal();
        let denom = d.dot(n);
        if denom.abs() < 1e-12 {
            return None;
        }
        let t = (self.origin - o).dot(n) / denom;
        if t <= 0.0 {
            return None;
        }
        let rel = o + d * t - self.origin;
        Some(([rel.dot(self.x), rel.dot(self.y)], t))
    }
}

/// A closed region of a sketch on screen, to extrude.
#[derive(Clone, Debug)]
pub struct Region {
    pub sketch: u64,
    pub frame: Frame,
    /// The outer loop, then the holes, as polylines in sketch coordinates.
    pub loops: Vec<Vec<[f64; 2]>>,
    pub centroid: [f64; 2],
    region: Region2,
}

impl Region {
    pub fn contains(&self, p: [f64; 2]) -> bool {
        self.region.contains(Vec2::new(p[0], p[1]))
    }

    /// A point inside the region (for the kernel's profile pick).
    pub fn inside(&self) -> [f64; 2] {
        if self.contains(self.centroid) {
            return self.centroid;
        }
        let p = self.region.interior_point();
        [p.x, p.y]
    }
}

/// The closed regions of every sketch on screen.
pub fn regions(s: &Session) -> Vec<Region> {
    let Ok(state) = s.world_state() else { return Vec::new() };
    let doc = s.design();
    let mut out = Vec::new();
    for f in &doc.features {
        if f.suppressed || !cad_engine::view::sketch_shown(s, f.id) {
            continue;
        }
        let Some(solved) = state.sketch(f.id) else { continue };
        let frame = Frame { origin: solved.plane.origin, x: solved.plane.x, y: solved.plane.y };
        for p in &solved.profiles {
            let loops = p.region.loops().map(|l| l.polyline(0.05).iter().map(|v| [v.x, v.y]).collect()).collect();
            out.push(Region { sketch: f.id, frame, loops, centroid: [p.centroid.x, p.centroid.y], region: p.region.clone() });
        }
    }
    out
}

/// The smallest region under a ray (the innermost of nested ones) and the ray parameter.
pub fn region_at(regions: &[Region], o: Vec3, d: Vec3) -> Option<(usize, [f64; 2], f64)> {
    let mut best: Option<(usize, [f64; 2], f64, f64)> = None;
    for (i, r) in regions.iter().enumerate() {
        let Some((p, t)) = r.frame.hit(o, d) else { continue };
        if !r.contains(p) {
            continue;
        }
        let area = r.region.area().abs();
        // nearer first; on the same plane the smaller region
        let better = best.as_ref().is_none_or(|(_, _, bt, ba)| t < *bt - 1e-6 || ((t - *bt).abs() <= 1e-6 && area < *ba));
        if better {
            best = Some((i, p, t, area));
        }
    }
    best.map(|(i, p, t, _)| (i, p, t))
}

/// Where along the line `base + n·t` the ray `o + d·s` passes closest: the `t` of that point.
/// Exact in parallel and in perspective views. None when the two are (nearly) parallel, i.e.
/// the line points at the eye.
pub fn closest_on_line(base: Vec3, n: Vec3, o: Vec3, d: Vec3) -> Option<f64> {
    let w0 = base - o;
    let (a, b, c) = (n.dot(n), n.dot(d), d.dot(d));
    let (dd, e) = (n.dot(w0), d.dot(w0));
    let denom = a * c - b * b;
    if denom.abs() <= 1e-9 * a * c {
        return None;
    }
    Some((b * e - c * dd) / denom)
}

/// Rounds `v` to a whole `step` (as it is for no step).
pub fn round_to(v: f64, step: f64) -> f64 {
    if step > 0.0 { (v / step).round() * step } else { v }
}

/// What a point snapped to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snapped {
    /// Nothing: it is where it was put.
    Free,
    /// The raster.
    Grid,
    Point,
    /// The rim of a circle or an arc.
    Rim,
}

impl Snapped {
    /// Caught by something drawn: then sizes follow exactly from it, unrounded.
    pub fn caught(self) -> bool {
        matches!(self, Snapped::Point | Snapped::Rim)
    }
}

/// What a sketch point is caught by.
#[derive(Clone, Debug, Default)]
pub struct Catches {
    pub points: Vec<[f64; 2]>,
    pub rounds: Vec<Round>,
}

/// The points of the other sketches shown (ends, centres, quadrants), laid flat onto `frame`:
/// a new sketch snaps to them but is not tied to them.
pub fn other_sketch_points(s: &Session, frame: &Frame) -> Vec<[f64; 2]> {
    let (n, x, y) = (frame.normal(), frame.x, frame.y);
    let flat = |w: Vec3| {
        let rel = w - frame.origin;
        let rel = rel - n * (rel.dot(n) / n.dot(n));
        [rel.dot(x) / x.dot(x), rel.dot(y) / y.dot(y)]
    };
    s.design()
        .features
        .iter()
        .filter(|f| !f.suppressed && Some(f.id) != s.active_sketch && cad_engine::view::sketch_shown(s, f.id))
        .flat_map(|f| {
            let shapes = shapes_of(s, f.id);
            let (other, mut pts) = (shapes.first().map(|sh| sh.frame), snap_points(&shapes));
            pts.remove(0); // its origin is no point of its own
            other.map(|o| pts.into_iter().map(|q| flat(o.at(q))).collect::<Vec<_>>()).unwrap_or_default()
        })
        .collect()
}

/// Snaps a sketch point: to a point within `pull` mm, else onto a rim within `pull`, else each
/// coordinate to the raster `step` (0: not at all).
pub fn snap(p: [f64; 2], step: f64, pull: f64, catches: &Catches) -> ([f64; 2], Snapped) {
    let d = |q: &[f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
    let nearest = |it: &mut dyn Iterator<Item = [f64; 2]>| it.map(|q| (d(&q), q)).filter(|(dd, _)| *dd <= pull).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, q)| q);
    if let Some(q) = nearest(&mut catches.points.iter().copied()) {
        return (q, Snapped::Point);
    }
    if let Some(q) = nearest(&mut catches.rounds.iter().filter_map(|r| r.nearest(p))) {
        return (q, Snapped::Rim);
    }
    if step > 0.0 {
        return ([round_to(p[0], step), round_to(p[1], step)], Snapped::Grid);
    }
    (p, Snapped::Free)
}

/// The dimension already on `curve` for a size of `kind` (radius, diameter or length): its
/// parameter and the factor from that size to the dimension's own (a radius for a diameter: ½).
/// A size is changed there; a second dimension on the curve would over-constrain the sketch.
pub fn size_dimension(s: &Session, curve: &str, kind: &str) -> Option<(String, f64)> {
    use cad_engine::sketch::ConstraintKind as K;
    let state = s.world_state().ok()?;
    let sk = &state.sketch(s.active_sketch?)?.sketch;
    let i = sk.curves.iter().position(|c| c.id == curve)?;
    sk.constraints.iter().filter(|c| !c.driven).find_map(|c| {
        let factor = match (&c.kind, kind) {
            (K::Radius { c, .. }, "radius") | (K::Diameter { c, .. }, "diameter") | (K::Length { l: c, .. }, "length") if *c == i => 1.0,
            (K::Radius { c, .. }, "diameter") if *c == i => 0.5,
            (K::Diameter { c, .. }, "radius") if *c == i => 2.0,
            _ => return None,
        };
        Some((c.param.clone()?, factor))
    })
}

// ---------------------------------------------------------------- painting

/// A dimension label: a small white pill with the text, centred on `at`, or just above or below
/// when a label drawn earlier in this frame is already there (a corner's size and the pointer's
/// position, say). Returns where it was drawn.
pub fn label(painter: &egui::Painter, at: egui::Pos2, text: &str, strong: bool) -> egui::Rect {
    let color = if strong { style::pal().accent } else { style::pal().text };
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(12.0), color);
    let r = free_spot(painter.ctx(), egui::Rect::from_center_size(at, galley.size() + egui::vec2(12.0, 6.0)));
    painter.rect_filled(r, 7.0, style::pal().panel);
    painter.rect_stroke(r, 7.0, egui::Stroke::new(1.0, if strong { style::pal().accent } else { style::pal().line }), egui::StrokeKind::Inside);
    painter.galley(r.min + egui::vec2(6.0, 3.0), galley, color);
    r
}

/// `r`, or the nearest place above or below it that no label drawn this frame covers; taken.
fn free_spot(ctx: &egui::Context, r: egui::Rect) -> egui::Rect {
    let frame = ctx.cumulative_pass_nr();
    let id = egui::Id::unique("formply-label-boxes");
    let mut taken: (u64, Vec<egui::Rect>) = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if taken.0 != frame {
        taken = (frame, Vec::new());
    }
    let step = r.height() + 2.0;
    let free = |c: &egui::Rect| !taken.1.iter().any(|t| t.expand(1.0).intersects(*c));
    let spot = [0.0, -1.0, 1.0, -2.0, 2.0].iter().map(|k| r.translate(egui::vec2(0.0, k * step))).find(free).unwrap_or(r);
    taken.1.push(spot);
    ctx.data_mut(|d| d.insert_temp(id, taken));
    spot
}

/// A label beside the edge a→b, on the side away from `inner`.
pub fn edge_label(painter: &egui::Painter, a: egui::Pos2, b: egui::Pos2, inner: egui::Pos2, text: &str) -> egui::Rect {
    edge_label_styled(painter, a, b, inner, text, true)
}

/// As [`edge_label`], quiet (`strong` false) for sizes shown all the time.
pub fn edge_label_styled(painter: &egui::Painter, a: egui::Pos2, b: egui::Pos2, inner: egui::Pos2, text: &str, strong: bool) -> egui::Rect {
    label(painter, edge_label_at(a, b, inner), text, strong)
}

/// Where [`edge_label`] puts its label: beside the middle of a→b, away from `inner`.
pub fn edge_label_at(a: egui::Pos2, b: egui::Pos2, inner: egui::Pos2) -> egui::Pos2 {
    let mid = a + (b - a) * 0.5;
    let dir = (b - a).normalized();
    let mut n = egui::vec2(-dir.y, dir.x);
    if n.dot(mid - inner) < 0.0 {
        n = -n;
    }
    if !n.x.is_finite() {
        n = egui::vec2(0.0, -1.0);
    }
    mid + n * 16.0
}

/// The box [`label`] would draw, without drawing it.
pub fn label_rect(ctx: &egui::Context, at: egui::Pos2, text: &str) -> egui::Rect {
    let size = ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), egui::FontId::proportional(12.0), style::pal().text).size());
    egui::Rect::from_center_size(at, size + egui::vec2(12.0, 6.0))
}

/// The shape's centre: a small sunflower-yellow dot (larger when it can be grabbed).
pub fn center_dot(painter: &egui::Painter, at: egui::Pos2, hot: bool) {
    let r = if hot { 6.0 } else { 4.0 };
    painter.circle_filled(at, r + 1.5, egui::Color32::WHITE);
    painter.circle_filled(at, r, SUNFLOWER);
}

/// Marks what a point snapped to: a ring on a point, a diamond on a rim, a small square on the
/// grid.
pub fn snap_mark(painter: &egui::Painter, at: egui::Pos2, snapped: Snapped) {
    let stroke = egui::Stroke::new(2.0, style::pal().ok);
    match snapped {
        Snapped::Point => {
            painter.circle_stroke(at, 7.0, stroke);
        }
        Snapped::Rim => {
            let v = |x: f32, y: f32| at + egui::vec2(x, y);
            painter.add(egui::Shape::closed_line(vec![v(0.0, -7.0), v(7.0, 0.0), v(0.0, 7.0), v(-7.0, 0.0)], stroke));
        }
        Snapped::Grid => {
            painter.rect_stroke(egui::Rect::from_center_size(at, egui::vec2(8.0, 8.0)), 1.0, egui::Stroke::new(1.5, style::pal().ok), egui::StrokeKind::Middle);
        }
        Snapped::Free => {}
    }
}

/// An arrow from `from` to `to` with a round handle at its tip.
pub fn arrow(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, hot: bool) {
    let stroke = egui::Stroke::new(if hot { 3.5 } else { 2.5 }, style::pal().accent);
    painter.line_segment([from, to], stroke);
    let dir = (to - from).normalized();
    if dir.x.is_finite() {
        let n = egui::vec2(-dir.y, dir.x);
        let back = to - dir * 12.0;
        painter.add(egui::Shape::convex_polygon(vec![to, back + n * 6.0, back - n * 6.0], style::pal().accent, egui::Stroke::NONE));
    }
    painter.circle_filled(to + dir * 8.0, if hot { 9.0 } else { 7.0 }, style::pal().accent);
    painter.circle_filled(to + dir * 8.0, 3.0, egui::Color32::WHITE);
}

/// Fills a simple polygon on screen (any shape, also concave), by ear clipping.
pub fn fill_polygon(painter: &egui::Painter, pts: &[egui::Pos2], color: egui::Color32) {
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    // drop a closing point equal to the first
    if pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) < 0.01 {
        idx.pop();
    }
    if idx.len() < 3 {
        return;
    }
    let area: f32 = idx.iter().enumerate().map(|(k, &i)| {
        let j = idx[(k + 1) % idx.len()];
        pts[i].x * pts[j].y - pts[j].x * pts[i].y
    }).sum();
    if area < 0.0 {
        idx.reverse();
    }
    let cross = |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut mesh = egui::Mesh::default();
    for p in pts {
        mesh.colored_vertex(*p, color);
    }
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = idx.len();
        let mut clipped = false;
        for k in 0..n {
            let (ia, ib, ic) = (idx[(k + n - 1) % n], idx[k], idx[(k + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 0.0 {
                continue; // reflex corner
            }
            let inside = idx.iter().any(|&m| {
                m != ia && m != ib && m != ic && {
                    let p = pts[m];
                    cross(a, b, p) > 0.0 && cross(b, c, p) > 0.0 && cross(c, a, p) > 0.0
                }
            });
            if inside {
                continue;
            }
            mesh.add_triangle(ia as u32, ib as u32, ic as u32);
            idx.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            break; // degenerate polygon: what is left stays unfilled
        }
    }
    if idx.len() == 3 {
        mesh.add_triangle(idx[0] as u32, idx[1] as u32, idx[2] as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn snapping_prefers_points_then_rims_then_the_raster() {
        let ring = Round { c: [0.0, 0.0], r: 10.0, a0: 0.0, sweep: std::f64::consts::TAU };
        let c = Catches { points: vec![[10.0, 10.0]], rounds: vec![ring] };
        assert_eq!(snap([10.3, 9.8], 0.5, 1.0, &c), ([10.0, 10.0], Snapped::Point));
        let (q, how) = snap([0.0, 10.4], 0.5, 1.0, &c);
        assert_eq!(how, Snapped::Rim);
        assert!(q[0].abs() < 1e-9 && (q[1] - 10.0).abs() < 1e-9);
        assert_eq!(snap([20.3, 7.26], 0.5, 1.0, &c), ([20.5, 7.5], Snapped::Grid));
        assert_eq!(snap([20.3, 7.26], 0.1, 1.0, &c).1, Snapped::Grid);
        // the raster off: the point stays exactly where it was put
        assert_eq!(snap([21.2637, -7.2411], 0.0, 1.0, &c), ([21.2637, -7.2411], Snapped::Free));
    }

    #[test]
    fn arcs_catch_only_along_themselves() {
        // the upper half of a circle of radius 5
        let arc = Round { c: [0.0, 0.0], r: 5.0, a0: 0.0, sweep: std::f64::consts::PI };
        assert!(arc.nearest([0.0, 6.0]).is_some());
        assert!(arc.nearest([0.0, -6.0]).is_none());
        assert_eq!(arc.quadrants().count(), 3);
        // tangents from (10, 0) touch the full circle twice, the upper half once
        let full = Round { sweep: std::f64::consts::TAU, ..arc };
        assert_eq!(full.tangents_from([10.0, 0.0]).len(), 2);
        let t = arc.tangents_from([10.0, 0.0]);
        assert_eq!(t.len(), 1);
        // the line to a tangent point is square to the radius there
        let (p, from) = (t[0], [10.0, 0.0]);
        assert!((p[0] * (from[0] - p[0]) + p[1] * (from[1] - p[1])).abs() < 1e-9);
    }

    #[test]
    fn a_size_set_twice_changes_its_dimension() {
        let mut s = Session::default();
        let run = |s: &mut Session, c: &str, p: serde_json::Value| s.execute(c, &p).unwrap();
        run(&mut s, "sketch.create", serde_json::json!({"plane": "XY"}));
        run(&mut s, "sketch.rectangle.two_point", serde_json::json!({"p0": [-30, -20], "p1": [30, 20]}));
        run(&mut s, "sketch.arc.three_point", serde_json::json!({"start": [-30, 20], "end": [-30, -20], "through": [-70, 0]}));
        assert!(size_dimension(&s, "a1", "radius").is_none());
        run(&mut s, "sketch.dimension", serde_json::json!({"entities": ["a1"], "value": "33 mm", "type": "radius"}));
        let (param, factor) = size_dimension(&s, "a1", "radius").unwrap();
        assert_eq!(factor, 1.0);
        assert_eq!(size_dimension(&s, "a1", "diameter").unwrap().1, 0.5);
        // a second dimension would over-constrain the sketch; changing the first does not
        assert!(s.execute("sketch.dimension", &serde_json::json!({"entities": ["a1"], "value": "30 mm", "type": "radius"})).is_err());
        run(&mut s, "parameters.change", serde_json::json!({"name": param, "expression": "30 mm"}));
    }

    #[test]
    fn shapes_have_their_centres() {
        let mut s = Session::default();
        s.execute("sketch.create", &serde_json::json!({"plane": "XY"})).unwrap();
        s.execute("sketch.rectangle.two_point", &serde_json::json!({"p0": [0, 0], "p1": [40, 30]})).unwrap();
        s.execute("sketch.circle.center", &serde_json::json!({"center": [100, 0], "diameter": 20})).unwrap();
        let mut sh = shapes(&s);
        sh.sort_by(|a, b| a.center[0].total_cmp(&b.center[0]));
        assert_eq!(sh.len(), 2);
        assert_eq!(sh[0].curves.len(), 4);
        assert!((sh[0].center[0] - 20.0).abs() < 1e-9 && (sh[0].center[1] - 15.0).abs() < 1e-9);
        assert_eq!(sh[1].curves.len(), 1);
        assert!((sh[1].center[0] - 100.0).abs() < 1e-6 && sh[1].center[1].abs() < 1e-6);
        s.execute("sketch.finish", &serde_json::json!({})).unwrap();
        let rs = regions(&s);
        assert_eq!(rs.len(), 2);
        let o = Vec3::new(20.0, 15.0, 50.0);
        let d = Vec3::new(0.0, 0.0, -1.0);
        let (i, p, _) = region_at(&rs, o, d).unwrap();
        assert!(rs[i].contains(p) && (p[0] - 20.0).abs() < 1e-9);
        assert!(region_at(&rs, Vec3::new(70.0, 15.0, 50.0), d).is_none());
    }

    #[test]
    fn the_arrow_follows_the_pointer_ray() {
        // a vertical arrow from the origin, looked at from the side (along -y)
        let (base, n) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
        let t = closest_on_line(base, n, Vec3::new(3.0, 100.0, 12.5), Vec3::new(0.0, -1.0, 0.0)).unwrap();
        assert!((t - 12.5).abs() < 1e-9);
        // in perspective: a slanted ray through (0, 0, 7)
        let t = closest_on_line(base, n, Vec3::new(0.0, 50.0, 57.0), Vec3::new(0.0, -1.0, -1.0)).unwrap();
        assert!((t - 7.0).abs() < 1e-9);
        // looking straight down the arrow: no answer
        assert!(closest_on_line(base, n, Vec3::new(0.0, 0.0, 50.0), Vec3::new(0.0, 0.0, -1.0)).is_none());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod shape_tests {
    use super::*;
    use serde_json::json;

    /// A closed sketch lists its shapes by kind and size, and one of them can be deleted from
    /// the history without opening the sketch.
    #[test]
    fn a_closed_sketch_lists_and_deletes_its_shapes() {
        let mut s = Session::default();
        s.execute("sketch.create", &json!({ "plane": "XY" })).unwrap();
        s.execute("sketch.rectangle.two_point", &json!({ "p0": [0.0, 0.0], "p1": [40.0, 20.0] })).unwrap();
        s.execute("sketch.circle.center", &json!({ "center": [80.0, 0.0], "diameter": 10.0 })).unwrap();
        s.execute("sketch.line", &json!({ "points": [[0.0, 50.0], [30.0, 50.0]], "closed": false })).unwrap();
        let id = s.active_sketch.unwrap();
        s.execute("sketch.finish", &json!({})).unwrap();
        let shapes = shapes_of(&s, id);
        let kinds: Vec<ShapeKind> = shapes.iter().map(|g| g.kind).collect();
        assert!(kinds.contains(&ShapeKind::Rectangle { width: 40.0, height: 20.0 }), "{kinds:?}");
        assert!(kinds.contains(&ShapeKind::Circle { diameter: 10.0 }), "{kinds:?}");
        assert!(kinds.iter().any(|k| matches!(k, ShapeKind::Line { length } if (length - 30.0).abs() < 1e-9)), "{kinds:?}");
        let circle = shapes.iter().find(|g| matches!(g.kind, ShapeKind::Circle { .. })).unwrap();
        let undo_before = s.undo.len();
        let steps = crate::app::delete_shape_commands(id, &circle.curves);
        let done = s.scratch().compute_commands(&steps, None).unwrap();
        s.accept_commands(done).unwrap();
        assert!(s.active_sketch.is_none());
        assert_eq!(shapes_of(&s, id).len(), 2);
        // one step back brings the circle back
        assert_eq!(s.undo.len(), undo_before + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(shapes_of(&s, id).len(), 3);
    }
}

