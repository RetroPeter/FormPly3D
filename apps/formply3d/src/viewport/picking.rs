//! Picking in the 3D view and drawing over the model: what is under the pointer, what is in
//! sight, highlights, sizes. Worked-out answers are kept per view ([`ViewKey`]).

use super::*;

/// The model and the view of it: camera and where on screen. What is worked out from both
/// is cached under it.
pub(super) type ViewKey = [u64; 14];

/// A face's visible part on screen, as triangles.
pub(super) type FaceTint = std::rc::Rc<Vec<[egui::Pos2; 3]>>;

/// The visible pieces of the origin's axes: ends in space, and which axis.
pub(super) type AxisPieces = std::rc::Rc<Vec<(cad_record::Vec3, cad_record::Vec3, usize)>>;

/// The last few answers to a question, by key: asked every frame, worked out only when the
/// view or the model changed.
pub(super) struct Recent<K, V>(std::cell::RefCell<Vec<(K, V)>>);

impl<K: PartialEq, V: Clone> Recent<K, V> {
    const KEEP: usize = 8;

    fn get(&self, key: &K) -> Option<V> {
        self.0.borrow().iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    fn put(&self, key: K, value: V) {
        let mut c = self.0.borrow_mut();
        if c.len() >= Self::KEEP {
            c.remove(0);
        }
        c.push((key, value));
    }

    fn get_or(&self, key: K, make: impl FnOnce() -> V) -> V {
        self.get(&key).unwrap_or_else(|| {
            let v = make();
            self.put(key, v.clone());
            v
        })
    }
}

impl<K, V> Default for Recent<K, V> {
    fn default() -> Self {
        Recent(std::cell::RefCell::default())
    }
}

/// One search tree per displayed mesh (picking a model with threads stays quick).
pub(super) type PickTree = std::rc::Rc<Vec<cad_engine::geom::MeshIndex>>;

/// Whether a section cuts `p` away (it is neither drawn nor picked there).
fn cut_away(scene: &Scene, p: cad_record::Vec3) -> bool {
    scene.clip.iter().any(|(n, d)| n.dot(p) > *d)
}

impl View {
    pub fn project(&self, p: cad_record::Vec3) -> Option<egui::Pos2> {
        let scene = self.scene.as_ref()?;
        let (w, h) = (f64::from(self.rect.width()), f64::from(self.rect.height()));
        let (x, y, _) = self.cam.to_screen(p, w, h, scene.radius.max(1.0))?;
        Some(self.rect.min + egui::vec2(x as f32, y as f32))
    }

    /// The body edge nearest to `pos` on screen (within 9 points), with a world point on it.
    pub fn edge_at(&self, pos: egui::Pos2) -> Option<EdgePick> {
        let scene = self.scene.as_ref()?;
        let mut best: Option<(f32, EdgePick)> = None;
        for (i, line) in scene.lines.iter().enumerate() {
            if line.color != cad_engine::view::colors::EDGE {
                continue;
            }
            for seg in line.points.windows(2) {
                let (Some(a), Some(b)) = (self.project(seg[0]), self.project(seg[1])) else { continue };
                let ab = b - a;
                let t = if ab.length_sq() > 0.0 { ((pos - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                let d = (a + ab * t).distance(pos);
                if d < 9.0 && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                    let t = f64::from(t);
                    let p = seg[0] + (seg[1] - seg[0]) * t;
                    // an edge behind a face does not count: the tap means the face
                    if !cut_away(scene, p) && !self.hidden(scene, p) {
                        best = Some((d, EdgePick { point: [p.x, p.y, p.z], line: i }));
                    }
                }
            }
        }
        best.map(|(_, e)| e)
    }

    /// The body corner nearest to `pos` on screen (within 12 points): an end of an edge in sight.
    pub fn corner_at(&self, pos: egui::Pos2) -> Option<[f64; 3]> {
        let scene = self.scene.as_ref()?;
        let ends = scene.lines.iter().filter(|l| l.color == cad_engine::view::colors::EDGE).flat_map(|l| l.points.first().into_iter().chain(l.points.last()));
        ends.filter_map(|&p| Some((self.project(p)?.distance(pos), p)))
            .filter(|(d, p)| *d < 12.0 && !cut_away(scene, *p) && !self.hidden(scene, *p))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| [p.x, p.y, p.z])
    }

    /// How far the model's edges reach along the line through `origin` in direction `dir` (unit),
    /// before and after `origin`.
    pub fn reach_along(&self, origin: cad_record::Vec3, dir: cad_record::Vec3) -> Option<(f64, f64)> {
        use cad_view::vec::Vec3Ops;
        let scene = self.scene.as_ref()?;
        let t = scene.lines.iter().filter(|l| l.color == cad_engine::view::colors::EDGE).flat_map(|l| l.points.iter()).map(|&p| (p - origin).dot(dir));
        t.fold(None, |r: Option<(f64, f64)>, t| Some(r.map_or((t, t), |(lo, hi)| (lo.min(t), hi.max(t)))))
    }

    /// Whether a picked edge runs straight (else it is round or curved).
    pub fn edge_is_straight(&self, pick: &EdgePick) -> bool {
        use cad_view::vec::Vec3Ops;
        let Some(pts) = self.scene.as_ref().and_then(|s| s.lines.get(pick.line)).map(|l| &l.points) else { return false };
        let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else { return false };
        let ab = b - a;
        let len = ab.dot(ab).sqrt();
        len > 1e-9 && pts.iter().all(|&p| ab.cross(p - a).dot(ab.cross(p - a)).sqrt() / len < 1e-4 * len.max(1.0))
    }

    /// The nearest body face under `pos`: a ray through the pixel against the displayed triangles.
    pub fn face_at(&self, pos: egui::Pos2) -> Option<FacePick> {
        let scene = self.scene.as_ref()?;
        if !self.rect.contains(pos) {
            return None;
        }
        let (o, d) = self.ray(pos);
        let (dist, mesh, tri) = self.first_hit(scene, o, d)?;
        let p = o + d * dist;
        let m = &scene.meshes.get(mesh)?.mesh;
        let n = m.triangles.get(tri).and_then(|t| m.tri(t)).and_then(|[a, b, c]| (b - a).cross(c - a).normalized()).unwrap_or(vec3(0.0, 0.0, 1.0));
        let n = if n.dot(d) > 0.0 { n * -1.0 } else { n };
        let face = m.tri_face.get(tri).copied().unwrap_or(u32::MAX);
        Some(FacePick { point: [p.x, p.y, p.z], normal: [n.x, n.y, n.z], mesh, face })
    }

    /// The nearest displayed triangle along the ray `o + t·d`, past what a section cuts away:
    /// its distance `t`, mesh and triangle.
    fn first_hit(&self, scene: &Scene, o: cad_record::Vec3, d: cad_record::Vec3) -> Option<(f64, usize, usize)> {
        let tree = self.pick_tree(scene);
        scene
            .meshes
            .iter()
            .zip(tree.iter())
            .enumerate()
            .filter_map(|(i, (m, index))| index.raycast_where(&m.mesh, o, d, |p| !cut_away(scene, p)).map(|(t, tri)| (t, i, tri)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The search trees of the displayed meshes, built on first use.
    fn pick_tree(&self, scene: &Scene) -> PickTree {
        self.bvh
            .borrow_mut()
            .get_or_insert_with(|| {
                let start = std::time::Instant::now();
                let tree = std::rc::Rc::new(scene.meshes.iter().map(|m| cad_engine::geom::MeshIndex::triangles_only(&m.mesh)).collect());
                slow("Suchbaum für Klicks gebaut", start);
                tree
            })
            .clone()
    }

    /// Whether a face of the model lies in front of the point `p`, nearer by more than `slack`
    /// (mm) along the sight line; None where `p` is not on screen.
    fn covered(&self, scene: &Scene, p: cad_record::Vec3, slack: f64) -> Option<bool> {
        let (o, d) = self.ray(self.project(p)?);
        Some(self.first_hit(scene, o, d).is_some_and(|(dist, ..)| (p - o).dot(d) - dist > slack))
    }

    /// Is the point `p` (on an edge) covered by a face in front of it?
    fn hidden(&self, scene: &Scene, p: cad_record::Vec3) -> bool {
        // see-through looks show every edge, so every edge can be tapped; the faces beside an
        // edge meet it: only something clearly nearer hides it
        self.style == Look::Shaded && self.covered(scene, p, scene.radius.max(1.0) * 0.01) == Some(true)
    }

    /// Is the face flat? Only flat faces can be pulled or pushed.
    pub fn face_is_planar(&self, pick: &FacePick) -> bool {
        let tris = self.face_triangles(pick);
        let normal = |t: &[cad_record::Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).normalized();
        let mut normals = tris.iter().filter_map(normal);
        let Some(first) = normals.next() else { return false };
        normals.all(|n| n.dot(first) > 0.9999)
    }

    /// The triangles of one face of the model, in space.
    pub fn face_triangles(&self, pick: &FacePick) -> Vec<[cad_record::Vec3; 3]> {
        let Some(m) = self.scene.as_ref().and_then(|s| s.meshes.get(pick.mesh)) else { return Vec::new() };
        let mesh = &m.mesh;
        mesh.triangles
            .iter()
            .enumerate()
            .filter(|(ti, _)| mesh.tri_face.get(*ti).copied() == Some(pick.face))
            .filter_map(|(_, t)| Some([*mesh.positions.get(t[0] as usize)?, *mesh.positions.get(t[1] as usize)?, *mesh.positions.get(t[2] as usize)?]))
            .collect()
    }

    /// Fills the visible part of one face over the model. Triangles are split on screen until
    /// small, and each piece is kept only where a ray hits this face first, so nothing in front
    /// of the face gets tinted. Cached per face and view.
    pub fn draw_face(&self, painter: &egui::Painter, pick: &FacePick, color: egui::Color32) {
        // a picture of the view shows the model only, no highlights
        if self.bare {
            return;
        }
        let key = (pick.mesh, pick.face, self.view_key());
        let tris = match self.face_cache.get(&key) {
            Some(t) => t,
            // turning the view: no highlight until it stands still (it would be worked out anew
            // for every frame)
            None if self.moving => return,
            None => {
                let start = std::time::Instant::now();
                let t = self.visible_face_triangles(pick);
                slow("Fläche hervorgehoben", start);
                self.face_cache.put(key, t.clone());
                t
            }
        };
        let mut shape = egui::Mesh::default();
        for t in tris.iter() {
            let base = shape.vertices.len() as u32;
            for p in t {
                shape.colored_vertex(*p, color);
            }
            shape.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(shape));
    }

    /// Is the point in sight, i.e. on screen and not behind a face of the model (a little slack
    /// for points lying on a face)?
    fn sees(&self, p: cad_record::Vec3) -> bool {
        match &self.scene {
            Some(scene) => self.covered(scene, p, 0.05) == Some(false),
            None => self.project(p).is_some(),
        }
    }

    /// For each point in space: is it in sight, i.e. not behind a face of the model? Cached per
    /// set of points and view, so asking every frame costs nothing while nothing moves.
    pub fn in_sight(&self, points: &[cad_record::Vec3]) -> std::rc::Rc<Vec<bool>> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for p in points {
            for v in [p.x, p.y, p.z] {
                h = (h ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
            }
        }
        self.sight_cache.get_or((h, self.view_key()), || std::rc::Rc::new(points.iter().map(|p| self.sees(*p)).collect()))
    }

    pub(super) fn view_key(&self) -> ViewKey {
        let (c, t, r) = (&self.cam, self.cam.target, self.rect);
        let f = |v: f32| u64::from(v.to_bits());
        [self.key, c.yaw.to_bits(), c.pitch.to_bits(), c.roll.to_bits(), c.distance.to_bits(), c.fov.to_bits(), t.x.to_bits(), t.y.to_bits(), t.z.to_bits(), c.up as u64, f(r.min.x), f(r.min.y), f(r.width()), f(r.height())]
    }

    fn visible_face_triangles(&self, pick: &FacePick) -> FaceTint {
        let mut out = Vec::new();
        let Some(m) = self.scene.as_ref().and_then(|s| s.meshes.get(pick.mesh)) else { return std::rc::Rc::new(out) };
        let mesh = &m.mesh;
        // A face lying exactly on this one (two bodies over each other, a plane on a face) wins
        // or loses the ray at random: count it as this face, else the tint comes out speckled.
        let tol = self.scene.as_ref().map_or(1e-4, |s| (s.radius * 1e-5).max(1e-4));
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let on_this = |f: &FacePick| {
            let off = [f.point[0] - pick.point[0], f.point[1] - pick.point[1], f.point[2] - pick.point[2]];
            dot(f.normal, pick.normal) > 0.999 && dot(off, pick.normal).abs() < tol
        };
        let shows = |p: egui::Pos2| self.face_at(p).is_some_and(|f| (f.mesh == pick.mesh && f.face == pick.face) || on_this(&f));
        // Split until small; near the silhouette (corners disagree) keep splitting down to ~2 px.
        fn split(q: [egui::Pos2; 3], depth: u32, shows: &dyn Fn(egui::Pos2) -> bool, out: &mut Vec<[egui::Pos2; 3]>) {
            let longest = q[0].distance(q[1]).max(q[1].distance(q[2])).max(q[2].distance(q[0]));
            let c = egui::pos2((q[0].x + q[1].x + q[2].x) / 3.0, (q[0].y + q[1].y + q[2].y) / 3.0);
            if depth == 0 || longest < 2.0 {
                if shows(c) {
                    out.push(q);
                }
                return;
            }
            if longest < 14.0 {
                // corners pulled slightly inwards, so shared edges do not decide
                let probes = q.map(|v| v.lerp(c, 0.12));
                let mid = shows(c);
                if probes.iter().all(|p| shows(*p) == mid) {
                    if mid {
                        out.push(q);
                    }
                    return;
                }
            }
            let m01 = q[0].lerp(q[1], 0.5);
            let m12 = q[1].lerp(q[2], 0.5);
            let m20 = q[2].lerp(q[0], 0.5);
            for t in [[q[0], m01, m20], [m01, q[1], m12], [m20, m12, q[2]], [m01, m12, m20]] {
                split(t, depth - 1, shows, out);
            }
        }
        for (ti, t) in mesh.triangles.iter().enumerate() {
            if mesh.tri_face.get(ti).copied() != Some(pick.face) {
                continue;
            }
            let pts: Option<Vec<egui::Pos2>> = t.iter().map(|&i| mesh.positions.get(i as usize).and_then(|p| self.project(*p))).collect();
            if let Some(p) = pts
                && let [a, b, c] = p[..]
            {
                split([a, b, c], 9, &shows, &mut out);
            }
        }
        std::rc::Rc::new(out)
    }

    /// The ray under a screen position: origin and direction.
    pub fn ray(&self, pos: egui::Pos2) -> (cad_record::Vec3, cad_record::Vec3) {
        self.cam.ray(f64::from(pos.x - self.rect.left()), f64::from(pos.y - self.rect.top()), f64::from(self.rect.width()), f64::from(self.rect.height()))
    }

    /// The open sketch's plane as a frame.
    pub fn sketch_frame(s: &Session) -> Option<crate::direct::Frame> {
        let plane = cad_engine::view::open_sketch_plane(s).ok()??;
        Some(crate::direct::Frame { origin: plane.origin, x: plane.x, y: plane.y })
    }

    /// Where a screen position falls on the open sketch's plane (wherever the pointer is).
    pub fn on_sketch_plane(&self, s: &Session, pos: egui::Pos2) -> Option<[f64; 2]> {
        let (o, d) = self.ray(pos);
        Self::sketch_frame(s)?.hit(o, d).map(|(p, _)| p)
    }

    /// Millimetres per screen point at the target's depth (for pick tolerances).
    pub fn mm_per_point(&self) -> f64 {
        2.0 * self.cam.half_height() / f64::from(self.rect.height().max(1.0))
    }

    /// The origin's axes drawn on in their direction out to the edge of the view, so where the
    /// origin lies can always be seen; where the model stands in front they are left out. The
    /// scene's own short axes stay as they are.
    pub fn paint_world_axes(&self, painter: &egui::Painter) {
        use cad_engine::view::colors::{AXIS_X, AXIS_Y, AXIS_Z};
        const PIECES: usize = 24;
        if self.bare {
            return;
        }
        let axes = [(vec3(1.0, 0.0, 0.0), AXIS_X), (vec3(0.0, 1.0, 0.0), AXIS_Y), (vec3(0.0, 0.0, 1.0), AXIS_Z)];
        let pieces = self.axes_cache.get_or(self.view_key(), || {
            let reach = self.mm_per_point() * f64::from(self.rect.width() + self.rect.height()) * 4.0;
            // finer near the origin, where the model mostly stands
            let at = |k: usize| reach * (k as f64 / PIECES as f64).powi(2);
            let mut pieces = Vec::new();
            for (axis, (dir, _)) in axes.iter().enumerate() {
                let ends: Vec<_> = (0..=PIECES).map(|k| *dir * at(k)).collect();
                let seen = self.in_sight(&ends);
                for (w, s) in ends.windows(2).zip(seen.windows(2)) {
                    // a piece the model's outline crosses is drawn up to where it does
                    pieces.push(match (s[0], s[1]) {
                        (true, true) => (w[0], w[1], axis),
                        (true, false) => (w[0], self.sight_edge(w[0], w[1]), axis),
                        (false, true) => (self.sight_edge(w[1], w[0]), w[1], axis),
                        (false, false) => continue,
                    });
                }
            }
            std::rc::Rc::new(pieces)
        });
        for &(a, b, axis) in pieces.iter() {
            let c = axes[axis].1;
            if let (Some(p), Some(q)) = (self.project(a), self.project(b)) {
                painter.line_segment([p, q], egui::Stroke::new(1.6, egui::Color32::from_rgb(c.0, c.1, c.2)));
            }
        }
    }

    /// Where the line from `seen` (in sight) to `hidden` (not) goes out of sight, to a
    /// hundredth of a point on screen.
    fn sight_edge(&self, seen: cad_record::Vec3, hidden: cad_record::Vec3) -> cad_record::Vec3 {
        let (mut a, mut b) = (seen, hidden);
        for _ in 0..32 {
            let m = (a + b) * 0.5;
            match (self.project(a), self.project(b)) {
                (Some(p), Some(q)) if p.distance(q) < 0.01 => break,
                _ => {}
            }
            if self.sees(m) {
                a = m;
            } else {
                b = m;
            }
        }
        a
    }

    /// Draws a polyline given in the open sketch's coordinates.
    pub fn draw_sketch_polyline(&self, painter: &egui::Painter, s: &Session, pts: &[[f64; 2]], color: egui::Color32, width: f32) {
        // a picture of the view shows the model only, no highlights
        if self.bare {
            return;
        }
        let Ok(Some(plane)) = cad_engine::view::open_sketch_plane(s) else { return };
        let screen: Vec<egui::Pos2> = pts.iter().filter_map(|q| self.project(plane.origin + plane.x * q[0] + plane.y * q[1])).collect();
        if screen.len() >= 2 {
            painter.add(egui::Shape::line(screen, egui::Stroke::new(width, color)));
        }
    }

    /// Whether `p` is on the view cube (presses there turn the view and draw or pick nothing).
    pub fn on_cube(&self, p: egui::Pos2) -> bool {
        crate::viewcube::hit(&self.cam, self.rect, p).is_some()
    }

    /// Turns the camera to look head-on at the open sketch. On a flat-lying plane (a top face, a
    /// raised construction plane) the turn about the view is otherwise arbitrary: there the
    /// sketch's own x runs to the right, so text and sizes read the right way round.
    pub fn look_at_sketch(&mut self, s: &Session) {
        let Some(f) = Self::sketch_frame(s) else { return };
        let n = f.normal();
        self.look_along([n.x, n.y, n.z]);
        let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        if len > 1e-9 && (n.z / len).abs() > 0.99 {
            self.cam.roll = 0.0;
            let (r, u, _) = self.cam.basis();
            self.cam.roll = f.x.dot(u).atan2(f.x.dot(r));
        }
    }

    /// Turns the camera to look straight at a plane with normal `n` (head-on).
    pub fn look_along(&mut self, n: [f64; 3]) {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-9 {
            return;
        }
        let (x, y, z) = (n[0] / len, n[1] / len, n[2] / len);
        let lim = std::f64::consts::FRAC_PI_2 - 1e-4;
        self.cam.pitch = z.clamp(-1.0, 1.0).asin().clamp(-lim, lim);
        self.cam.yaw = (-x).atan2(-y);
        self.cam.roll = 0.0;
    }

    /// The drawn edges running on from `line` without a kink (its tangent chain, as the kernel
    /// rounds it), `line` itself not among them.
    pub fn tangent_chain(&self, line: usize) -> Vec<usize> {
        let Some(scene) = self.scene.as_ref() else { return Vec::new() };
        let edges: Vec<(usize, &[cad_record::Vec3])> = scene.lines.iter().enumerate().filter(|(_, l)| l.color == cad_engine::view::colors::EDGE && l.points.len() >= 2).map(|(i, l)| (i, l.points.as_slice())).collect();
        let mut chain = vec![line];
        let mut todo = vec![line];
        while let Some(at) = todo.pop() {
            let Some(&(_, a)) = edges.iter().find(|(i, _)| *i == at) else { continue };
            for &(i, b) in &edges {
                if !chain.contains(&i) && ends(a).into_iter().any(|ea| ends(b).into_iter().any(|eb| smooth_join(ea, eb))) {
                    chain.push(i);
                    todo.push(i);
                }
            }
        }
        chain.remove(0);
        chain
    }

    /// How long a drawn edge is (mm), for the selection's sizes.
    pub fn edge_length(&self, line: usize) -> f64 {
        let Some(l) = self.scene.as_ref().and_then(|s| s.lines.get(line)) else { return 0.0 };
        l.points.windows(2).map(|w| (w[1] - w[0]).dot(w[1] - w[0]).sqrt()).sum()
    }

    /// The diameter of an edge that is a whole circle (closed, every point as far from the
    /// middle), else `None`.
    pub fn circle_diameter(&self, line: usize) -> Option<f64> {
        let pts = &self.scene.as_ref()?.lines.get(line)?.points;
        let (first, last) = (pts.first()?, pts.last()?);
        let len = |v: cad_record::Vec3| v.dot(v).sqrt();
        if pts.len() < 8 || len(*first - *last) > 1e-6 * (1.0 + len(*first)) {
            return None;
        }
        let ring = &pts[..pts.len() - 1];
        let mid = ring.iter().fold(cad_record::Vec3::default(), |a, p| a + *p) * (1.0 / ring.len() as f64);
        let r: Vec<f64> = ring.iter().map(|p| len(*p - mid)).collect();
        let mean = r.iter().sum::<f64>() / r.len() as f64;
        (mean > 0.0 && r.iter().all(|x| (x - mean).abs() < mean * 0.01)).then_some(mean * 2.0)
    }

    /// How big a face is (mm²), for the selection's sizes.
    pub fn face_area(&self, pick: &FacePick) -> f64 {
        self.face_triangles(pick)
            .iter()
            .map(|[a, b, c]| {
                let n = (*b - *a).cross(*c - *a);
                n.dot(n).sqrt() / 2.0
            })
            .sum()
    }

    /// Draws scene edge polylines `lines` over the model in `color`.
    pub fn draw_edges(&self, painter: &egui::Painter, lines: impl IntoIterator<Item = usize>, color: egui::Color32, width: f32) {
        // a picture of the view shows the model only, no highlights
        if self.bare {
            return;
        }
        let Some(scene) = self.scene.as_ref() else { return };
        for i in lines {
            let Some(line) = scene.lines.get(i) else { continue };
            let pts: Vec<egui::Pos2> = line.points.iter().filter_map(|p| self.project(*p)).collect();
            if pts.len() >= 2 {
                painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
            }
        }
    }
}

/// A polyline's two ends: each point and the way out of the line there.
fn ends(p: &[cad_record::Vec3]) -> [(cad_record::Vec3, cad_record::Vec3); 2] {
    let n = p.len();
    [(p[0], p[0] - p[1]), (p[n - 1], p[n - 1] - p[n - 2])]
}

/// Whether two ends meet without a kink: at the same point, leaving the other way. Lenient by a
/// few degrees, as a drawn arc's first segment is a chord, not its tangent.
fn smooth_join(a: (cad_record::Vec3, cad_record::Vec3), b: (cad_record::Vec3, cad_record::Vec3)) -> bool {
    let len = |v: cad_record::Vec3| v.dot(v).sqrt();
    let (la, lb) = (len(a.1), len(b.1));
    la > 0.0 && lb > 0.0 && len(a.0 - b.0) < 1e-4 * (1.0 + len(a.0)) && a.1.dot(b.1) / (la * lb) < -(12f64.to_radians().cos())
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    /// A line running on into an arc's chord is smooth; a corner and a gap are not.
    #[test]
    fn ends_join_smoothly_only_without_a_kink_or_gap() {
        let v = |x: f64, y: f64| cad_record::Vec3 { x, y, z: 0.0 };
        let line = [v(0.0, 0.0), v(10.0, 0.0)];
        let arc = [v(10.0, 0.0), v(10.98, 0.17), v(11.9, 0.6)];
        let up = [v(10.0, 0.0), v(10.0, 5.0)];
        let apart = [v(10.1, 0.0), v(20.0, 0.0)];
        let joins = |a: &[cad_record::Vec3], b: &[cad_record::Vec3]| ends(a).into_iter().any(|ea| ends(b).into_iter().any(|eb| smooth_join(ea, eb)));
        assert!(joins(&line, &arc));
        assert!(!joins(&line, &up));
        assert!(!joins(&line, &apart));
    }
}
