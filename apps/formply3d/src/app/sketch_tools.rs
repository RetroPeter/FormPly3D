//! The sketch tools beyond lines, rectangles and circles: slot (Langloch), polygon (Vieleck),
//! offset (Versatz) and rounding a corner of the sketch (Ecke abrunden).
//! Slot and polygon are drawn like a circle (first point, then size); offset and corner pick
//! existing curves and show their result as a live preview before Anwenden.

use super::*;
use crate::sketch_pick::CurveHit;

/// A corner of the open sketch: the two curves meeting there and where it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Corner {
    pub a: String,
    pub b: String,
    pub at: [f64; 2],
    /// The design revision it was picked at (an undo or edit makes it stale).
    pub revision: u64,
}

/// The curve picked for an offset, and how.
#[derive(Clone, Debug)]
pub(super) struct OffsetSel {
    pub curve: CurveHit,
    pub distance: String,
    pub flip: bool,
    pub revision: u64,
}

/// A slot's outline: two half circles round `a` and `b`, `w` wide.
pub(super) fn slot_outline(a: [f64; 2], b: [f64; 2], w: f64) -> Vec<[f64; 2]> {
    let r = w / 2.0;
    let ang = (b[1] - a[1]).atan2(b[0] - a[0]);
    let half = |c: [f64; 2], from: f64| (0..=24).map(move |i| from + std::f64::consts::PI * f64::from(i) / 24.0).map(move |t| [c[0] + r * t.cos(), c[1] + r * t.sin()]);
    let mut pts: Vec<[f64; 2]> = half(b, ang - std::f64::consts::FRAC_PI_2).chain(half(a, ang + std::f64::consts::FRAC_PI_2)).collect();
    pts.push(pts[0]);
    pts
}

/// A regular polygon round `c` with a corner at `v`.
pub(super) fn polygon_outline(c: [f64; 2], v: [f64; 2], sides: u32) -> Vec<[f64; 2]> {
    let r = dist(c, v);
    let a0 = (v[1] - c[1]).atan2(v[0] - c[0]);
    (0..=sides).map(|k| a0 + std::f64::consts::TAU * f64::from(k) / f64::from(sides)).map(|t| [c[0] + r * t.cos(), c[1] + r * t.sin()]).collect()
}

/// The corner of the open sketch nearest `p`, within `tol` mm: an end shared by exactly two
/// lines or arcs.
pub(super) fn corner_at(s: &Session, p: [f64; 2], tol: f64) -> Option<Corner> {
    let curves = crate::sketch_pick::curves(s);
    let ends: Vec<(&str, [f64; 2])> = curves
        .iter()
        .filter(|c| !matches!(c.shape, Shape::Circle { .. }))
        .flat_map(|c| [c.outline.first().copied(), c.outline.last().copied()].into_iter().flatten().map(move |q| (c.id.as_str(), q)))
        .collect();
    let mut best: Option<(f64, Corner)> = None;
    for (i, (id, q)) in ends.iter().enumerate() {
        let d = dist(*q, p);
        if d > tol || best.as_ref().is_some_and(|(bd, _)| *bd <= d) {
            continue;
        }
        let others: Vec<&str> = ends.iter().enumerate().filter(|(j, (oid, o))| *j != i && oid != id && dist(*o, *q) < 1e-6).map(|(_, (oid, _))| *oid).collect();
        if let [other] = others[..] {
            best = Some((d, Corner { a: (*id).to_string(), b: other.to_string(), at: *q, revision: 0 }));
        }
    }
    best.map(|(_, c)| c)
}

impl FormPlyApp {
    /// The number of sides typed for polygons (3 to 64).
    pub(super) fn poly_sides_n(&self) -> u32 {
        self.poly_sides.trim().parse::<u32>().unwrap_or(6).clamp(3, 64)
    }

    pub(super) fn slot_width_mm(&self) -> f64 {
        parse_mm(&self.slot_width).filter(|w| *w > 0.0).unwrap_or(6.0)
    }

    /// The command for the offset or the corners picked, for the preview and for Anwenden.
    pub(super) fn sketch_tool_command(&self) -> Option<(&'static str, Value)> {
        if !self.sketching() {
            return None;
        }
        match self.tool {
            Tool::Offset => {
                let o = self.offset_sel.as_ref().filter(|o| o.revision == self.revision)?;
                let d = parse_mm(&o.distance).filter(|d| *d > 0.0)?;
                let mut p = json!({ "curves": [o.curve.id], "distance": format!("{d} mm") });
                if o.flip {
                    p["flip"] = json!(true);
                }
                Some(("sketch.offset", p))
            }
            Tool::Corner => {
                if self.corners.is_empty() || self.corners.iter().any(|c| c.revision != self.revision) {
                    return None;
                }
                let r = parse_mm(&self.corner_radius).filter(|r| *r > 0.0)?;
                let points: Vec<Value> = self.corners.iter().map(|c| json!({ "a": c.a, "b": c.b })).collect();
                Some(("sketch.fillet", json!({ "points": points, "radius": format!("{r} mm") })))
            }
            _ => None,
        }
    }

    /// A tap with the offset or corner tool. Returns whether it was used.
    pub(super) fn sketch_tool_tap(&mut self, p: [f64; 2], tol: f64) -> bool {
        match self.tool {
            Tool::Corner => {
                if let Some(mut c) = corner_at(&self.session, p, tol) {
                    c.revision = self.revision;
                    if let Some(i) = self.corners.iter().position(|k| dist(k.at, c.at) < 1e-6) {
                        self.corners.remove(i);
                    } else {
                        self.corners.push(c);
                    }
                } else {
                    self.status = (t!("Hier ist keine Ecke aus zwei Linien oder Bögen", "There is no corner of two lines or arcs here").into(), true);
                }
                true
            }
            Tool::Offset => {
                if let Some(hit) = crate::sketch_pick::curve_at(&self.session, p, tol) {
                    let distance = self.offset_sel.as_ref().map_or_else(|| fmt_mm(2.0), |o| o.distance.clone());
                    let flip = self.offset_sel.as_ref().is_some_and(|o| o.flip);
                    self.offset_sel = Some(OffsetSel { curve: hit, distance, flip, revision: self.revision });
                }
                true
            }
            _ => false,
        }
    }

    /// Hover marks and picks of the offset and corner tools.
    pub(super) fn paint_sketch_tool(&self, painter: &egui::Painter, hover: Option<[f64; 2]>, tol: f64) {
        let frame = self.sketch_frame();
        let scr = |q: [f64; 2]| frame.and_then(|f| self.view.project(f.at(q)));
        match self.tool {
            Tool::Corner => {
                for c in &self.corners {
                    if let Some(at) = scr(c.at) {
                        // a ring, so the rounded preview inside it stays visible
                        painter.circle_stroke(at, 7.0, egui::Stroke::new(2.0, style::pal().accent));
                    }
                }
                if let Some(c) = hover.and_then(|h| corner_at(&self.session, h, tol))
                    && let Some(at) = scr(c.at)
                {
                    painter.circle_stroke(at, 9.0, egui::Stroke::new(2.0, style::pal().accent.gamma_multiply(0.6)));
                }
            }
            Tool::Offset => {
                if let Some(o) = &self.offset_sel {
                    self.view.draw_sketch_polyline(painter, &self.session, &o.curve.outline, style::pal().accent, 3.0);
                }
                if let Some(h) = hover.and_then(|h| crate::sketch_pick::curve_at(&self.session, h, tol)) {
                    self.view.draw_sketch_polyline(painter, &self.session, &h.outline, style::pal().accent.gamma_multiply(0.45), 6.0);
                }
            }
            _ => {}
        }
    }

    /// Bottom centre for the offset and corner tools: the value, and Anwenden.
    pub(super) fn sketch_tool_bar(&mut self, ctx: &egui::Context) {
        if !self.sketching() || !matches!(self.tool, Tool::Offset | Tool::Corner) {
            return;
        }
        if self.offset_sel.as_ref().is_some_and(|o| o.revision != self.revision) {
            self.offset_sel = None;
        }
        self.corners.retain(|c| c.revision == self.revision);
        let mut apply = false;
        let mut clear = false;
        let (_, pressed) = style::tool_bar(ctx, "sketchtoolbar", |ui, buttons| {
            match self.tool {
                Tool::Offset => match self.offset_sel.as_mut() {
                    None => {
                        ui.label(egui::RichText::new(t!("Kante versetzen: Linie, Bogen oder Kreis antippen", "Offset edge: tap a line, arc or circle")).strong());
                    }
                    Some(o) => {
                        style::dim(ui, t!("Abstand", "Distance"));
                        let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut o.distance).desired_width(style::LENGTH_FIELD).hint_text("mm"));
                        apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.checkbox(&mut o.flip, t!("Andere Seite", "Other side"));
                    }
                },
                _ => {
                    if self.corners.is_empty() {
                        ui.label(egui::RichText::new(t!("Ecke abrunden: Ecken antippen", "Round corners: tap corners")).strong());
                    } else {
                        let n = self.corners.len();
                        ui.label(egui::RichText::new(if n == 1 { t!("1 Ecke", "1 corner").to_string() } else { tf!("{n} Ecken", "{n} corners") }).strong().color(style::pal().accent));
                        style::dim(ui, "Radius");
                        let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut self.corner_radius).desired_width(style::LENGTH_FIELD).hint_text("mm"));
                        apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    }
                }
            }
            let ready = self.sketch_tool_command().is_some();
            if ready {
                self.live_preview_label(ui);
                buttons.main(t!("Fertig", "Done"), true);
            }
            if self.offset_sel.is_some() || !self.corners.is_empty() {
                buttons.cancel(t!("Abbrechen", "Cancel"));
            }
        });
        apply |= pressed.main;
        clear |= pressed.cancel;
        if clear {
            self.offset_sel = None;
            self.corners.clear();
        }
        if apply {
            match self.sketch_tool_command() {
                Some((cmd, p)) => {
                    let ok = if cmd == "sketch.offset" { t!("Versatz erstellt", "Offset made") } else { t!("Ecken abgerundet", "Corners rounded") };
                    if self.run(cmd, p, ok) {
                        self.offset_sel = None;
                        self.corners.clear();
                    }
                }
                None => self.status = (t!("Bitte einen gültigen Wert in mm eingeben", "Please enter a valid value in mm").into(), true),
            }
        }
    }
}

/// A smooth curve through `pts` (Catmull-Rom), for the spline preview.
pub(super) fn smooth(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let last = pts.len() - 1;
    let at = |i: usize| pts[i.min(last)];
    let mut out = Vec::new();
    for i in 0..last {
        let (p0, p1, p2, p3) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
        for k in 0..12 {
            let t = f64::from(k) / 12.0;
            let (t2, t3) = (t * t, t * t * t);
            let c = |j: usize| 0.5 * (2.0 * p1[j] + (p2[j] - p0[j]) * t + (2.0 * p0[j] - 5.0 * p1[j] + 4.0 * p2[j] - p3[j]) * t2 + (3.0 * p1[j] - p0[j] - 3.0 * p2[j] + p3[j]) * t3);
            out.push([c(0), c(1)]);
        }
    }
    out.push(pts[last]);
    out
}

impl FormPlyApp {
    /// Projizieren: a tap on a body edge brings it into the sketch; on a face, its outline.
    pub(super) fn project_tap(&mut self) {
        let Some(at) = self.view.clicked_at.take() else { return };
        let r = if let Some(e) = self.view.edge_at(at) {
            json!({ "refs": [{ "edge": e.point }] })
        } else if let Some(f) = self.view.face_at(at) {
            if self.view.face_is_planar(&f) {
                json!({ "refs": [{ "face": f.point }] })
            } else {
                // a round face has no outline of its own that lies flat: the body's silhouette
                // as seen on the sketch is what is meant (a tube from above: its two sides)
                match self.body_at(at) {
                    Some((body, _)) => json!({ "refs": [{ "body": body }] }),
                    None => json!({ "refs": [{ "face": f.point }] }),
                }
            }
        } else {
            self.status = (t!("Hier ist keine Kante und keine Fläche", "There is no edge or face here").into(), true);
            return;
        };
        self.run("sketch.project", r, t!("Projiziert", "Projected"));
    }

    /// Text: once the start is set, the words and their height; Setzen puts them in the sketch.
    pub(super) fn text_bar(&mut self, ctx: &egui::Context) {
        if !self.sketching() || self.tool != Tool::Text || self.op().is_some() {
            return;
        }
        let at = match self.pending {
            Pending::From(a) => Some(a),
            _ => None,
        };
        let mut place = false;
        let (_, pressed) = style::tool_bar(ctx, "textbar", |ui, buttons| {
            ui.label(egui::RichText::new("Text").strong().color(style::pal().accent));
            let e = ui.add(egui::TextEdit::singleline(&mut self.text_words).desired_width(180.0).hint_text(t!("Beschriftung", "Label")));
            place |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            style::dim(ui, t!("Höhe", "Height"));
            super::keypad::number(ui, egui::TextEdit::singleline(&mut self.text_height).desired_width(56.0));
            if at.is_some() {
                buttons.main(t!("Setzen", "Place"), true);
            } else {
                ui.label(egui::RichText::new(t!("dann den Anfang der Zeile antippen", "then tap where the line starts")).size(11.0).color(style::pal().text_dim));
            }
        });
        place |= pressed.main;
        if place && let Some(a) = at {
            self.place_text(a);
        }
    }

    /// Writes the typed words with their line starting at `a`.
    pub(super) fn place_text(&mut self, a: [f64; 2]) {
        let h = parse_mm(&self.text_height).filter(|v| *v > 0.0).unwrap_or(5.0);
        if self.text_words.trim().is_empty() {
            self.status = (t!("Bitte erst den Text eintippen", "Please type the text first").into(), true);
        } else if self.run("sketch.text", json!({ "text": self.text_words, "at": a, "height": h }), t!("Text gesetzt", "Text placed")) {
            self.pending = Pending::None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn outlines_close_and_keep_their_size() {
        let s = slot_outline([0.0, 0.0], [10.0, 0.0], 4.0);
        assert!(dist(s[0], *s.last().unwrap()) < 1e-9);
        let xs = s.iter().map(|p| p[0]);
        let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!((lo + 2.0).abs() < 1e-9 && (hi - 12.0).abs() < 1e-9);
        let p = polygon_outline([0.0, 0.0], [5.0, 0.0], 6);
        assert_eq!(p.len(), 7);
        assert!(p.iter().all(|q| (dist(*q, [0.0, 0.0]) - 5.0).abs() < 1e-9));
    }
}
