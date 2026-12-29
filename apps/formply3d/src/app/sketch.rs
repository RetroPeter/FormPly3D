//! Drawing in an open sketch: starting and finishing it, the clicks of the drawing tools, the
//! constraint and dimension taps, the size bars, and the live outline of the shape being drawn.

use super::*;

impl FormPlyApp {
    /// The next automatic sketch name, written as the kernel writes its own ("Sketch3"): shown
    /// in the window's language, and never the same as one the kernel made (a face pulled out
    /// makes a sketch of its own). Numbered on from the highest in the design.
    pub(super) fn next_sketch_name(&self) -> String {
        // names written by earlier versions too ("Skizze 2")
        let number = |name: &str| ["Sketch", "Skizze"].iter().find_map(|p| name.strip_prefix(p)).and_then(|n| n.trim().parse::<u32>().ok()); // not shown
        let last = self.session.design().features.iter().filter_map(|f| number(&f.name)).max().unwrap_or(0);
        format!("Sketch{}", last + 1)
    }

    /// The drawing tool to use; whatever the last one had begun is dropped.
    pub(super) fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.pending = Pending::None;
        self.offset_sel = None;
        self.corners.clear();
        if matches!(self.mode, Mode::Op(Op::Dimension(_))) {
            self.end_mode();
        }
    }

    /// Opens a new sketch on `plane` (a named plane, a face's point, or an origin and two
    /// directions), drawing with `tool`, and turns the view to look at it head-on.
    pub(super) fn sketch_on(&mut self, plane: Value, tool: Tool, ok: &str) -> bool {
        let name = self.next_sketch_name();
        if !self.run("sketch.create", json!({ "plane": plane, "name": name }), ok) {
            return false;
        }
        self.set_tool(tool);
        match plane.as_str() {
            Some("XZ") => self.view.set_standard(StandardView::Front),
            Some("YZ") => self.view.set_standard(StandardView::Right),
            Some("XY") => self.view.set_standard(StandardView::Top),
            // a face or a construction plane: whichever way it faces
            _ => self.view.look_at_sketch(&self.session),
        }
        true
    }

    /// A sketch on a base or construction plane, from the Skizze menu.
    pub(super) fn start_sketch(&mut self, plane: &str) {
        let label = feature_name(plane);
        self.sketch_on(json!(plane), Tool::Rectangle, &tf!("Skizze auf {label} begonnen", "Sketch started on {label}"));
    }

    /// A sketch on the face tapped (its plane at the point tapped).
    pub(super) fn sketch_on_face(&mut self, face: &FacePick) {
        self.sketch_on(json!({ "face": face.point }), Tool::Rectangle, t!("Skizze auf Fläche begonnen", "Sketch started on a face"));
    }

    pub(super) fn finish_sketch(&mut self) {
        self.flush_chain();
        if self.run("sketch.finish", json!({}), t!("Skizze fertig", "Sketch finished")) {
            self.set_tool(Tool::Select);
            self.view.set_standard(StandardView::Iso);
            // a sketch started from a body tool goes straight back there, with this sketch chosen
            if let Some(tool) = self.after_sketch.take() {
                self.toggle_body_tool(tool);
            }
        }
    }

    /// Enter or Done: a line chain being drawn becomes lines. Anything else being drawn (a
    /// rectangle or circle waiting for its size) stays, so its size field can still take Enter.
    pub(super) fn flush_chain(&mut self) {
        if !matches!(self.pending, Pending::Chain(_)) {
            return;
        }
        if self.tool == Tool::Arc {
            self.pending = Pending::None;
            return;
        }
        if self.tool == Tool::Spline {
            if let Pending::Chain(points) = std::mem::replace(&mut self.pending, Pending::None)
                && points.len() >= 2
            {
                let closed = points.len() >= 4 && dist(points[0], points[points.len() - 1]) < 1e-6;
                let pts: Vec<SketchPoint> = if closed { points[..points.len() - 1].to_vec() } else { points };
                self.run("sketch.spline.fit_point", json!({ "points": pts, "periodic": closed }), t!("Spline gezeichnet", "Spline drawn"));
            }
            return;
        }
        if let Pending::Chain(points) = std::mem::replace(&mut self.pending, Pending::None)
            && points.len() >= 2
        {
            let closed = points.len() >= 3 && dist(points[0], points[points.len() - 1]) < 1e-6;
            let pts: Vec<SketchPoint> = if closed { points[..points.len() - 1].to_vec() } else { points };
            self.run("sketch.line", json!({ "points": pts, "closed": closed }), t!("Linie gezeichnet", "Line drawn"));
        }
    }

    pub(super) fn sketch_click(&mut self, p: SketchPoint) {
        log::info!("Skizzenklick {p:?} mit {:?}", self.tool);
        // the same click twice in a moment (a doubled input event): a second corner or rim on
        // the very same spot would only make a shape of size zero
        let now = self.view_time;
        // (a spline ends with a second click on its last point: there only a doubling within a
        // blink is dropped, a deliberate second click counts)
        let window = if self.tool == Tool::Spline { 0.1 } else { 0.4 };
        if self.last_sketch_click.is_some_and(|(q, t)| now - t < window && (q[0] - p[0]).abs() < 1e-9 && (q[1] - p[1]).abs() < 1e-9) {
            log::info!("Doppelten Skizzenklick ignoriert");
            return;
        }
        self.last_sketch_click = Some((p, now));
        let shapes = self.shapes_now();
        let raw = p;
        let (p, how) = self.snap_sketch(p, &shapes, None);
        match (self.tool, self.pending.clone()) {
            (Tool::Rectangle, Pending::From(a)) => {
                if dist(a, p) > 1e-6 {
                    self.run("sketch.rectangle.two_point", json!({ "p0": a, "p1": p }), t!("Rechteck gezeichnet", "Rectangle drawn"));
                }
                self.pending = Pending::None;
            }
            (Tool::Circle, Pending::From(c)) => {
                let d = 2.0 * dist(c, p);
                if d > 1e-6 {
                    // a rim caught on a point stays on it; otherwise the diameter takes the raster
                    // (from where the pointer is, not from a grid-snapped rim point: that would jump)
                    let d = if how.caught() { d } else { self.snap_length(2.0 * dist(c, raw)) };
                    self.run("sketch.circle.center", json!({ "center": c, "diameter": d }), t!("Kreis gezeichnet", "Circle drawn"));
                }
                self.pending = Pending::None;
            }
            (Tool::Line, Pending::Chain(mut pts)) => {
                // clicking the start again closes the loop
                if pts.len() >= 2 && dist(pts[0], p) < 1.0 {
                    pts.push(pts[0]);
                    self.pending = Pending::Chain(pts);
                    self.flush_chain();
                } else {
                    pts.push(p);
                    self.pending = Pending::Chain(pts);
                }
            }
            (Tool::Line, _) => self.pending = Pending::Chain(vec![p]),
            (Tool::Spline, Pending::Chain(mut pts)) => {
                // the last point again ends it, the first again closes it into a loop
                let again = pts.last().is_some_and(|l| dist(*l, p) < 1.0);
                let close = pts.len() >= 3 && dist(pts[0], p) < 1.0;
                if close {
                    pts.push(pts[0]);
                }
                if !again && !close {
                    pts.push(p);
                }
                self.pending = Pending::Chain(pts);
                if again || close {
                    self.flush_chain();
                }
            }
            (Tool::Spline, _) => self.pending = Pending::Chain(vec![p]),
            // with the words typed, a tap writes them there; else it marks the spot for them
            (Tool::Text, _) => {
                self.pending = Pending::From(p);
                if !self.text_words.trim().is_empty() {
                    self.place_text(p);
                }
            }
            (Tool::Arc, Pending::Chain(pts)) if pts.len() == 2 => {
                self.run("sketch.arc.three_point", json!({ "start": pts[0], "end": pts[1], "through": p }), t!("Bogen gezeichnet", "Arc drawn"));
                self.pending = Pending::None;
            }
            (Tool::Arc, Pending::Chain(mut pts)) if pts.len() == 1 => {
                pts.push(p);
                self.pending = Pending::Chain(pts);
            }
            (Tool::Arc, _) => self.pending = Pending::Chain(vec![p]),
            (Tool::Slot, Pending::From(a)) => {
                if dist(a, p) > 1e-6 {
                    self.run("sketch.slot.center_to_center", json!({ "p0": a, "p1": p, "width": self.slot_width_mm() }), t!("Langloch gezeichnet", "Slot drawn"));
                }
                self.pending = Pending::None;
            }
            (Tool::Polygon, Pending::From(c)) => {
                // like a circle's rim: on a point it stays there, else the size takes the raster
                let r = if how.caught() { dist(c, p) } else { self.snap_length(2.0 * dist(c, raw)) / 2.0 };
                if r > 1e-6 {
                    let angle = (p[1] - c[1]).atan2(p[0] - c[0]).to_degrees();
                    self.run("sketch.polygon.inscribed", json!({ "center": c, "radius": r, "sides": self.poly_sides_n(), "angle": angle }), t!("Polygon gezeichnet", "Polygon drawn"));
                }
                self.pending = Pending::None;
            }
            (Tool::Rectangle | Tool::Circle | Tool::Slot | Tool::Polygon, _) => {
                self.pending = Pending::From(p);
                self.size_a.clear();
                self.size_b.clear();
            }
            (Tool::Select | Tool::Offset | Tool::Corner | Tool::Project, _) | (Tool::Dimension | Tool::HorizVert | Tool::Parallel | Tool::Perpendicular | Tool::Equal | Tool::Trim | Tool::Extend | Tool::Break | Tool::Construction | Tool::Lock | Tool::Tangent | Tool::Coincident | Tool::Midpoint | Tool::Concentric, _) => {}
        }
    }

    /// A sketch curve was tapped with a dimension or constraint tool.
    pub(super) fn curve_click(&mut self, hit: CurveHit) {
        match self.tool {
            Tool::Dimension => self.dimension(hit),
            Tool::Trim => {
                if let Some(at) = self.trim_at.take() {
                    self.run("sketch.trim", json!({ "curve": hit.id, "at": at }), t!("Gekürzt", "Trimmed"));
                }
            }
            Tool::Extend | Tool::Break => {
                if let Some(at) = self.trim_at.take() {
                    let (cmd, ok) = if self.tool == Tool::Extend { ("sketch.extend", t!("Verlängert", "Extended")) } else { ("sketch.break", t!("Getrennt", "Split")) };
                    self.run(cmd, json!({ "curve": hit.id, "at": at }), ok);
                }
            }
            Tool::Construction => {
                self.run("sketch.construction", json!({ "curves": [hit.id] }), t!("Konstruktionslinie umgeschaltet", "Guide line toggled"));
            }
            Tool::Lock => {
                self.run("sketch.constraint.fix", json!({ "entity": hit.id }), t!("Sperre umgeschaltet", "Lock toggled"));
            }
            Tool::HorizVert => {
                if matches!(hit.shape, Shape::Line { .. }) {
                    self.run("sketch.constraint.horizontal_vertical", json!({ "line": hit.id }), t!("Ausgerichtet", "Aligned"));
                } else {
                    self.status = (t!("Nur Linien lassen sich waagrecht/senkrecht ausrichten", "Only lines can be made horizontal/vertical").into(), true);
                }
            }
            Tool::Parallel | Tool::Perpendicular | Tool::Equal | Tool::Tangent | Tool::Coincident | Tool::Midpoint | Tool::Concentric => match std::mem::replace(&mut self.pending, Pending::None) {
                Pending::Curve(first) if first.id != hit.id => {
                    let (cmd, ok) = match self.tool {
                        Tool::Parallel => ("sketch.constraint.parallel", t!("Parallel gesetzt", "Made parallel")),
                        Tool::Perpendicular => ("sketch.constraint.perpendicular", t!("Rechtwinklig gesetzt", "Made perpendicular")),
                        Tool::Tangent => ("sketch.constraint.tangent", t!("Tangential gesetzt", "Made tangent")),
                        Tool::Coincident => ("sketch.constraint.coincident", t!("Zusammengelegt", "Made coincident")),
                        Tool::Midpoint => ("sketch.constraint.midpoint", t!("Auf die Mitte gesetzt", "Set to the middle")),
                        Tool::Concentric => ("sketch.constraint.concentric", t!("Konzentrisch gesetzt", "Made concentric")),
                        _ => ("sketch.constraint.equal", t!("Gleich groß gesetzt", "Made equal")),
                    };
                    self.run(cmd, json!({ "a": first.id, "b": hit.id }), ok);
                }
                _ => self.pending = Pending::Curve(hit),
            },
            _ => {}
        }
    }

    /// Bottom centre while drawing: type the exact size instead of clicking the second point.
    pub(super) fn size_bar(&mut self, ctx: &egui::Context) {
        if !self.sketching() {
            return;
        }
        if matches!(self.tool, Tool::Slot | Tool::Polygon) {
            self.slot_polygon_bar(ctx);
            return;
        }
        let Pending::From(a) = self.pending.clone() else { return };
        if !matches!(self.tool, Tool::Rectangle | Tool::Circle) {
            return;
        }
        let (enter, pressed) = style::tool_bar(ctx, "sizebar", |ui, buttons| {
            let mut enter = false;
            if self.tool == Tool::Rectangle {
                style::dim(ui, t!("Breite", "Width"));
                let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut self.size_a).desired_width(style::LENGTH_FIELD).hint_text("mm"));
                enter |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                style::dim(ui, t!("Höhe", "Height"));
                let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut self.size_b).desired_width(style::LENGTH_FIELD).hint_text("mm"));
                enter |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            } else {
                style::dim(ui, t!("Durchmesser", "Diameter"));
                let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut self.size_a).desired_width(style::LENGTH_FIELD).hint_text("mm"));
                enter |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            }
            buttons.main(t!("Zeichnen", "Draw"), true);
            enter
        });
        if pressed.main || enter {
            match (self.tool, parse_mm(&self.size_a), parse_mm(&self.size_b)) {
                (Tool::Rectangle, Some(w), Some(h)) if w > 0.0 && h > 0.0 => {
                    self.run("sketch.rectangle.two_point", json!({ "p0": a, "p1": [a[0] + w, a[1] + h] }), t!("Rechteck gezeichnet", "Rectangle drawn"));
                    self.pending = Pending::None;
                }
                (Tool::Circle, Some(d), _) if d > 0.0 => {
                    self.run("sketch.circle.center", json!({ "center": a, "diameter": d }), t!("Kreis gezeichnet", "Circle drawn"));
                    self.pending = Pending::None;
                }
                _ => self.status = (t!("Bitte gültige Maße in mm eingeben", "Please enter valid sizes in mm").into(), true),
            }
        }
    }

    /// Langloch and Vieleck: width or sides (also before the first point), and once the first
    /// point is set, the length or diameter to type.
    pub(super) fn slot_polygon_bar(&mut self, ctx: &egui::Context) {
        let from = match self.pending {
            Pending::From(a) => Some(a),
            _ => None,
        };
        let slot = self.tool == Tool::Slot;
        let (enter, pressed) = style::tool_bar(ctx, "slotpolybar", |ui, buttons| {
            let mut enter = false;
            if slot {
                style::dim(ui, t!("Breite", "Width"));
                super::keypad::number(ui, egui::TextEdit::singleline(&mut self.slot_width).desired_width(64.0).hint_text("mm"));
            } else {
                style::dim(ui, t!("Ecken", "Corners"));
                super::keypad::number(ui, egui::TextEdit::singleline(&mut self.poly_sides).desired_width(36.0));
            }
            if from.is_none() {
                ui.label(egui::RichText::new(if slot { t!("dann ersten Mittelpunkt setzen", "then set the first centre") } else { t!("dann die Mitte setzen", "then set the centre") }).size(11.0).color(style::pal().text_dim));
                return false;
            }
            ui.separator();
            style::dim(ui, if slot { t!("Länge", "Length") } else { t!("Durchmesser", "Diameter") });
            let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut self.size_a).desired_width(style::LENGTH_FIELD).hint_text("mm"));
            enter |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            buttons.main(t!("Zeichnen", "Draw"), true);
            enter
        });
        if let Some(a) = from
            && (pressed.main || enter)
        {
            match parse_mm(&self.size_a).filter(|v| *v > 0.0) {
                // typed sizes run along X: the slot to the right, the polygon with a corner there
                Some(v) if slot => {
                    self.run("sketch.slot.center_to_center", json!({ "p0": a, "p1": [a[0] + v, a[1]], "width": self.slot_width_mm() }), t!("Langloch gezeichnet", "Slot drawn"));
                    self.pending = Pending::None;
                }
                Some(v) => {
                    self.run("sketch.polygon.inscribed", json!({ "center": a, "radius": v / 2.0, "sides": self.poly_sides_n(), "angle": 0.0 }), t!("Polygon gezeichnet", "Polygon drawn"));
                    self.pending = Pending::None;
                }
                None => self.status = (t!("Bitte ein gültiges Maß in mm eingeben", "Please enter a valid size in mm").into(), true),
            }
        }
    }

    /// In the view while a sketch is open: a tap for the sketch tool in use, the live outline of
    /// the shape being drawn with its sizes, and the size of the curve under the pointer.
    pub(super) fn sketch_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: egui::Rect, clicked: Option<SketchPoint>) {
        if !self.sketching() {
            return;
        }
        if self.tool == Tool::Project {
            self.project_tap();
        } else if matches!(self.tool, Tool::Offset | Tool::Corner) {
            let tol = 10.0 * self.view.mm_per_point();
            let painter = ui.painter_at(rect);
            let hover = self.view.hover_on_plane(ui, rect, &self.session);
            if let Some(p) = clicked {
                self.sketch_tool_tap(p, tol);
            }
            self.paint_sketch_tool(&painter, hover, tol);
        } else if self.tool.picks_curves() {
            let tol = 10.0 * self.view.mm_per_point();
            let painter = ui.painter_at(rect);
            if let Pending::Curve(first) = &self.pending {
                self.view.draw_sketch_polyline(&painter, &self.session, &first.outline, style::pal().accent, 4.0);
            }
            if let Some(h) = self.view.hover_on_plane(ui, rect, &self.session).and_then(|p| crate::sketch_pick::curve_at(&self.session, p, tol)) {
                self.view.draw_sketch_polyline(&painter, &self.session, &h.outline, style::pal().accent.gamma_multiply(0.5), 6.0);
            }
            if let Some(p) = clicked
                && let Some(hit) = crate::sketch_pick::curve_at(&self.session, p, tol)
            {
                self.trim_at = Some(p);
                self.curve_click(hit);
            }
        } else {
            if let Some(p) = self.finger_gate(clicked) {
                self.sketch_click(p);
            }
            // live outline of the shape being drawn, snapped, with its sizes at its edges
            let painter = ui.painter_at(rect);
            let dragging_shape = matches!(self.gesture, Some(Gesture::Draw { dragged: true, .. }));
            let drawing = (self.gesture.is_none() || dragging_shape) && !matches!(self.tool, Tool::Select | Tool::Project);
            let under = if dragging_shape {
                ctx.input(|i| i.pointer.interact_pos()).and_then(|p| self.view.on_sketch_plane(&self.session, p))
            } else {
                self.view.hover_on_plane(ui, rect, &self.session)
            };
            // a finger's proposed point stands in for the pointer it has no hover of
            let under = self.finger_point.or(under);
            // fingers that only move the view (two of them, or one after the Pencil) leave the
            // shape where it was
            let viewing = ctx.input(|i| i.multi_touch().is_some_and(|t| t.num_touches >= 2)) || self.finger_views_only();
            let under = if viewing && !matches!(self.pending, Pending::None) { self.preview_at } else { under };
            self.preview_at = under;
            // the lines of a chain so far, also with no pointer to draw on to (a finger)
            if drawing
                && under.is_none()
                && let (Tool::Line, Pending::Chain(p)) = (&self.tool, &self.pending)
                && p.len() >= 2
            {
                self.view.draw_sketch_polyline(&painter, &self.session, p, style::pal().accent, 2.0);
            }
            // with a drawing tool, every point there is to snap to shows as a small red dot
            if drawing && !self.tool.picks_curves() && self.prefs.snap_points
                && let Some(frame) = self.sketch_frame()
            {
                let shapes = self.shapes_now();
                for q in self.sketch_snap_points(&shapes, None) {
                    if let Some(at) = self.view.project(frame.at(q)) {
                        painter.circle_filled(at, 3.5, egui::Color32::WHITE);
                        painter.circle_filled(at, 2.5, style::pal().accent);
                    }
                }
            }
            if drawing && let Some(raw) = under {
                let shapes = self.shapes_now();
                let (h, snapped) = self.snap_sketch(raw, &shapes, None);
                let circle_d = |c: &[f64; 2]| {
                    if snapped.caught() { 2.0 * dist(*c, h) } else { self.snap_length(2.0 * dist(*c, raw)) }
                };
                let frame = self.sketch_frame();
                let scr = |q: [f64; 2]| frame.and_then(|f| self.view.project(f.at(q)));
                let preview: Vec<[f64; 2]> = match (&self.tool, &self.pending) {
                    (Tool::Rectangle, Pending::From(a)) => vec![*a, [h[0], a[1]], h, [a[0], h[1]], *a],
                    (Tool::Circle, Pending::From(c)) => {
                        let r = circle_d(c) / 2.0;
                        (0..=64).map(|i| f64::from(i) / 64.0 * std::f64::consts::TAU).map(|t| [c[0] + r * t.cos(), c[1] + r * t.sin()]).collect()
                    }
                    (Tool::Line, Pending::Chain(p)) => p.iter().copied().chain(std::iter::once(h)).collect(),
                    (Tool::Spline, Pending::Chain(p)) => sketch_tools::smooth(&p.iter().copied().chain(std::iter::once(h)).collect::<Vec<_>>()),
                    (Tool::Slot, Pending::From(a)) if dist(*a, h) > 1e-9 => sketch_tools::slot_outline(*a, h, self.slot_width_mm()),
                    (Tool::Polygon, Pending::From(c)) if dist(*c, h) > 1e-9 => {
                        let r = circle_d(c) / 2.0;
                        let d = dist(*c, h);
                        sketch_tools::polygon_outline(*c, [c[0] + (h[0] - c[0]) * r / d, c[1] + (h[1] - c[1]) * r / d], self.poly_sides_n())
                    }
                    (Tool::Arc, Pending::Chain(p)) if p.len() == 2 => arc3(p[0], p[1], h),
                    (Tool::Arc, Pending::Chain(p)) => p.iter().copied().chain(std::iter::once(h)).collect(),
                    _ => Vec::new(),
                };
                if preview.len() >= 2 {
                    self.view.draw_sketch_polyline(&painter, &self.session, &preview, style::pal().accent, 2.0);
                }
                if let Some(at) = scr(h) {
                    crate::direct::snap_mark(&painter, at, snapped);
                }
                match (&self.tool, &self.pending) {
                    (Tool::Rectangle, Pending::From(a)) => {
                        let (w, hh) = ((h[0] - a[0]).abs(), (h[1] - a[1]).abs());
                        let mid = [(a[0] + h[0]) / 2.0, (a[1] + h[1]) / 2.0];
                        if let (Some(p0), Some(p1), Some(p2), Some(m)) = (scr(*a), scr([h[0], a[1]]), scr(h), scr(mid)) {
                            if w > 1e-9 {
                                crate::direct::edge_label(&painter, p0, p1, m, &fmt_mm(w));
                            }
                            if hh > 1e-9 {
                                crate::direct::edge_label(&painter, p1, p2, m, &fmt_mm(hh));
                            }
                        }
                    }
                    (Tool::Circle, Pending::From(c)) => {
                        let d = circle_d(c);
                        if let (Some(l), Some(r), Some(m)) = (scr([c[0] - d / 2.0, c[1]]), scr([c[0] + d / 2.0, c[1]]), scr(*c)) {
                            painter.line_segment([l, r], egui::Stroke::new(1.2, style::pal().accent));
                            crate::direct::center_dot(&painter, m, false);
                            crate::direct::label(&painter, m + egui::vec2(0.0, -18.0), &format!("Ø {}", fmt_mm(d)), true);
                        }
                    }
                    (Tool::Slot, Pending::From(a)) => {
                        if let (Some(p0), Some(p1)) = (scr(*a), scr(h)) {
                            painter.line_segment([p0, p1], egui::Stroke::new(1.0, style::pal().accent.gamma_multiply(0.6)));
                            crate::direct::edge_label(&painter, p0, p1, p0 + egui::vec2(0.0, 30.0), &tf!("{} · Breite {}", "{} · width {}", fmt_mm(dist(*a, h)), fmt_mm(self.slot_width_mm())));
                        }
                    }
                    (Tool::Polygon, Pending::From(c)) => {
                        if let Some(m) = scr(*c) {
                            crate::direct::center_dot(&painter, m, false);
                            crate::direct::label(&painter, m + egui::vec2(0.0, -18.0), &tf!("{} Ecken · Ø {}", "{} corners · Ø {}", self.poly_sides_n(), fmt_mm(circle_d(c))), true);
                        }
                    }
                    // while the bulge is pulled, the radius and the angle with lines to the centre
                    (Tool::Arc, Pending::Chain(p)) if p.len() == 2 => {
                        if let Some((c, r, _, sweep)) = arc_through(p[0], p[1], h)
                            && let (Some(m), Some(e0), Some(e1)) = (scr(c), scr(p[0]), scr(p[1]))
                        {
                            let thin = egui::Stroke::new(1.0, style::pal().text_dim);
                            painter.line_segment([m, e0], thin);
                            painter.line_segment([m, e1], thin);
                            crate::direct::center_dot(&painter, m, false);
                            crate::direct::edge_label(&painter, m, e0, e1, &format!("R {}", fmt_mm(r)));
                            if let Some(t) = scr(h) {
                                crate::direct::label(&painter, t + (t - m).normalized() * 22.0, &format!("{:.1}°", sweep.abs().to_degrees()), true);
                            }
                        }
                    }
                    (Tool::Line, Pending::Chain(p)) => {
                        if let Some(l) = p.last()
                            && let (Some(a), Some(b)) = (scr(*l), scr(h))
                        {
                            crate::direct::edge_label(&painter, a, b, a + egui::vec2(0.0, 30.0), &fmt_mm(dist(*l, h)));
                        }
                    }
                    (_, Pending::None) => {
                        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                            crate::direct::label(&painter, pos + egui::vec2(46.0, -24.0), &format!("{} · {}", fmt_mm(h[0]), fmt_mm(h[1])), false);
                        }
                    }
                    _ => {}
                }
            }
            // the size of the line or circle under the pointer
            if matches!(self.pending, Pending::None)
                && self.gesture.is_none()
                && let Some(p) = self.view.hover_on_plane(ui, rect, &self.session)
                && let Some(hit) = crate::sketch_pick::curve_at(&self.session, p, 10.0 * self.view.mm_per_point())
                && let Some(f) = self.sketch_frame()
            {
                let text = match hit.shape {
                    crate::sketch_pick::Shape::Line { length } => fmt_mm(length),
                    crate::sketch_pick::Shape::Circle { diameter } => format!("Ø {}", fmt_mm(diameter)),
                    crate::sketch_pick::Shape::Arc { radius } => format!("R {}", fmt_mm(radius)),
                };
                self.view.draw_sketch_polyline(&painter, &self.session, &hit.outline, style::pal().accent.gamma_multiply(0.45), 4.0);
                // not when its size already stands on it (the tappable label)
                let labelled = self.dim_labels.iter().any(|(_, d)| d.id == hit.id);
                if !labelled && let Some(mid) = hit.outline.get(hit.outline.len() / 2).and_then(|q| self.view.project(f.at(*q))) {
                    crate::direct::label(&painter, mid + egui::vec2(0.0, -18.0), &text, false);
                }
            }
        }
    }
}

/// Points along the arc from `a` to `b` through `t` (for the live preview).
/// The arc from `a` to `b` through `t`: its centre, radius, start angle and signed sweep
/// (radians); None when the three points lie on a line.
fn arc_through(a: SketchPoint, b: SketchPoint, t: SketchPoint) -> Option<(SketchPoint, f64, f64, f64)> {
    let d = 2.0 * (a[0] * (b[1] - t[1]) + b[0] * (t[1] - a[1]) + t[0] * (a[1] - b[1]));
    if d.abs() < 1e-9 {
        return None;
    }
    let sq = |p: SketchPoint| p[0] * p[0] + p[1] * p[1];
    let cx = (sq(a) * (b[1] - t[1]) + sq(b) * (t[1] - a[1]) + sq(t) * (a[1] - b[1])) / d;
    let cy = (sq(a) * (t[0] - b[0]) + sq(b) * (a[0] - t[0]) + sq(t) * (b[0] - a[0])) / d;
    let r = (a[0] - cx).hypot(a[1] - cy);
    let ang = |p: SketchPoint| (p[1] - cy).atan2(p[0] - cx);
    let tau = std::f64::consts::TAU;
    let (a0, a1, at) = (ang(a), ang(b), ang(t));
    let norm = |x: f64| ((x - a0) % tau + tau) % tau;
    // go the way that passes through t
    let (sweep_b, sweep_t) = (norm(a1), norm(at));
    let sweep = if sweep_t <= sweep_b { sweep_b } else { sweep_b - tau };
    Some(([cx, cy], r, a0, sweep))
}

pub(super) fn arc3(a: SketchPoint, b: SketchPoint, t: SketchPoint) -> Vec<SketchPoint> {
    let Some((c, r, a0, sweep)) = arc_through(a, b, t) else { return vec![a, b] };
    (0..=48).map(|i| a0 + sweep * f64::from(i) / 48.0).map(|x| [c[0] + r * x.cos(), c[1] + r * x.sin()]).collect()
}

pub(super) fn dist(a: SketchPoint, b: SketchPoint) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
