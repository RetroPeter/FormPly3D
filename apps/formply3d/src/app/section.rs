//! Schnittansicht: cuts the model open on a plane that slides through it, square to the top,
//! the front or the side, or parallel to a flat face picked in the context menu. The cut is the
//! kernel's section, so it only changes the view, never the design.

use crate::i18n::Text;
use cad_record::Vec3;
use cad_view::vec::Vec3Ops;
use super::*;

/// The fixed directions: label and the axis the plane is square to.
const PLANES: [(Text, usize); 3] = [(Text::new("Oben", "Top"), 2), (Text::new("Vorne", "Front"), 1), (Text::new("Seite", "Side"), 0)];

/// Which way the plane faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Facing {
    /// One of [`PLANES`].
    Fixed(usize),
    /// Parallel to a face: its normal pointing into the part, and where the face lies along it.
    Face { normal: Vec3, at: f64 },
}

/// The open section: which way the plane faces, where it lies along its normal (normal · point),
/// which side is kept, and the model's extent (for the slider).
#[derive(Clone, Debug)]
pub(super) struct SectionUi {
    pub facing: Facing,
    pub at: f64,
    pub flip: bool,
    pub bbox: [(f64, f64); 3],
}

impl SectionUi {
    fn normal(&self) -> Vec3 {
        match self.facing {
            Facing::Fixed(i) => {
                let mut n = [0.0; 3];
                n[PLANES[i].1] = 1.0;
                Vec3::new(n[0], n[1], n[2])
            }
            Facing::Face { normal, .. } => normal,
        }
    }

    /// The slider's ends: the model's extent along the normal; for a face, from the face inwards.
    fn range(&self) -> (f64, f64) {
        let n = self.normal();
        let [x, y, z] = self.bbox;
        let along = [x.0, x.1].into_iter().flat_map(|a| [y.0, y.1].into_iter().flat_map(move |b| [z.0, z.1].map(|c| n.dot(Vec3::new(a, b, c)))));
        let (lo, hi) = along.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        match self.facing {
            Facing::Fixed(_) => (lo, hi),
            Facing::Face { at, .. } => (at.clamp(lo, hi), hi),
        }
    }

    /// Where the slider counts from: the world origin, or the face.
    fn zero(&self) -> f64 {
        match self.facing {
            Facing::Fixed(_) => 0.0,
            Facing::Face { at, .. } => at,
        }
    }

    fn middle(&self) -> f64 {
        let (lo, hi) = self.range();
        ((lo + hi) / 2.0 * 10.0).round() / 10.0
    }

    fn command(&self) -> Value {
        let (n, o) = (self.normal(), self.normal() * self.at);
        json!({ "plane": { "origin": [o.x, o.y, o.z], "normal": [n.x, n.y, n.z] }, "flip": self.flip })
    }

    /// Hide the side the camera is on, so the cut faces the viewer.
    fn face_viewer(&mut self, eye: Vec3) {
        self.flip = self.normal().dot(eye) < self.at;
    }
}

impl FormPlyApp {
    /// The model's extent along X, Y and Z.
    pub(super) fn model_range(&mut self) -> Option<[(f64, f64); 3]> {
        let m = self.session.execute("inspect.measure", &json!({})).ok()?;
        let mut r = [(f64::MAX, f64::MIN); 3];
        for b in m["bodies"].as_array()? {
            for (i, ax) in r.iter_mut().enumerate() {
                if let (Some(lo), Some(hi)) = (b["bbox"]["min"][i].as_f64(), b["bbox"]["max"][i].as_f64()) {
                    ax.0 = ax.0.min(lo);
                    ax.1 = ax.1.max(hi);
                }
            }
        }
        r.iter().all(|(lo, hi)| lo <= hi).then_some(r)
    }

    /// Runs a section command: it only changes the view, so selections made for other tools
    /// (kept per design revision) stay.
    fn section_run(&mut self, params: Value, ok: &str) -> bool {
        match self.session.execute("inspect.section", &params) {
            Ok(_) => {
                self.status = (ok.to_string(), false);
                self.view.stale = true;
                self.repaint = 3;
                true
            }
            Err(e) => {
                self.status = (tf!("{ok} fehlgeschlagen: {e}", "{ok} failed: {e}"), true);
                false
            }
        }
    }

    /// The bar's state from the kernel's section (after an undo or redo it may differ).
    fn section_from_kernel(&mut self) {
        let Some(p) = self.session.section.first().cloned() else {
            self.section = None;
            return;
        };
        let kept = self.section.as_ref().map(|s| s.facing);
        let Some(bbox) = self.section.as_ref().map(|s| s.bbox).or_else(|| self.model_range()) else { return };
        // the kernel keeps the normal turned round when the other side is shown
        let (facing, flip) = match kept {
            Some(f @ Facing::Face { normal, .. }) if normal.cross(p.normal).len() < 1e-9 => (f, normal.dot(p.normal) < 0.0),
            _ => {
                let n = [p.normal.x, p.normal.y, p.normal.z];
                let axis = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(1);
                let Some(i) = PLANES.iter().position(|(_, a)| *a == axis) else { return };
                (Facing::Fixed(i), n[axis] < 0.0)
            }
        };
        let mut sec = SectionUi { facing, at: 0.0, flip, bbox };
        sec.at = (sec.normal().dot(p.origin) * 10.0).round() / 10.0;
        self.section = Some(sec);
    }

    /// Turns the section on with `sec` (placed in the middle, cut facing the viewer).
    fn section_start(&mut self, mut sec: SectionUi) {
        sec.at = sec.middle();
        sec.face_viewer(self.view.cam.eye());
        if self.section_run(sec.command(), t!("Schnitt an", "Section on")) {
            self.section = Some(sec);
        }
    }

    /// The Schnitt button: on (through the model's middle, seen from the front) or off.
    pub(super) fn toggle_section(&mut self) {
        if self.section.take().is_some() {
            self.section_run(json!({ "clear": true }), t!("Schnitt aus", "Section off"));
            return;
        }
        let Some(bbox) = self.model_range() else {
            self.status = (t!("Für einen Schnitt braucht es einen Körper", "A section needs a body").into(), true);
            return;
        };
        self.section_start(SectionUi { facing: Facing::Fixed(1), at: 0.0, flip: false, bbox });
    }

    /// From the context menu: a section parallel to a flat face, moving into the part from it.
    pub(super) fn section_on_face(&mut self, face: &FacePick) {
        let Some(bbox) = self.section.as_ref().map(|s| s.bbox).or_else(|| self.model_range()) else { return };
        let Some(normal) = (Vec3::new(face.normal[0], face.normal[1], face.normal[2]) * -1.0).normalized() else { return };
        let at = normal.dot(Vec3::new(face.point[0], face.point[1], face.point[2]));
        self.section_start(SectionUi { facing: Facing::Face { normal, at }, at: 0.0, flip: false, bbox });
    }

    /// Top centre while the section is on: direction, position and side.
    pub(super) fn section_bar(&mut self, ctx: &egui::Context) {
        // undone, redone or cleared elsewhere: the bar follows the kernel's section
        if !self.section_dragging && self.section_seen != self.revision {
            self.section_seen = self.revision;
            self.section_from_kernel();
        }
        let Some(mut sec) = self.section.clone() else { return };
        let eye = self.view.cam.eye();
        let mut apply = false;
        let mut live = false;
        let mut close = false;
        // between the rails, wrapping where that room is narrow
        let screen = ctx.content_rect();
        let (left, right) = style::rails(ctx);
        let room = (right - left - 2.0 * 14.0).max(240.0);
        egui::Area::new(egui::Id::unique("sectionbar")).anchor(egui::Align2::CENTER_TOP, [(left + right) / 2.0 - screen.center().x, 68.0]).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(14, 6)).show(ui, |ui| {
                ui.set_max_width(room);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(t!("Schnitt", "Section")).strong().color(style::pal().accent));
                    for (i, (label, _)) in PLANES.iter().enumerate() {
                        if ui.add(egui::Button::new(*label).selected(sec.facing == Facing::Fixed(i))).clicked() && sec.facing != Facing::Fixed(i) {
                            sec.facing = Facing::Fixed(i);
                            sec.at = sec.middle();
                            sec.face_viewer(eye);
                            apply = true;
                        }
                    }
                    if matches!(sec.facing, Facing::Face { .. }) {
                        let _ = ui.add(egui::Button::new(t!("Fläche", "Face")).selected(true)).on_hover_text(t!("Parallel zur gewählten Fläche; 0 mm liegt auf ihr", "Parallel to the picked face; 0 mm lies on it"));
                    }
                    // narrow (an iPad held upright): the slider on a row of its own
                    let narrow = room < 560.0;
                    if narrow {
                        ui.end_row();
                    } else {
                        ui.separator();
                    }
                    let (lo, hi) = sec.range();
                    let zero = sec.zero();
                    let mut shown = sec.at - zero;
                    ui.spacing_mut().slider_width = if narrow { (room - 110.0).clamp(120.0, 200.0) } else { 200.0 };
                    let r = ui.add(egui::Slider::new(&mut shown, lo - zero..=hi - zero).step_by(0.1).suffix(" mm").custom_formatter(|v, _| format!("{:.1}", if v.abs() < 0.05 { 0.0 } else { v }).replace('.', ",")).custom_parser(|s| s.replace(',', ".").trim_end_matches("mm").trim().parse().ok()));
                    sec.at = shown + zero;
                    if r.dragged() {
                        live = true;
                    } else if r.changed() || r.drag_stopped() {
                        apply = true;
                    }
                    if narrow {
                        ui.end_row();
                    }
                    if ui.checkbox(&mut sec.flip, t!("Andere Seite", "Other side")).changed() {
                        apply = true;
                    }
                    close = ui.button(t!("Schnitt aus", "Section off")).clicked();
                });
            });
        });
        self.section_dragging = live;
        if close {
            self.section = Some(sec);
            self.toggle_section();
            return;
        }
        if live {
            // while sliding, move the plane in place (no undo step each time); the command follows on release
            let origin = sec.normal() * sec.at;
            for p in &mut self.session.section {
                p.origin = origin;
            }
            self.view.stale = true;
        }
        if apply {
            self.section_run(sec.command(), &tf!("Schnitt bei {}", "Section at {}", fmt_mm(sec.at - sec.zero())));
        }
        self.section = Some(sec);
    }
}
