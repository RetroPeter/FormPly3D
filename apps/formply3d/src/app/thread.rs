//! Gewinde: tap a round face (a shaft or a hole), pick the size, and the thread is cut into the
//! body, modelled so that it prints. The size can be left to the kernel (a 12 mm hole is M12,
//! a 10 mm shaft M10), chosen from the common metric sizes, or typed (M8x1, Tr20x4, G 1/2 …).

use super::*;
use crate::viewport::FacePick;

/// The sizes offered besides Automatisch and a typed one.
const SIZES: [&str; 12] = ["M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10", "M12", "M16", "M20", "M24"];

/// The round face picked and how to thread it.
#[derive(Clone, Debug)]
pub(super) struct ThreadSel {
    pub face: FacePick,
    /// 0: Automatisch, 1..=SIZES.len(): that size, past it: the typed designation.
    pub size: usize,
    pub typed: String,
    /// Empty: the whole face; else the length in mm from the free end.
    pub length: String,
    pub left: bool,
    /// The two ends of the face along its axis (on the line through the tapped point), with a
    /// name each, and which one the thread starts from (None: the kernel's choice, the free end).
    pub ends: Option<[([f64; 3], &'static str); 2]>,
    pub start: Option<usize>,
    pub revision: u64,
}

/// The two ends of a round face: the axis is across the normals of its triangles; the ends lie
/// on the line along it through the tapped point, at the face's extent.
pub(super) fn face_ends(tris: &[[cad_record::Vec3; 3]], at: [f64; 3]) -> Option<[([f64; 3], &'static str); 2]> {
    use cad_view::vec::Vec3Ops;
    let normals: Vec<cad_record::Vec3> = tris.iter().filter_map(|t| (t[1] - t[0]).cross(t[2] - t[0]).normalized()).collect();
    let first = *normals.first()?;
    // the normal furthest from the first one spans the cross-section with it
    let other = normals.iter().copied().min_by(|a, b| a.dot(first).abs().total_cmp(&b.dot(first).abs()))?;
    let axis = first.cross(other).normalized()?;
    let p = cad_record::Vec3::new(at[0], at[1], at[2]);
    let ts = tris.iter().flatten().map(|v| (*v - p).dot(axis));
    let (lo, hi) = ts.fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t), b.max(t)));
    if hi - lo < 1e-6 {
        return None;
    }
    let end = |t: f64| {
        let q = p + axis * t;
        [q.x, q.y, q.z]
    };
    // name the ends by the world axis the face runs along most
    let a = [axis.x, axis.y, axis.z];
    let k = (0..3).max_by(|i, j| a[*i].abs().total_cmp(&a[*j].abs())).unwrap_or(2);
    let (neg, pos) = [(t!("links", "left"), t!("rechts", "right")), (t!("vorne", "front"), t!("hinten", "back")), (t!("unten", "bottom"), t!("oben", "top"))][k];
    let (n_lo, n_hi) = if a[k] >= 0.0 { (neg, pos) } else { (pos, neg) };
    Some([(end(lo), n_lo), (end(hi), n_hi)])
}

impl ThreadSel {
    fn designation(&self) -> Option<String> {
        match self.size {
            0 => None,
            i if i <= SIZES.len() => Some(SIZES[i - 1].to_string()),
            _ => Some(self.typed.trim().to_string()).filter(|t| !t.is_empty()),
        }
    }

    /// The `solid.thread` that cuts it.
    pub fn command(&self) -> Option<Value> {
        let mut p = json!({ "face": self.face.point, "modeled": true });
        if let Some(d) = self.designation() {
            p["designation"] = json!(d);
        } else if self.size > SIZES.len() {
            // a typed size still empty: nothing to show yet
            return None;
        }
        if !self.length.trim().is_empty() {
            p["length"] = json!(format!("{} mm", parse_mm(&self.length).filter(|v| *v > 0.0)?));
        }
        if self.left {
            p["hand"] = json!("left");
        }
        if let (Some(i), Some(ends)) = (self.start, self.ends) {
            p["from"] = json!(ends[i.min(1)].0);
        }
        Some(p)
    }
}

impl FormPlyApp {
    /// Starts or ends the Gewinde tool.
    pub(super) fn toggle_thread_tool(&mut self) {
        if matches!(self.mode, Mode::Thread(_)) {
            self.end_mode();
        } else {
            self.set_mode(Mode::Thread(None));
        }
    }

    /// The round face picked, while Gewinde is on and one is.
    fn thread_sel(&self) -> Option<&ThreadSel> {
        match &self.mode {
            Mode::Thread(t) => t.as_ref(),
            _ => None,
        }
    }

    /// Sets the face picked, while Gewinde is on.
    fn set_thread_sel(&mut self, sel: Option<ThreadSel>) {
        if let Mode::Thread(t) = &mut self.mode {
            *t = sel;
        }
    }

    /// The thread to preview, while one is set up.
    pub(super) fn thread_command(&self) -> Option<(&'static str, Value)> {
        let t = self.thread_sel().filter(|t| t.revision == self.revision)?;
        t.command().map(|p| ("solid.thread", p))
    }

    /// After the view: a tap picks the round face, which is then tinted.
    pub(super) fn thread_after(&mut self, painter: &egui::Painter) {
        if !matches!(self.mode, Mode::Thread(_)) {
            return;
        }
        if self.thread_sel().is_some_and(|t| t.revision != self.revision) {
            self.set_thread_sel(None);
        }
        if let Some(at) = self.view.clicked_at.take()
            && let Some(face) = self.view.face_at(at)
        {
            if self.view.face_is_planar(&face) {
                self.status = (t!("Bitte eine runde Fläche antippen: eine Welle oder eine Bohrung", "Please tap a round face: a shaft or a hole").into(), true);
            } else {
                let keep = self.thread_sel().cloned();
                let ends = face_ends(&self.view.face_triangles(&face), face.point);
                self.set_thread_sel(Some(ThreadSel {
                    face,
                    size: keep.as_ref().map_or(0, |t| t.size),
                    typed: keep.as_ref().map(|t| t.typed.clone()).unwrap_or_default(),
                    length: keep.as_ref().map(|t| t.length.clone()).unwrap_or_default(),
                    left: keep.as_ref().is_some_and(|t| t.left),
                    ends,
                    start: None,
                    revision: self.revision,
                }));
            }
        }
        // the picked face, faintly, until the preview shows the thread itself
        if let Some(t) = self.thread_sel()
            && !self.live.showing()
        {
            for tri in self.view.face_triangles(&t.face) {
                let pts: Vec<egui::Pos2> = tri.iter().filter_map(|p| self.view.project(*p)).collect();
                if pts.len() == 3 {
                    painter.add(egui::Shape::convex_polygon(pts, style::pal().accent.gamma_multiply(0.22), egui::Stroke::NONE));
                }
            }
        }
    }

    /// Bottom centre while Gewinde is on.
    pub(super) fn thread_bar(&mut self, ctx: &egui::Context) {
        if !matches!(self.mode, Mode::Thread(_)) {
            return;
        }
        let mut apply = false;
        let mut close = false;
        let mut sel = self.thread_sel().cloned();
        let (_, pressed) = style::tool_bar(ctx, "threadbar", |ui, buttons| {
            match sel.as_mut() {
                None => {
                    ui.label(egui::RichText::new(t!("Gewinde: Welle oder Bohrung antippen", "Thread: tap a shaft or hole")).strong());
                }
                Some(t) => {
                    ui.label(egui::RichText::new(t!("Gewinde", "Thread")).strong().color(style::pal().accent));
                    let names: Vec<&str> = std::iter::once(t!("Automatisch", "Automatic")).chain(SIZES).chain(std::iter::once(t!("Eigenes …", "Custom …"))).collect();
                    combo(ui, "threadsize", &mut t.size, &names);
                    if t.size > SIZES.len() {
                        let e = ui.add(egui::TextEdit::singleline(&mut t.typed).desired_width(80.0).hint_text("M8x1, G 1/2"));
                        apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    }
                    ui.separator();
                    style::dim(ui, t!("Länge", "Length"));
                    let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut t.length).desired_width(64.0).hint_text(t!("ganz", "whole")));
                    apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.checkbox(&mut t.left, t!("Linksgewinde", "Left-hand"));
                    if let Some(ends) = t.ends {
                        style::dim(ui, t!("Anfang", "Start"));
                        let mut idx = t.start.map_or(0, |i| i + 1);
                        let names = [t!("automatisch", "automatic"), ends[0].1, ends[1].1];
                        let before = idx;
                        combo(ui, "threadstart", &mut idx, &names);
                        if idx != before {
                            t.start = idx.checked_sub(1);
                        }
                    }
                    if t.command().is_some() {
                        self.live_preview_label(ui);
                        buttons.main(t!("Fertig", "Done"), true);
                    }
                }
            }
            buttons.cancel(t!("Abbrechen", "Cancel"));
        });
        apply |= pressed.main;
        close |= pressed.cancel;
        // a tap on empty space: Fertig when a face is picked, else just close
        if std::mem::take(&mut self.empty_tap) {
            if sel.as_ref().and_then(ThreadSel::command).is_some() {
                apply = true;
            } else {
                close = true;
            }
        }
        if self.thread_sel().is_some() {
            self.set_thread_sel(sel);
        }
        if close {
            self.toggle_thread_tool();
            return;
        }
        if apply && let Some(p) = self.thread_sel().and_then(ThreadSel::command) {
            // the status reads "Gewinde M8" when it worked and "Gewinde M8 fehlgeschlagen: …" when not
            let what = self.thread_sel().and_then(ThreadSel::designation).map_or_else(|| t!("Gewinde", "Thread").to_string(), |d| tf!("Gewinde {d}", "Thread {d}"));
            self.run_heavy("solid.thread", p, &what, |_| {});
            self.toggle_thread_tool();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_follows_the_choices() {
        let face = FacePick { point: [1.0, 2.0, 3.0], normal: [1.0, 0.0, 0.0], mesh: 0, face: 0 };
        let mut t = ThreadSel { face, size: 0, typed: String::new(), length: String::new(), left: false, ends: None, start: None, revision: 0 };
        assert_eq!(t.command(), Some(json!({ "face": [1.0, 2.0, 3.0], "modeled": true })));
        t.size = 7;
        t.length = "12".into();
        t.left = true;
        assert_eq!(t.command(), Some(json!({ "face": [1.0, 2.0, 3.0], "modeled": true, "designation": "M8", "length": "12 mm", "hand": "left" })));
        t.size = SIZES.len() + 1;
        assert_eq!(t.command(), None);
        t.typed = "M8x1".into();
        assert_eq!(t.command().map(|p| p["designation"].clone()), Some(json!("M8x1")));
    }
}

#[cfg(test)]
mod end_tests {
    use super::*;
    use cad_record::Vec3;

    #[test]
    fn the_ends_of_a_standing_cylinder_are_top_and_bottom() {
        // a coarse cylinder r5 from z 0 to 20, as triangles
        let n = 12;
        let at = |k: usize, z: f64| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            Vec3::new(5.0 * a.cos(), 5.0 * a.sin(), z)
        };
        let tris: Vec<[Vec3; 3]> = (0..n).flat_map(|k| [[at(k, 0.0), at(k + 1, 0.0), at(k + 1, 20.0)], [at(k, 0.0), at(k + 1, 20.0), at(k, 20.0)]]).collect();
        let ends = face_ends(&tris, [5.0, 0.0, 7.0]).map(|e| e.map(|(p, name)| ([p[0].round(), p[1].round(), p[2].round()], name)));
        let ends = ends.map(|[a, b]| if a.1 == "unten" { [a, b] } else { [b, a] });
        assert_eq!(ends, Some([([5.0, 0.0, 0.0], t!("unten", "bottom")), ([5.0, 0.0, 20.0], t!("oben", "top"))]));
    }
}
