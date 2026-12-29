//! Direct editing in the 3D view: shapes dragged by their centre, regions and faces pushed or
//! pulled with an arrow, snapping and dimension labels while drawing.
//!
//! Everything works by tapping and dragging, with generous grab radii, so that a finger or an
//! Apple Pencil can use it as well as a mouse; hovering only adds highlights.

use std::rc::Rc;

use super::*;
use crate::direct::{self, Frame, Snapped};
use crate::sketch_pick::{CurveHit, Shape};
use cad_record::Vec3;
use cad_view::vec::Vec3Ops;

/// How close (in points) a tap must be to a handle to grab it: big enough for a fingertip.
pub(super) const GRAB: f32 = 18.0;
/// How far the pointer must move before a press on a handle counts as a drag: more than a
/// fingertip wobbles during a tap.
const DRAG_START: f32 = 10.0;
/// How long (seconds) a press on a centre is held before a drawing tool moves the shape rather
/// than drawing from there.
const LONG_PRESS: f64 = 0.5;
/// An arrow closer than this to the line of sight (cosine of 15°) cannot be dragged sensibly.
const HEAD_ON: f64 = 0.966;

/// The tools whose shape a press, drag and release draws (from the press to the release).
fn drawn_by_drag(tool: Tool) -> bool {
    matches!(tool, Tool::Rectangle | Tool::Circle | Tool::Line | Tool::Arc | Tool::Slot | Tool::Polygon)
}

/// A press that started on a handle, until it is released.
#[derive(Clone, Debug)]
pub(super) enum Gesture {
    /// On a shape's centre, pressed at `since` (seconds).
    Move { shape: direct::Shape, grab: [f64; 2], delta: [f64; 2], snapped: Snapped, start: egui::Pos2, dragged: bool, since: f64 },
    /// On the push/pull arrow: `grab` is how far along the arrow the press was past its tip.
    Arrow { grab: f64, start: egui::Pos2, dragged: bool },
    /// On a size label of the open sketch: a tap opens it for a new value.
    /// `rim`: pressed on the curve itself (not its label); dragged on, it draws instead.
    Label { hit: CurveHit, start: egui::Pos2, dragged: bool, rim: bool },
    /// With a drawing tool on the sketch: dragging draws (press = first corner or centre,
    /// release = second corner or rim); a plain tap stays a click.
    Draw { from: [f64; 2], start: egui::Pos2, dragged: bool },
}

/// A shape picked by its centre, to be moved by typed values.
#[derive(Clone, Debug)]
pub(super) struct MoveSel {
    pub shape: direct::Shape,
    /// Where its centre goes (sketch coordinates), and its sizes to type (see [`MoveSel::new`]).
    pub x: String,
    pub y: String,
    pub sizes: Vec<SizeField>,
    /// Turn (degrees), and repeat: how many in all and how far apart (a row along X).
    pub angle: String,
    pub count: String,
    pub spacing: String,
    /// The design revision it was picked in: any later change drops it.
    pub revision: u64,
}

/// A size of a picked shape in the move bar: its name, the curve it is set on with the kernel's
/// dimension type, and the value typed (and as it was).
#[derive(Clone, Debug)]
pub(super) struct SizeField {
    pub name: &'static str,
    pub curve: String,
    pub kind: &'static str,
    pub value: String,
    pub was: String,
}

impl MoveSel {
    /// The shape at its centre, with the sizes it has: Ø of a circle, R of an arc, the length
    /// of a line, a rectangle's width and height.
    pub(super) fn new(shape: &direct::Shape, revision: u64) -> MoveSel {
        use direct::ShapeKind;
        let field = |name, i: usize, kind, v: f64| shape.curves.get(i).map(|c| SizeField { name, curve: c.clone(), kind, value: fmt_mm(v), was: fmt_mm(v) });
        // a rectangle's sides: the first across is its width, the first upright its height
        let side = |across: bool| shape.outline.iter().position(|l| l.len() == 2 && ((l[1][0] - l[0][0]).abs() > (l[1][1] - l[0][1]).abs()) == across);
        let sizes = match shape.kind {
            ShapeKind::Circle { diameter } => field("Ø", 0, "diameter", diameter).into_iter().collect(),
            ShapeKind::Arc { radius } => field("R", 0, "radius", radius).into_iter().collect(),
            ShapeKind::Line { length } => field(t!("Länge", "Length"), 0, "length", length).into_iter().collect(),
            ShapeKind::Rectangle { width, height } => [side(true).and_then(|i| field(t!("Breite", "Width"), i, "length", width)), side(false).and_then(|i| field(t!("Höhe", "Height"), i, "length", height))].into_iter().flatten().collect(),
            ShapeKind::Chain { .. } => Vec::new(),
        };
        MoveSel { shape: shape.clone(), x: fmt_mm(shape.center[0]), y: fmt_mm(shape.center[1]), sizes, angle: "90".into(), count: "3".into(), spacing: fmt_mm(20.0), revision }
    }

    /// How far the centre is to go: from where it is to the X and Y typed.
    pub(super) fn shift(&self) -> Option<[f64; 2]> {
        Some([parse_mm(&self.x)? - self.shape.center[0], parse_mm(&self.y)? - self.shape.center[1]])
    }
}

/// What the arrow pushes or pulls.
#[derive(Clone, Debug)]
pub(super) enum PushTarget {
    /// Closed regions of one sketch (by feature id), each picked by a point inside it.
    Region { sketch: u64, points: Vec<[f64; 2]> },
    /// A face of a body.
    Face(FacePick),
}

/// An arrow on a region or face: drag it, or type the distance, then apply.
#[derive(Clone, Debug)]
pub(super) struct Push {
    pub target: PushTarget,
    /// Where the arrow starts, and the unit direction it points to.
    pub base: Vec3,
    pub normal: Vec3,
    /// The picked regions' loops in space (none for a face), for the preview: per region,
    /// its outer loop then its holes.
    pub outline: Vec<Vec<Vec<Vec3>>>,
    /// The distance as typed (with its unit; minus goes the other way).
    pub distance: String,
    /// The design revision it was made in: any later change (undo, another command) drops it.
    pub revision: u64,
}

/// The arrow on screen.
pub(super) struct ArrowOnScreen {
    base: egui::Pos2,
    /// Where the extrusion ends: `base + normal · distance`, projected.
    tip: egui::Pos2,
    /// The handle, a little beyond the tip along the arrow's positive direction.
    handle: egui::Pos2,
    /// The arrow points (nearly) at the eye: it cannot be dragged from this view.
    pub(super) head_on: bool,
}

fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// How a size label can be dragged: along the normal of its line (the side's middle on screen
/// and the outward direction), or round its circle or arc (the curve on screen and its middle).
#[derive(Clone, Debug)]
pub(super) enum DimTrack {
    Line { base: egui::Pos2, out: egui::Vec2 },
    Round { curve: Vec<egui::Pos2>, middle: egui::Pos2 },
}

impl DimTrack {
    /// The label's place for `off` (see `dim_offsets`).
    fn at(&self, off: f32) -> Option<egui::Pos2> {
        match self {
            DimTrack::Line { base, out } => Some(*base + *out * (16.0 + off)),
            DimTrack::Round { curve, middle } => {
                let last = curve.len().checked_sub(1)?;
                let p = curve[((off.clamp(0.0, 1.0) * last as f32).round() as usize).min(last)];
                let d = (p - *middle).normalized();
                Some(p + if d.x.is_finite() { d * 16.0 } else { egui::vec2(0.0, -16.0) })
            }
        }
    }

    /// The `off` that puts the label nearest to `pos`.
    fn offset_for(&self, pos: egui::Pos2) -> f32 {
        match self {
            // never onto or across its own line
            DimTrack::Line { base, out } => ((pos - *base).dot(*out) - 16.0).max(-8.0),
            DimTrack::Round { curve, .. } => {
                let last = curve.len().saturating_sub(1).max(1);
                let i = curve.iter().enumerate().min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos))).map_or(0, |(i, _)| i);
                i as f32 / last as f32
            }
        }
    }
}

/// The raster `mm` chosen, or 1/16 inch where lengths are shown in inches or feet.
pub(super) fn snap_step(mm: f64) -> f64 {
    if matches!(crate::prefs::units(), "in" | "ft") { 25.4 / 16.0 } else { mm }
}

impl FormPlyApp {
    /// May a tap on a region or face start the arrow? Not while another tool waits for picks.
    fn can_push(&self) -> bool {
        matches!(self.mode, Mode::Idle) && (!self.sketching() || self.tool == Tool::Select) && self.move_sel.is_none()
    }

    /// The shapes of the open sketch, worked out once per change of the design.
    pub(super) fn shapes_now(&mut self) -> Rc<Vec<direct::Shape>> {
        let key = (self.revision, self.session.active_sketch);
        if let Some((k, v)) = &self.shapes_cache
            && *k == key
        {
            return v.clone();
        }
        let v = Rc::new(direct::shapes(&self.session));
        self.shapes_cache = Some((key, v.clone()));
        v
    }

    /// The regions of the sketches on screen, worked out once per change of the design.
    fn regions_now(&mut self) -> Rc<Vec<direct::Region>> {
        let key = (self.revision, self.session.active_sketch);
        if let Some((k, v)) = &self.regions_cache
            && *k == key
        {
            return v.clone();
        }
        let v = Rc::new(direct::regions(&self.session));
        self.regions_cache = Some((key, v.clone()));
        v
    }

    /// The points of the other sketches shown, laid onto the open one, worked out once per change.
    fn others_now(&mut self) -> Rc<Vec<[f64; 2]>> {
        let key = (self.revision, self.session.active_sketch);
        if let Some((k, v)) = &self.others_cache
            && *k == key
        {
            return v.clone();
        }
        let v = Rc::new(self.sketch_frame().map_or_else(Vec::new, |f| direct::other_sketch_points(&self.session, &f)));
        self.others_cache = Some((key, v.clone()));
        v
    }

    /// Snaps a point of the open sketch: to a point (of this sketch except `skip`, of another
    /// one, or where a line from the last point touches a circle), else onto a circle or an arc,
    /// else to the raster. Points and rims are caught from as far as a handle is grabbed.
    pub(super) fn snap_sketch(&mut self, p: [f64; 2], shapes: &[direct::Shape], skip: Option<&direct::Shape>) -> ([f64; 2], Snapped) {
        let pull = f64::from(GRAB) * self.view.mm_per_point();
        let mut catches = direct::Catches { points: self.sketch_snap_points(shapes, skip), rounds: Vec::new() };
        if self.prefs.snap_points {
            catches.rounds = shapes.iter().filter(|s| skip.is_none_or(|k| k.curves != s.curves)).flat_map(|s| s.rounds.iter().copied()).collect();
            if let (Tool::Line, Pending::Chain(chain)) = (&self.tool, &self.pending)
                && let Some(from) = chain.last()
            {
                catches.points.extend(catches.rounds.iter().flat_map(|r| r.tangents_from(*from)));
            }
        }
        direct::snap(p, self.grid_step(), pull, &catches)
    }

    /// The points a point of the open sketch snaps to: those drawn (except `skip`'s), those of
    /// the other sketches and the construction points lying in its plane; none with the magnet's
    /// points off.
    pub(super) fn sketch_snap_points(&mut self, shapes: &[direct::Shape], skip: Option<&direct::Shape>) -> Vec<[f64; 2]> {
        if !self.prefs.snap_points {
            return Vec::new();
        }
        let mut pts = direct::snap_points(shapes.iter().filter(|s| skip.is_none_or(|k| k.curves != s.curves)));
        pts.extend(self.others_now().iter().copied());
        if let Some(frame) = self.sketch_frame() {
            pts.extend(self.construction_points_in(&frame));
        }
        pts
    }

    /// A length snapped to a whole raster step (as it is with the raster off).
    pub(super) fn snap_length(&self, v: f64) -> f64 {
        direct::round_to(v, self.grid_step())
    }

    /// Glides the view in on what is picked: the face under the arrow, or the regions it pushes.
    pub(super) fn zoom_to_selection(&mut self, ctx: &egui::Context) {
        let Some(push) = &self.push else { return };
        match &push.target {
            PushTarget::Face(face) => {
                let face = face.clone();
                self.view.zoom_to_face(ctx, &face);
            }
            PushTarget::Region { .. } => {
                let mut b = cad_view::vec::Bounds::EMPTY;
                for p in push.outline.iter().flatten().flatten() {
                    b.add(*p);
                }
                self.view.glide_to(ctx, &b);
            }
        }
    }

    /// The step points and lengths snap to, however far the view is zoomed: the raster chosen
    /// (1, 0.5 or 0.1 mm), or 1/16 inch in inches and feet; none with the raster off or Alt held.
    fn grid_step(&self) -> f64 {
        let free = self.ctx.as_ref().is_some_and(|c| c.input(|i| i.modifiers.alt));
        if self.prefs.snap_grid && !free { snap_step(self.prefs.grid_mm) } else { 0.0 }
    }

    pub(super) fn arrow_on_screen(&self, push: &Push) -> Option<ArrowOnScreen> {
        let base = self.view.project(push.base)?;
        let d = parse_mm(&push.distance).unwrap_or(0.0);
        let tip = self.view.project(push.base + push.normal * d)?;
        // the screen direction of the arrow's positive side, from a point far enough along it
        let far = self.view.project(push.base + push.normal * (self.view.mm_per_point() * 50.0))?;
        let dir = (far - base).normalized();
        let (_, view_dir) = self.view.ray(base);
        let len = view_dir.dot(view_dir).sqrt().max(1e-12);
        let head_on = !dir.x.is_finite() || (push.normal.dot(view_dir) / len).abs() > HEAD_ON;
        let dir = if dir.x.is_finite() { dir } else { egui::vec2(0.0, -1.0) };
        Some(ArrowOnScreen { base, tip, handle: tip + dir * 16.0, head_on })
    }

    /// How far along the arrow (in mm) the pointer at `pos` is.
    fn along_arrow(&self, push: &Push, pos: egui::Pos2) -> Option<f64> {
        let (o, d) = self.view.ray(pos);
        direct::closest_on_line(push.base, push.normal, o, d)
    }

    /// Drops what no longer fits: an arrow or a move bar from before the last change, or one
    /// another tool has taken over from.
    fn tidy_direct(&mut self) {
        if self.push.as_ref().is_some_and(|p| p.revision != self.revision) || !matches!(self.mode, Mode::Idle) || self.sketching() {
            self.push = None;
        }
        if self.move_sel.as_ref().is_some_and(|m| m.revision != self.revision) || !self.sketching() || self.tool != Tool::Select || self.op().is_some() || !matches!(self.pending, Pending::None) {
            self.move_sel = None;
        }
        if matches!(self.gesture, Some(Gesture::Arrow { .. })) && self.push.is_none() {
            self.gesture = None;
        }
    }

    /// Before the view handles the pointer: a press on a handle starts a gesture and keeps the
    /// view from turning.
    pub(super) fn direct_press(&mut self, ctx: &egui::Context) {
        if self.handle_drag.is_some() {
            return;
        }
        self.tidy_direct();
        let (pressed, down, pos, touches) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos(), i.multi_touch().map_or(0, |t| t.num_touches)));
        if touches > 1 {
            // a second finger: pinching or panning, never a move
            self.gesture = None;
        }
        let on_view = pos.is_some_and(|p| ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background) && self.view.rect.contains(p) && !self.view.on_cube(p));
        if pressed && on_view && touches <= 1
            && let Some(pos) = pos
        {
            if self.can_push()
                && let Some(push) = self.push.clone()
                && let Some(a) = self.arrow_on_screen(&push)
                && !a.head_on
                && (a.handle.distance(pos) <= GRAB || a.tip.distance(pos) <= GRAB)
                && let Some(at) = self.along_arrow(&push, pos)
            {
                let d = parse_mm(&push.distance).unwrap_or(0.0);
                self.gesture = Some(Gesture::Arrow { grab: at - d, start: pos, dragged: false });
            }
            if self.gesture.is_none() && self.sketching() && matches!(self.pending, Pending::None) {
                let frame = View::sketch_frame(&self.session);
                let shapes = self.shapes_now();
                let hit = frame.and_then(|f| {
                    shapes
                        .iter()
                        .filter_map(|sh| Some((self.view.project(f.at(sh.center))?.distance(pos), sh)))
                        .filter(|(d, _)| *d <= GRAB)
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, sh)| sh.clone())
                });
                if let Some(shape) = hit
                    && let Some(grab) = self.view.on_sketch_plane(&self.session, pos)
                {
                    log::info!("Mittelpunkt gegriffen bei {pos:?}");
                    let since = ctx.input(|i| i.time);
                    self.gesture = Some(Gesture::Move { shape, grab, delta: [0.0, 0.0], snapped: Snapped::Free, start: pos, dragged: false, since });
                }
            }
        }
        if pressed && on_view && touches <= 1
            && let Some(pos) = pos
            && self.gesture.is_none()
            && self.sketching()
            && matches!(self.pending, Pending::None)
            && self.op().is_none()
        {
            let alt = ctx.input(|i| i.modifiers.alt);
            // a line, circle or arc itself (with Auswählen, Kreis or Rechteck) works like its size
            // label: a tap changes the size
            let rim = if matches!(self.tool, Tool::Select | Tool::Circle | Tool::Rectangle) {
                self.view.on_sketch_plane(&self.session, pos).and_then(|p| crate::sketch_pick::curve_at(&self.session, p, 8.0 * self.view.mm_per_point()))
            } else {
                None
            };
            if let Some((_, hit)) = self.dim_labels.iter().find(|(r, _)| r.expand(if crate::platform::MOBILE { 10.0 } else { 4.0 }).contains(pos)) {
                self.gesture = Some(Gesture::Label { hit: hit.clone(), start: pos, dragged: false, rim: false });
            } else if let Some(hit) = rim {
                self.gesture = Some(Gesture::Label { hit, start: pos, dragged: false, rim: true });
            } else if !alt
                && drawn_by_drag(self.tool)
                && let Some(from) = self.view.on_sketch_plane(&self.session, pos)
            {
                // Alt + drag still turns the view while a drawing tool is on
                self.gesture = Some(Gesture::Draw { from, start: pos, dragged: false });
            }
        }
        // the Pencil and the mouse (and a finger that draws directly) draw and don't turn the
        // view while a drawing tool is on: a drag after the first point of a shape (an arc's
        // bulge, a polygon's corner) ends where it is let go. Alt + drag still turns the view.
        let drawer = match self.input {
            super::touch::Input::Finger => self.prefs.finger == crate::prefs::Finger::Direct,
            _ => !ctx.input(|i| i.modifiers.alt),
        };
        let pen_draws = drawer && self.sketching() && !matches!(self.tool, Tool::Select | Tool::Project) && !self.tool.picks_curves();
        self.view.drag_is_tap = pen_draws && !matches!(self.pending, Pending::None);
        // after Esc the view stays still until the button is let go, so the rest of that drag
        // does not turn it
        self.view.lock_orbit = self.gesture.is_some() || (pen_draws && down) || (self.view.lock_orbit && down);
    }

    /// After the view: drags, releases, taps on regions and faces, and what they draw. Clears
    /// `clicked` (and the view's click) when a gesture used the tap.
    pub(super) fn direct_after(&mut self, ctx: &egui::Context, painter: &egui::Painter, clicked: &mut Option<SketchPoint>) {
        let (down, pos) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos().or(i.pointer.hover_pos())));
        let shapes = if self.sketching() { self.shapes_now() } else { Rc::new(Vec::new()) };
        let frame = View::sketch_frame(&self.session);

        // a gesture in progress
        let mut consumed = false;
        let mut tap_centre: Option<[f64; 2]> = None;
        let mut draw_end: Option<[f64; 2]> = None;
        let mut draw_from_rim: Option<([f64; 2], egui::Pos2)> = None;
        if let Some(mut g) = self.gesture.take() {
            let keep = match &mut g {
                Gesture::Move { shape, grab, delta, snapped, start, dragged, since } => {
                    // with a drawing tool a quick drag from the centre draws from there; held
                    // first, it moves the shape (as with Auswählen at once)
                    let held = ctx.input(|i| i.time) - *since >= LONG_PRESS;
                    let draws = drawn_by_drag(self.tool);
                    if draws && !held && !*dragged {
                        ctx.request_repaint_after(std::time::Duration::from_secs_f64(LONG_PRESS));
                    }
                    if draws && !held && !*dragged && pos.is_some_and(|p| p.distance(*start) > DRAG_START) {
                        draw_from_rim = Some((shape.center, *start));
                        false
                    } else {
                        if let Some(pos) = pos {
                            *dragged |= pos.distance(*start) > DRAG_START;
                            if *dragged && let Some(p) = self.view.on_sketch_plane(&self.session, pos) {
                                let want = [shape.center[0] + p[0] - grab[0], shape.center[1] + p[1] - grab[1]];
                                let (c, how) = self.snap_sketch(want, &shapes, Some(shape));
                                *delta = [c[0] - shape.center[0], c[1] - shape.center[1]];
                                *snapped = how;
                            }
                        }
                        if down {
                            true
                        } else {
                            if *dragged {
                                consumed = true;
                                if delta[0].abs() > 1e-9 || delta[1].abs() > 1e-9 {
                                    self.move_shape(&shape.curves, *delta);
                                }
                            } else if self.tool == Tool::Select || held {
                                consumed = true;
                                // held long with a drawing tool: moved with typed values as with Auswählen
                                if self.tool != Tool::Select {
                                    self.set_tool(Tool::Select);
                                }
                                self.move_sel = Some(MoveSel::new(shape, self.revision));
                            } else if !self.tool.picks_curves() {
                                // a tap on the centre with a drawing tool draws there
                                consumed = true;
                                tap_centre = Some(shape.center);
                            }
                            false
                        }
                    }
                }
                Gesture::Label { hit, start, dragged, rim } => {
                    if let Some(pos) = pos {
                        *dragged |= pos.distance(*start) > DRAG_START;
                    }
                    if *dragged && *rim && matches!(self.tool, Tool::Rectangle | Tool::Circle) {
                        // pressed on a curve, then dragged: a new shape is drawn from there
                        draw_from_rim = self.view.on_sketch_plane(&self.session, *start).map(|from| (from, *start));
                        false
                    } else {
                        // a size label dragged moves along its line's normal or round its circle
                        if *dragged
                            && !*rim
                            && let Some(pos) = pos
                            && let Some(track) = self.dim_tracks.get(&hit.id)
                        {
                            let off = track.offset_for(pos);
                            self.dim_offsets.insert(hit.id.clone(), off);
                        }
                        if !down {
                            consumed = true;
                            if !*dragged {
                                self.dimension(hit.clone());
                            }
                        }
                        down
                    }
                }
                Gesture::Draw { from, start, dragged } => {
                    if let Some(pos) = pos
                        && !*dragged
                        && pos.distance(*start) > DRAG_START
                    {
                        *dragged = true;
                        // the drag has started: the press point is the first corner (centre, start)
                        let a = self.snap_sketch(*from, &shapes, None).0;
                        self.pending = match self.tool {
                            Tool::Line | Tool::Arc => Pending::Chain(vec![a]),
                            _ => Pending::From(a),
                        };
                    }
                    if !down {
                        if *dragged {
                            consumed = true;
                            if let Some(end) = pos.and_then(|p| self.view.on_sketch_plane(&self.session, p)) {
                                draw_end = Some(end);
                            }
                        }
                        false
                    } else {
                        true
                    }
                }
                Gesture::Arrow { grab, start, dragged } => {
                    if let (Some(pos), Some(push)) = (pos, self.push.clone()) {
                        *dragged |= pos.distance(*start) > DRAG_START;
                        if *dragged && let Some(at) = self.along_arrow(&push, pos) {
                            let d = self.snap_length(at - *grab);
                            if let Some(p) = self.push.as_mut() {
                                p.distance = fmt_mm(d);
                            }
                        }
                    }
                    if !down {
                        consumed = true;
                    }
                    down
                }
            };
            if keep {
                self.gesture = Some(g);
            }
            if let Some((from, start)) = draw_from_rim {
                self.gesture = Some(Gesture::Draw { from, start, dragged: false });
            }
        }
        if consumed {
            log::info!("Klick von einer Geste verbraucht");
            *clicked = None;
            self.view.clicked_at = None;
        }
        if let Some(c) = tap_centre {
            self.sketch_click(c);
        }
        if let Some(end) = draw_end {
            self.sketch_click(end);
            // one stroke is one line: done at once, the next tap or stroke starts afresh
            // (clicks one after another still make a chain)
            if self.tool == Tool::Line {
                self.flush_chain();
            }
        }
        self.view.lock_orbit = self.gesture.is_some() || (self.view.lock_orbit && down);

        // the shapes' centres, and the one being moved
        if let Some(f) = frame {
            let moving = match &self.gesture {
                Some(Gesture::Move { shape, delta, snapped, dragged: true, .. }) => Some((shape.clone(), *delta, *snapped)),
                _ => None,
            };
            let typed = self.move_sel.as_ref().map(|m| (m.shape.clone(), m.shift().unwrap_or([0.0, 0.0])));
            for sh in shapes.iter() {
                if moving.as_ref().is_some_and(|(m, _, _)| m.curves == sh.curves) {
                    continue;
                }
                if let Some(at) = self.view.project(f.at(sh.center)) {
                    let hot = self.view.hovered && pos.is_some_and(|p| p.distance(at) <= GRAB) && matches!(self.pending, Pending::None);
                    direct::center_dot(painter, at, hot);
                }
            }
            for (sh, d, how) in moving.map(|(s, d, h)| (s, d, Some(h))).into_iter().chain(typed.map(|(s, d)| (s, d, None))) {
                let shifted = |q: &[f64; 2]| [q[0] + d[0], q[1] + d[1]];
                for line in &sh.outline {
                    let moved: Vec<[f64; 2]> = line.iter().map(shifted).collect();
                    self.view.draw_sketch_polyline(painter, &self.session, &moved, style::pal().accent, 2.5);
                }
                let to = shifted(&sh.center);
                if let Some(at) = self.view.project(f.at(to)) {
                    direct::center_dot(painter, at, true);
                    if let Some(how) = how {
                        direct::snap_mark(painter, at, how);
                    }
                    // where the centre goes, as the move bar's X and Y say it
                    direct::label(painter, at + egui::vec2(0.0, -24.0), &format!("X {}  ·  Y {}", fmt_mm(to[0]), fmt_mm(to[1])), true);
                }
            }
        }

        // the sizes of the open sketch's lines and circles, to tap and change
        self.dim_labels.clear();
        let quiet = matches!(self.pending, Pending::None) && self.op().is_none() && matches!(self.gesture, None | Some(Gesture::Label { .. })) && self.tool.shows_sizes();
        if self.sketching() && quiet && let Some(f) = frame {
            self.paint_dim_labels(painter, f, &shapes, pos);
        }

        // the arrow on a region or face
        if !self.can_push() {
            return;
        }
        let regions = self.regions_now();
        // while sketching, only the open sketch's own regions: a tap elsewhere must not end it
        let only = if self.sketching() { self.session.active_sketch } else { None };
        let pick = |app: &Self, at: egui::Pos2| -> Option<(PushTarget, Option<usize>)> {
            let (o, d) = app.view.ray(at);
            let mine: Vec<(usize, direct::Region)> = regions.iter().enumerate().filter(|(_, r)| only.is_none_or(|id| r.sketch == id)).map(|(i, r)| (i, r.clone())).collect();
            let list: Vec<direct::Region> = mine.iter().map(|(_, r)| r.clone()).collect();
            let region = direct::region_at(&list, o, d).map(|(k, p, t)| (list[k].sketch, p, t, mine[k].0));
            // only flat faces: a curved one cannot be pulled
            let face = if only.is_some() { None } else { app.view.face_at(at).filter(|f| app.view.face_is_planar(f)) };
            let face_t = face.as_ref().map(|f| (v3(f.point) - o).dot(d) / d.dot(d));
            match (region, face) {
                // a sketch lying on a face wins over the face (it is drawn on top of it)
                (Some((sk, p, t, i)), Some(face)) => Some(if t <= face_t.unwrap_or(f64::MAX) + 1e-3 { (PushTarget::Region { sketch: sk, points: vec![p] }, Some(i)) } else { (PushTarget::Face(face), None) }),
                (Some((sk, p, _, i)), None) => Some((PushTarget::Region { sketch: sk, points: vec![p] }, Some(i))),
                (None, Some(face)) => Some((PushTarget::Face(face), None)),
                (None, None) => None,
            }
        };
        // highlight what a tap would pick (not while dragging: that turns the view)
        if self.gesture.is_none()
            && !down
            && self.view.hovered
            && let Some(at) = ctx.input(|i| i.pointer.hover_pos())
            && let Some((t, i)) = pick(self, at)
        {
            match (&t, i.and_then(|i| regions.get(i))) {
                (PushTarget::Face(f), _) => self.view.draw_face(painter, f, style::pal().accent.gamma_multiply(0.22)),
                (PushTarget::Region { .. }, Some(r)) => self.paint_region(painter, r, style::pal().accent.gamma_multiply(0.18), 1.5),
                _ => {}
            }
        }
        // a tap on a sketch region is no empty tap: it adds the region
        if let Some(at) = self.view.clicked_at
            && pick(self, at).is_some()
        {
            self.empty_tap = false;
        }
        // a tap on a body's edge starts rounding it
        if matches!(self.mode, Mode::Idle)
            && !self.sketching()
            && self.push.is_none()
            && let Some(at) = self.view.clicked_at.filter(|_| self.gesture.is_none())
            && let Some(edge) = self.view.edge_at(at)
        {
            self.view.clicked_at = None;
            self.set_mode(Mode::Op(Op::Fillet(vec![edge])));
            return;
        }
        // a tap on a round, a bevel, embossed text …: its step opened in the Verlauf, to change it
        if matches!(self.mode, Mode::Idle)
            && !self.sketching()
            && self.push.is_none()
            && let Some(at) = self.view.clicked_at.filter(|_| self.gesture.is_none())
            && let Some(step) = self.edited_step_at(at)
        {
            self.view.clicked_at = None;
            *clicked = None;
            self.selected_feature = Some(step);
            self.show_history(true);
            return;
        }
        // a tap picks (or re-picks) the target
        if let Some(at) = self.view.clicked_at.filter(|_| self.gesture.is_none())
            && let Some((t, i)) = pick(self, at)
        {
            let distance = self.push.as_ref().map_or_else(|| fmt_mm(10.0), |p| p.distance.clone());
            if self.sketching() {
                // the sketch is done once one of its regions is used
                self.finish_sketch();
                if self.sketching() {
                    return; // finishing failed; the status line says why
                }
            }
            let loops_of = |r: &direct::Region| -> Vec<Vec<Vec3>> { r.loops.iter().map(|l| l.iter().map(|q| r.frame.at(*q)).collect()).collect() };
            let next = match (&t, i.and_then(|i| regions.get(i))) {
                (PushTarget::Region { sketch, points }, Some(r)) => {
                    let point = points.first().copied().unwrap_or(r.centroid);
                    match self.push.clone() {
                        // another region of the same sketch: add it, or take it out again
                        Some(mut cur) if matches!(&cur.target, PushTarget::Region { sketch: s, .. } if s == sketch) => {
                            if let PushTarget::Region { points: have, .. } = &mut cur.target {
                                if let Some(k) = have.iter().position(|q| r.contains(*q)) {
                                    have.remove(k);
                                    if k < cur.outline.len() {
                                        cur.outline.remove(k);
                                    }
                                } else {
                                    have.push(point);
                                    cur.outline.push(loops_of(r));
                                }
                            }
                            cur.revision = self.revision;
                            let empty = matches!(&cur.target, PushTarget::Region { points, .. } if points.is_empty());
                            if empty {
                                self.push = None;
                                self.view.clicked_at = None;
                                *clicked = None;
                                return;
                            }
                            Some(cur)
                        }
                        _ => Some(Push {
                            target: PushTarget::Region { sketch: *sketch, points: vec![point] },
                            base: r.frame.at(r.inside()),
                            normal: r.frame.normal().normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0)),
                            outline: vec![loops_of(r)],
                            distance,
                            revision: self.revision,
                        }),
                    }
                }
                (PushTarget::Face(f), _) => Some(Push { target: t.clone(), base: v3(f.point), normal: v3(f.normal), outline: Vec::new(), distance, revision: self.revision }),
                _ => None,
            };
            if let Some(next) = next {
                // something new started: an old error has had its say
                if self.status.1 {
                    self.status = (String::new(), false);
                }
                self.push = Some(next);
                self.view.clicked_at = None;
                *clicked = None;
            }
        }
        // the arrow, the preview and the distance
        if let Some(push) = self.push.clone()
            && let Some(a) = self.arrow_on_screen(&push)
        {
            let d = parse_mm(&push.distance).unwrap_or(0.0);
            let cut = self.push_cuts(&push, d);
            let tint = if cut { style::pal().cut } else { style::pal().accent };
            if let PushTarget::Face(f) = &push.target {
                self.view.draw_face(painter, f, tint.gamma_multiply(0.35));
            }
            let offset = push.normal * d;
            for region in &push.outline {
                let holes = region.len() > 1;
                for (k, ring) in region.iter().enumerate() {
                    // project both ends of each wall together, so a point off screen drops the pair
                    let pairs: Vec<(egui::Pos2, egui::Pos2)> = ring.iter().filter_map(|p| Some((self.view.project(*p)?, self.view.project(*p + offset)?))).collect();
                    let base: Vec<egui::Pos2> = pairs.iter().map(|p| p.0).collect();
                    if k == 0 && !holes {
                        direct::fill_polygon(painter, &base, tint.gamma_multiply(0.25));
                    }
                    painter.add(egui::Shape::closed_line(base, egui::Stroke::new(2.0, tint)));
                    if d.abs() > 1e-9 {
                        painter.add(egui::Shape::closed_line(pairs.iter().map(|p| p.1).collect(), egui::Stroke::new(1.5, tint)));
                        let step = (pairs.len() / 8).max(1);
                        for (b, t) in pairs.iter().step_by(step) {
                            painter.line_segment([*b, *t], egui::Stroke::new(1.0, tint.gamma_multiply(0.7)));
                        }
                    }
                }
            }
            if let PushTarget::Face(f) = &push.target
                && d.abs() > 1e-9
            {
                // the face moved out (or in) by the distance
                for tri in self.view.face_triangles(f) {
                    let pts: Vec<egui::Pos2> = tri.iter().filter_map(|p| self.view.project(*p + offset)).collect();
                    if pts.len() == 3 {
                        painter.add(egui::Shape::convex_polygon(pts, tint.gamma_multiply(0.18), egui::Stroke::NONE));
                    }
                }
            }
            let hot = matches!(self.gesture, Some(Gesture::Arrow { .. })) || pos.is_some_and(|p| p.distance(a.handle) <= GRAB);
            if a.head_on {
                // looking along the arrow: no handle to drag, the bar says what to do
                painter.circle_stroke(a.base, 9.0, egui::Stroke::new(2.5, style::pal().accent));
                painter.circle_filled(a.base, 3.0, style::pal().accent);
            } else {
                // one handle only, at the arrow's head: where the face ends shows in the preview
                direct::arrow(painter, a.base, a.handle, hot);
            }
            let side = (a.handle - a.base).normalized();
            let n = if side.x.is_finite() { egui::vec2(-side.y, side.x) } else { egui::vec2(1.0, 0.0) };
            direct::label(painter, a.handle + n * 40.0, &push.distance, true);
        }
    }

    /// Size labels at the drawn lines, circles and arcs (a rectangle's two sides, not all four),
    /// remembered for taps.
    fn paint_dim_labels(&mut self, painter: &egui::Painter, f: Frame, shapes: &[direct::Shape], pos: Option<egui::Pos2>) {
        let mut shown: Vec<(usize, [f64; 2], f64)> = Vec::new();
        self.dim_tracks.clear();
        for hit in crate::sketch_pick::curves(&self.session) {
            let shape_ix = shapes.iter().position(|s| s.curves.contains(&hit.id)).unwrap_or(usize::MAX);
            let inner = shapes.get(shape_ix).map_or([0.0, 0.0], |s| s.center);
            let scr = |q: [f64; 2]| self.view.project(f.at(q));
            let hot = |r: egui::Rect| pos.is_some_and(|p| r.expand(4.0).contains(p));
            let rect = match hit.shape {
                Shape::Line { length } => {
                    let (a, b) = (hit.outline[0], hit.outline[hit.outline.len() - 1]);
                    let dir = [(b[0] - a[0]) / length.max(1e-12), (b[1] - a[1]) / length.max(1e-12)];
                    // a side parallel to one already labelled and as long: the same size again
                    if shown.iter().any(|(ix, d, l)| *ix == shape_ix && (d[0] * dir[1] - d[1] * dir[0]).abs() < 1e-6 && (l - length).abs() < 1e-6) {
                        continue;
                    }
                    let (Some(sa), Some(sb), Some(si)) = (scr(a), scr(b), scr(inner)) else { continue };
                    if sa.distance(sb) < 36.0 {
                        continue; // too short on screen for a label
                    }
                    shown.push((shape_ix, dir, length));
                    let text = fmt_mm(length);
                    let base = sa + (sb - sa) * 0.5;
                    let out = (direct::edge_label_at(sa, sb, si) - base).normalized();
                    let track = DimTrack::Line { base, out: if out.x.is_finite() { out } else { egui::vec2(0.0, -1.0) } };
                    let Some(at) = track.at(self.dim_offsets.get(&hit.id).copied().unwrap_or(0.0)) else { continue };
                    self.dim_tracks.insert(hit.id.clone(), track);
                    direct::label(painter, at, &text, hot(direct::label_rect(painter.ctx(), at, &text)))
                }
                Shape::Circle { .. } | Shape::Arc { .. } => {
                    let curve: Option<Vec<egui::Pos2>> = hit.outline.iter().map(|q| scr(*q)).collect();
                    let Some(curve) = curve else { continue };
                    let (text, default, middle) = match hit.shape {
                        Shape::Circle { diameter } => {
                            let n = curve.len().max(1) as f32;
                            (format!("Ø {}", fmt_mm(diameter)), 0.25, curve.iter().fold(egui::Vec2::ZERO, |a, p| a + p.to_vec2()) / n)
                        }
                        Shape::Arc { radius } => (format!("R {}", fmt_mm(radius)), 0.5, inner_on_screen(&hit, scr).unwrap_or(egui::Vec2::ZERO)),
                        Shape::Line { .. } => continue,
                    };
                    let track = DimTrack::Round { curve, middle: middle.to_pos2() };
                    let Some(at) = track.at(self.dim_offsets.get(&hit.id).copied().unwrap_or(default)) else { continue };
                    self.dim_tracks.insert(hit.id.clone(), track);
                    direct::label(painter, at, &text, hot(direct::label_rect(painter.ctx(), at, &text)))
                }
            };
            self.dim_labels.push((rect, hit));
        }
    }

    /// Moves the curves of a shape and says when that loosened ties to the rest of the sketch.
    pub(super) fn move_shape(&mut self, curves: &[String], delta: [f64; 2]) -> bool {
        self.repaint = 3;
        self.revision += 1;
        match self.session.execute("sketch.move", &json!({ "entities": curves, "translate": delta })) {
            Ok(r) => {
                let released = r["released"].as_array().map_or(0, Vec::len);
                self.status = if released > 0 {
                    (tf!("Form verschoben · {released} Bedingung(en) zum Rest der Skizze gelöst", "Shape moved · {released} constraint(s) to the rest of the sketch released"), false)
                } else {
                    (t!("Form verschoben", "Shape moved").into(), false)
                };
                self.view.stale = true;
                true
            }
            Err(e) => {
                self.status = (tf!("Verschieben fehlgeschlagen: {e}", "Moving failed: {e}"), true);
                false
            }
        }
    }

    /// Fills and outlines a sketch region (a region with holes only outlined).
    fn paint_region(&self, painter: &egui::Painter, r: &direct::Region, fill: egui::Color32, width: f32) {
        for (k, ring) in r.loops.iter().enumerate() {
            let pts: Vec<egui::Pos2> = ring.iter().filter_map(|q| self.view.project(r.frame.at(*q))).collect();
            if k == 0 && r.loops.len() == 1 {
                direct::fill_polygon(painter, &pts, fill);
            }
            painter.add(egui::Shape::closed_line(pts, egui::Stroke::new(width, style::pal().accent)));
        }
    }

    /// The frame of the open sketch (for drawing dimension labels).
    pub(super) fn sketch_frame(&self) -> Option<Frame> {
        View::sketch_frame(&self.session)
    }
}

/// An arc's centre on screen: where the normals at its ends and middle meet, found from three of
/// its points.
fn inner_on_screen(hit: &crate::sketch_pick::CurveHit, scr: impl Fn([f64; 2]) -> Option<egui::Pos2>) -> Option<egui::Vec2> {
    let n = hit.outline.len();
    let (a, b, c) = (hit.outline.first()?, hit.outline.get(n / 2)?, hit.outline.last()?);
    // the circle through three points, in sketch coordinates
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-12 {
        return None;
    }
    let sq = |p: &[f64; 2]| p[0] * p[0] + p[1] * p[1];
    let ux = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let uy = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    scr([ux, uy]).map(|p| p.to_vec2())
}
