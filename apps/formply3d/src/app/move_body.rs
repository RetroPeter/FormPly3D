//! Moving and turning a body (Bewegen): tap a body, then drag one of the three arrows to slide
//! it along X, Y or Z, or one of the three rings to turn it about that axis; or type the values.
//! The result shows as a live preview and is applied with Anwenden as one `solid.move`.

use super::*;
use crate::direct;
use cad_record::Vec3;
use cad_view::vec::Vec3Ops;

const AXIS_COLOR: [egui::Color32; 3] = [egui::Color32::from_rgb(0xE5, 0x48, 0x4D), egui::Color32::from_rgb(0x30, 0xA4, 0x6C), egui::Color32::from_rgb(0x3E, 0x63, 0xDD)];
const AXIS_NAME: [&str; 3] = ["X", "Y", "Z"];
/// Arrow length and ring radius on screen, in points.
const ARROW: f32 = 95.0;
const RING: f32 = 70.0;
/// Turns snap to this many degrees while dragging a ring.
const ANGLE_STEP: f64 = 5.0;

/// The gizmo on screen: its middle, the arrow tips and the rings.
type GizmoShape = (egui::Pos2, [Option<egui::Pos2>; 3], [Vec<egui::Pos2>; 3]);

fn axis(i: usize) -> Vec3 {
    match i {
        0 => Vec3::new(1.0, 0.0, 0.0),
        1 => Vec3::new(0.0, 1.0, 0.0),
        _ => Vec3::new(0.0, 0.0, 1.0),
    }
}

/// Two directions spanning the plane a ring about axis `i` lies in.
fn ring_basis(i: usize) -> (Vec3, Vec3) {
    match i {
        0 => (axis(1), axis(2)),
        1 => (axis(2), axis(0)),
        _ => (axis(0), axis(1)),
    }
}

/// A body being moved: which, where its middle is, and the move so far (as typed).
#[derive(Clone, Debug)]
pub(super) struct BodyMove {
    pub body: String,
    pub center: Vec3,
    pub offset: [String; 3],
    /// The axis the body turns about, and by how much (degrees, as typed).
    pub turn_axis: usize,
    pub angle: String,
    pub copy: bool,
    pub revision: u64,
}

/// Bewegen: the body picked, and a drag on its gizmo.
#[derive(Default)]
pub(super) struct MoveState {
    pub body: Option<BodyMove>,
    pub drag: Option<GizmoDrag>,
}

impl BodyMove {
    /// A body to move from where it is now.
    pub(super) fn new(body: String, center: Vec3, revision: u64) -> Self {
        BodyMove { body, center, offset: [0, 1, 2].map(|_| fmt_mm(0.0)), turn_axis: 2, angle: "0".into(), copy: false, revision }
    }
}

/// A drag on the gizmo, until released.
#[derive(Clone, Copy, Debug)]
pub(super) enum GizmoDrag {
    /// Along an arrow: where on the axis the press was, and the offset then.
    Arrow { axis: usize, grab: f64, base: f64 },
    /// Round a ring: the pointer's angle at the press, and the turn then.
    Ring { axis: usize, grab: f64, base: f64 },
}

impl BodyMove {
    fn offset_mm(&self) -> [f64; 3] {
        [0, 1, 2].map(|i| parse_mm(&self.offset[i]).unwrap_or(0.0))
    }

    fn angle_deg(&self) -> f64 {
        self.angle.trim().trim_end_matches('°').trim().replace(',', ".").parse::<f64>().unwrap_or(0.0)
    }

    /// Where the gizmo sits: the body's middle, moved.
    fn moved_center(&self) -> Vec3 {
        let o = self.offset_mm();
        self.center + Vec3::new(o[0], o[1], o[2])
    }

    /// The `solid.move` that does it, or None while nothing would change.
    pub fn command(&self) -> Option<Value> {
        let o = self.offset_mm();
        let a = self.angle_deg();
        if o.iter().all(|v| v.abs() < 1e-9) && a.abs() < 1e-9 && !self.copy {
            return None;
        }
        let mut p = json!({ "bodies": [self.body], "translate": o });
        if a.abs() > 1e-9 {
            let ax = axis(self.turn_axis);
            p["axis"] = json!([ax.x, ax.y, ax.z]);
            p["angle"] = json!(format!("{a} deg"));
            p["origin"] = json!([self.center.x, self.center.y, self.center.z]);
        }
        if self.copy {
            p["copy"] = json!(true);
        }
        Some(p)
    }
}

impl FormPlyApp {
    /// Starts or ends the Bewegen tool.
    pub(super) fn toggle_move_tool(&mut self) {
        if matches!(self.mode, Mode::Move(_)) {
            self.end_mode();
        } else {
            self.set_mode(Mode::Move(MoveState::default()));
        }
    }

    /// Bewegen on the body under `at`, its arrows and rings shown at once.
    pub(super) fn move_body_at(&mut self, at: egui::Pos2) {
        let Some((body, center)) = self.body_at(at) else { return };
        if !matches!(self.mode, Mode::Move(_)) {
            self.set_mode(Mode::Move(MoveState::default()));
        }
        let revision = self.revision;
        self.set_body_move(Some(BodyMove::new(body, center, revision)));
    }

    fn move_state(&self) -> Option<&MoveState> {
        match &self.mode {
            Mode::Move(m) => Some(m),
            _ => None,
        }
    }

    fn move_state_mut(&mut self) -> Option<&mut MoveState> {
        match &mut self.mode {
            Mode::Move(m) => Some(m),
            _ => None,
        }
    }

    /// The body being moved, while Bewegen is on and one is picked.
    pub(super) fn body_move(&self) -> Option<&BodyMove> {
        self.move_state().and_then(|m| m.body.as_ref())
    }

    /// Picks the body to move (or none), while Bewegen is on.
    pub(super) fn set_body_move(&mut self, body: Option<BodyMove>) {
        if let Some(m) = self.move_state_mut() {
            m.body = body;
        }
    }

    fn gizmo_drag(&self) -> Option<GizmoDrag> {
        self.move_state().and_then(|m| m.drag)
    }

    fn set_gizmo_drag(&mut self, drag: Option<GizmoDrag>) {
        if let Some(m) = self.move_state_mut() {
            m.drag = drag;
        }
    }

    /// The body under a screen position, and its middle.
    pub(super) fn body_at(&mut self, at: egui::Pos2) -> Option<(String, Vec3)> {
        let body = self.body_name_at(at)?;
        let center = self.body_center(&body)?;
        Some((body, center))
    }

    /// The name of the body under a screen position.
    pub(super) fn body_name_at(&mut self, at: egui::Pos2) -> Option<String> {
        let (o, d) = self.view.ray(at);
        let hit = self.session.execute("view.pick", &json!({ "rays": [{ "origin": [o.x, o.y, o.z], "dir": [d.x, d.y, d.z] }] })).ok()?;
        hit["hits"][0]["body"].as_str().map(str::to_string)
    }

    /// The middle of a body's bounding box.
    fn body_center(&mut self, body: &str) -> Option<Vec3> {
        let (lo, hi) = self.body_bbox(body)?;
        Some((lo + hi) * 0.5)
    }

    /// A body's bounding box: lowest and highest corner.
    pub(super) fn body_bbox(&mut self, body: &str) -> Option<(Vec3, Vec3)> {
        let m = self.session.execute("inspect.measure", &json!({ "bodies": [body] })).ok()?;
        let bb = &m["bodies"][0]["bbox"];
        let v = |k: &str| Some(Vec3::new(bb[k][0].as_f64()?, bb[k][1].as_f64()?, bb[k][2].as_f64()?));
        Some((v("min")?, v("max")?))
    }

    /// The gizmo's handles on screen: per axis the arrow's tip, and the ring as a polyline.
    fn gizmo_shape(&self, m: &BodyMove) -> Option<GizmoShape> {
        let c = m.moved_center();
        let sc = self.view.project(c)?;
        let mm = self.view.mm_per_point();
        let tips = [0, 1, 2].map(|i| self.view.project(c + axis(i) * (f64::from(ARROW) * mm)));
        let rings = [0, 1, 2].map(|i| {
            let (u, v) = ring_basis(i);
            let r = f64::from(RING) * mm;
            (0..=48).filter_map(|k| {
                let t = f64::from(k) / 48.0 * std::f64::consts::TAU;
                self.view.project(c + u * (r * t.cos()) + v * (r * t.sin()))
            })
            .collect()
        });
        Some((sc, tips, rings))
    }

    /// The pointer's angle round a ring's axis, in degrees.
    fn ring_angle(&self, m: &BodyMove, i: usize, pos: egui::Pos2) -> Option<f64> {
        let (o, d) = self.view.ray(pos);
        let c = m.moved_center();
        let n = axis(i);
        let denom = d.dot(n);
        if denom.abs() < 1e-9 {
            return None;
        }
        let t = (c - o).dot(n) / denom;
        let rel = o + d * t - c;
        let (u, v) = ring_basis(i);
        Some(rel.dot(v).atan2(rel.dot(u)).to_degrees())
    }

    /// A press on an arrow or a ring starts a drag (called before the view handles the pointer).
    pub(super) fn gizmo_press(&mut self, ctx: &egui::Context) {
        if self.move_state().is_none() {
            return;
        }
        let (pressed, pos, touches) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.interact_pos(), i.multi_touch().map_or(0, |t| t.num_touches)));
        let (true, Some(pos), Some(mut m)) = (pressed, pos, self.body_move().cloned()) else { return };
        // only presses on the view itself (not on a bar or panel over it), with one finger
        let on_view = ctx.layer_id_at(pos).is_none_or(|l| l.order == egui::Order::Background) && self.view.rect.contains(pos) && !self.view.on_cube(pos);
        if !on_view || touches > 1 {
            return;
        }
        let Some((sc, tips, rings)) = self.gizmo_shape(&m) else { return };
        for (i, tip) in tips.iter().enumerate() {
            if let Some(tip) = *tip
                && (tip.distance(pos) <= direct_ui::GRAB || seg_distance(pos, sc, tip) <= 6.0)
                && let Some(t) = direct::closest_on_line(m.moved_center(), axis(i), self.view.ray(pos).0, self.view.ray(pos).1)
            {
                self.set_gizmo_drag(Some(GizmoDrag::Arrow { axis: i, grab: t, base: m.offset_mm()[i] }));
                return;
            }
        }
        for (i, ring) in rings.iter().enumerate() {
            if !ring.windows(2).any(|w| seg_distance(pos, w[0], w[1]) <= 8.0) {
                continue;
            }
            // a turn about another axis is waiting: it is applied first, so it is not lost
            if m.turn_axis != i && m.angle_deg().abs() > 1e-9 {
                let Some(p) = m.command() else { return };
                if !self.run("solid.move", p, &tf!("{} bewegt", "{} moved", feature_name(&m.body))) {
                    return;
                }
                let Some(center) = self.body_center(&m.body) else {
                    self.set_body_move(None);
                    return;
                };
                m = BodyMove { turn_axis: i, ..BodyMove::new(m.body.clone(), center, self.revision) };
                self.set_body_move(Some(m.clone()));
            }
            if let Some(a) = self.ring_angle(&m, i, pos) {
                let base = if m.turn_axis == i { m.angle_deg() } else { 0.0 };
                self.set_gizmo_drag(Some(GizmoDrag::Ring { axis: i, grab: a, base }));
                return;
            }
        }
    }

    pub(super) fn gizmo_dragging(&self) -> bool {
        self.gizmo_drag().is_some()
    }

    /// After the view: the drag, a tap on a body, and the gizmo itself.
    pub(super) fn gizmo_after(&mut self, ctx: &egui::Context, painter: &egui::Painter) {
        if self.move_state().is_none() {
            return;
        }
        if self.body_move().is_some_and(|m| m.revision != self.revision) {
            self.set_body_move(None);
        }
        let (down, pos, origin) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos(), i.pointer.press_origin()));
        // a plain click on a handle changes nothing: the value follows only once the pointer moves
        let moved = origin.zip(pos).is_some_and(|(o, p)| o.distance(p) > 3.0);
        if let (Some(drag), Some(pos), Some(m), true) = (self.gizmo_drag(), pos, self.body_move().cloned(), moved) {
            match drag {
                GizmoDrag::Arrow { axis: i, grab, base } => {
                    // the line through where the gizmo was when the drag began
                    let mut start = m.moved_center();
                    let o = m.offset_mm();
                    start -= axis(i) * (o[i] - base);
                    if let Some(t) = direct::closest_on_line(start, axis(i), self.view.ray(pos).0, self.view.ray(pos).1) {
                        let v = self.snap_length(base + t - grab);
                        if let Some(bm) = self.move_state_mut().and_then(|s| s.body.as_mut()) {
                            bm.offset[i] = fmt_mm(v);
                        }
                    }
                }
                GizmoDrag::Ring { axis: i, grab, base } => {
                    if let Some(a) = self.ring_angle(&m, i, pos) {
                        let mut d = a - grab;
                        while d > 180.0 {
                            d -= 360.0;
                        }
                        while d < -180.0 {
                            d += 360.0;
                        }
                        let v = ((base + d) / ANGLE_STEP).round() * ANGLE_STEP;
                        if let Some(bm) = self.move_state_mut().and_then(|s| s.body.as_mut()) {
                            bm.turn_axis = i;
                            bm.angle = format!("{v}");
                        }
                    }
                }
            }
        }
        if !down && self.move_state_mut().and_then(|m| m.drag.take()).is_some() {
            self.view.clicked_at = None;
            // a click on a handle is no tap on empty space
            self.empty_tap = false;
        }
        // a tap on a body picks it
        if self.gizmo_drag().is_none()
            && let Some(at) = self.view.clicked_at.take()
            && let Some((body, center)) = self.body_at(at)
            && self.body_move().is_none_or(|m| m.body != body)
        {
            self.set_body_move(Some(BodyMove::new(body, center, self.revision)));
        }
        // the gizmo
        let Some(m) = self.body_move().cloned() else { return };
        let Some((sc, tips, rings)) = self.gizmo_shape(&m) else { return };
        let active = self.gizmo_drag();
        for (i, ring) in rings.iter().enumerate() {
            let hot = matches!(active, Some(GizmoDrag::Ring { axis, .. }) if axis == i);
            painter.add(egui::Shape::line(ring.clone(), egui::Stroke::new(if hot { 3.5 } else { 2.0 }, AXIS_COLOR[i].gamma_multiply(if hot { 1.0 } else { 0.75 }))));
        }
        for i in 0..3 {
            if let Some(tip) = tips[i] {
                let hot = matches!(active, Some(GizmoDrag::Arrow { axis, .. }) if axis == i) || pos.is_some_and(|p| p.distance(tip) <= direct_ui::GRAB);
                painter.line_segment([sc, tip], egui::Stroke::new(if hot { 4.0 } else { 3.0 }, AXIS_COLOR[i]));
                painter.circle_filled(tip, if hot { 9.0 } else { 7.0 }, AXIS_COLOR[i]);
                painter.text(tip, egui::Align2::CENTER_CENTER, AXIS_NAME[i], egui::FontId::proportional(10.0), egui::Color32::WHITE);
            }
        }
        painter.circle_filled(sc, 5.0, egui::Color32::WHITE);
        painter.circle_stroke(sc, 5.0, egui::Stroke::new(2.0, style::pal().text));
        if active.is_some() {
            let o = m.offset_mm();
            let text = match active {
                Some(GizmoDrag::Ring { .. }) => tf!("{} um {}", "{} by {}", fmt_angle(m.angle_deg()), AXIS_NAME[m.turn_axis]),
                _ => format!("X {} · Y {} · Z {}", fmt_mm(o[0]), fmt_mm(o[1]), fmt_mm(o[2])),
            };
            direct::label(painter, sc + egui::vec2(0.0, -RING - 26.0), &text, true);
        }
    }

    /// Bottom centre while Bewegen is on.
    pub(super) fn body_move_bar(&mut self, ctx: &egui::Context) {
        if self.move_state().is_none() {
            return;
        }
        let mut apply = false;
        let mut cancel = false;
        let mut m = self.body_move().cloned();
        let (_, pressed) = style::tool_bar(ctx, "bodymovebar", |ui, buttons| {
            match m.as_mut() {
                None => {
                    ui.label(egui::RichText::new(t!("Bewegen/Drehen: Körper antippen", "Move: tap a body")).strong());
                }
                Some(m) => {
                    ui.label(egui::RichText::new(feature_name(&m.body)).strong().color(style::pal().accent));
                    ui.separator();
                    style::dim(ui, t!("Verschieben", "Move"));
                    for i in 0..3 {
                        ui.label(egui::RichText::new(AXIS_NAME[i]).color(AXIS_COLOR[i]).strong());
                        let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut m.offset[i]).desired_width(74.0));
                        apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    }
                    ui.separator();
                    // the angle first, then its axis: no axis button sits right before a field
                    style::dim(ui, t!("Drehen", "Turn"));
                    let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut m.angle).desired_width(44.0));
                    apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.label("°");
                    style::dim(ui, t!("um", "about"));
                    for i in 0..3 {
                        let on = m.turn_axis == i;
                        let text = egui::RichText::new(AXIS_NAME[i]).strong().color(if on { egui::Color32::WHITE } else { AXIS_COLOR[i] });
                        if ui.add(egui::Button::new(text).fill(if on { AXIS_COLOR[i] } else { style::pal().panel_soft }).corner_radius(8.0).min_size(egui::vec2(24.0, 22.0))).clicked() {
                            m.turn_axis = i;
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut m.copy, t!("Kopie", "Copy"));
                    ui.add(egui::Label::new(egui::RichText::new(t!("Pfeile und Ringe ziehen", "Drag arrows and rings")).size(11.0).color(style::pal().text_dim)).extend());
                    buttons.main(t!("Fertig", "Done"), true);
                }
            }
            buttons.cancel(t!("Abbrechen", "Cancel"));
        });
        apply |= pressed.main;
        cancel |= pressed.cancel;
        // a tap on empty space: Fertig when the body was moved, else just close
        if std::mem::take(&mut self.empty_tap) {
            if m.as_ref().and_then(BodyMove::command).is_some() {
                apply = true;
            } else {
                cancel = true;
            }
        }
        if self.body_move().is_some() {
            self.set_body_move(m);
        }
        if cancel {
            self.toggle_move_tool();
            return;
        }
        if apply && let Some(p) = self.body_move().and_then(BodyMove::command) {
            let name = self.body_move().map(|m| m.body.clone()).unwrap_or_default();
            if self.run("solid.move", p, &tf!("{} bewegt", "{} moved", feature_name(&name))) {
                // Fertig: the tool closes
                self.toggle_move_tool();
            }
        }
    }
}

fn fmt_angle(a: f64) -> String {
    format!("{}°", (a * 10.0).round() / 10.0).replace('.', ",")
}

fn seg_distance(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    let t = if l2 > 0.0 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}
