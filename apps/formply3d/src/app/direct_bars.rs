//! The bars of direct editing at the bottom of the view: the push arrow's (distance, how to
//! combine, apply) and moving a selection's.

use super::direct_ui::{Push, PushTarget};
use super::*;
use crate::i18n::Text;
use cad_record::Vec3;

/// The choices on the extrude bar: index into OPERATIONS, label, explanation.
const PUSH_OPERATIONS: [(usize, Text, Text); 4] = [
    (0, Text::new("Automatisch", "Automatic"), Text::new("In einen Körper hinein wird abgezogen, sonst angefügt", "Into a body it cuts, otherwise it joins")),
    (2, Text::new("Hinzufügen", "Add"), Text::new("Mit dem Körper verbinden, den die Fläche berührt", "Join with the body the face touches")),
    (3, Text::new("Ausschneiden", "Cut"), Text::new("Aus dem Körper herausschneiden (Loch, Tasche, Nut)", "Cut out of the body (hole, pocket, groove)")),
    (1, Text::new("Neuer Körper", "New body"), Text::new("Einen eigenen Körper anlegen", "Make a body of its own")),
];

impl FormPlyApp {
    /// Bottom centre while the arrow is out: the distance, how to combine, apply.
    pub(super) fn push_bar(&mut self, ctx: &egui::Context) {
        let Some(push) = self.push.clone() else { return };
        let region = matches!(push.target, PushTarget::Region { .. });
        let head_on = self.arrow_on_screen(&push).is_some_and(|a| a.head_on);
        let mut apply = false;
        let mut cancel = false;
        let mut distance = push.distance.clone();
        let (_, pressed) = style::tool_bar(ctx, "pushbar", |ui, buttons| {
            let count = match &push.target {
                PushTarget::Region { points, .. } if points.len() > 1 => tf!("Extrudieren ({} Flächen)", "Extrude ({} regions)", points.len()),
                PushTarget::Region { .. } => t!("Extrudieren", "Extrude").to_string(),
                PushTarget::Face(_) => t!("Fläche ziehen", "Pull face").to_string(),
            };
            ui.label(egui::RichText::new(count).strong());
            if region {
                // what the extrusion does, as buttons: Abziehen must be one tap away
                ui.spacing_mut().item_spacing.x = 4.0;
                for (k, label, tip) in PUSH_OPERATIONS {
                    let on = self.values.operation == k;
                    let color = if on && OPERATIONS[k].0 == "cut" { style::pal().cut } else if on { style::pal().accent } else { style::pal().text_dim };
                    let b = egui::Button::new(egui::RichText::new(label).color(color).strong()).fill(if on { style::pal().accent_soft } else { style::pal().panel_soft }).corner_radius(12.0).min_size(egui::vec2(0.0, 30.0));
                    if ui.add(b).on_hover_text(tip).clicked() {
                        self.values.operation = k;
                    }
                }
                ui.spacing_mut().item_spacing.x = 8.0;
            }
            ui.separator();
            style::dim(ui, if region { t!("Höhe", "Height") } else { t!("Abstand", "Distance") });
            let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut distance).desired_width(90.0));
            apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let several = matches!(&push.target, PushTarget::Region { points, .. } if points.len() > 1);
            let hint = if !region && parse_mm(&distance).is_some_and(|d| d < 0.0) {
                t!("hineindrücken: nimmt Material weg", "push in: takes material away")
            } else if head_on {
                t!("Ansicht drehen, um den Pfeil zu ziehen", "Turn the view to drag the arrow")
            } else if region && !several {
                t!("Pfeil ziehen · weitere Flächen antippen fügt sie hinzu", "Drag the arrow · tap more regions to add them")
            } else {
                t!("Pfeil ziehen · minus = Gegenrichtung", "Drag the arrow · minus = the other way")
            };
            ui.label(egui::RichText::new(hint).size(11.0).color(style::pal().text_dim));
            if let PushTarget::Face(f) = &push.target {
                ui.label(egui::RichText::new(tf!("1 Fläche · {} mm²", "1 face · {} mm²", super::ops::decimal(self.view.face_area(f), 1))).size(11.0).color(style::pal().text_dim));
            }
            buttons.main(t!("Fertig", "Done"), true);
            buttons.cancel(t!("Abbrechen", "Cancel"));
        });
        apply |= pressed.main;
        cancel |= pressed.cancel;
        // a tap on empty space: Fertig, or just let go when there is nothing to do
        if std::mem::take(&mut self.empty_tap) {
            if parse_mm(&distance).is_some_and(|d| d.abs() > 1e-9) {
                apply = true;
            } else {
                cancel = true;
            }
        }
        if let Some(p) = self.push.as_mut() {
            p.distance = distance.clone();
        }
        if cancel {
            self.push = None;
            return;
        }
        if !apply {
            return;
        }
        let Some(d) = parse_mm(&distance) else {
            self.status = (t!("Bitte einen gültigen Abstand eingeben", "Please enter a valid distance").into(), true);
            return;
        };
        if d.abs() < 1e-9 {
            self.status = (t!("Der Abstand ist 0", "The distance is 0").into(), true);
            return;
        }
        let amount = format!("{} mm", d.abs());
        let done = match &push.target {
            PushTarget::Region { sketch, points } => {
                // exact_regions: build exactly the highlighted regions, never the whole profile
                let profiles: Vec<Value> = points.iter().map(|p| json!({ "point": p })).collect();
                // Automatisch: what touches no body becomes a body of its own (the
                // kernel would join it to the nearest one)
                let mut operation = OPERATIONS[self.values.operation].0;
                if operation == "auto" && !self.touches_a_body(&push.outline, push.normal, d) {
                    operation = "new";
                }
                let mut p = json!({ "sketch": sketch, "profiles": profiles, "exact_regions": true, "distance": amount, "operation": operation });
                if d < 0.0 {
                    p["direction"] = json!("negative");
                }
                let sketch = *sketch;
                self.run_heavy("solid.extrude", p, t!("Extrudiert", "Extruded"), move |app| app.keep_sketch_shown(sketch));
                true
            }
            PushTarget::Face(f) => self.pull_face(f, d),
        };
        if done {
            self.push = None;
        }
    }

    /// Does the solid the regions `outline` make, pushed `d` along `normal`, reach any body
    /// (boxes overlapping or touching)? Unsure (no answer from the kernel): yes.
    fn touches_a_body(&mut self, outline: &[Vec<Vec<Vec3>>], normal: Vec3, d: f64) -> bool {
        let pts: Vec<Vec3> = outline.iter().flatten().flatten().flat_map(|p| [*p, *p + normal * d]).collect();
        let Some(first) = pts.first() else { return true };
        let (mut lo, mut hi) = (*first, *first);
        for p in &pts {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let Ok(m) = self.session.execute("inspect.measure", &json!({})) else { return true };
        let tol = 1e-3;
        m["bodies"].as_array().into_iter().flatten().any(|b| {
            let bb = &b["bbox"];
            let axis = |k: usize| -> Option<bool> { Some(lo_hi(bb, k)?.0 <= [hi.x, hi.y, hi.z][k] + tol && lo_hi(bb, k)?.1 >= [lo.x, lo.y, lo.z][k] - tol) };
            (0..3).all(|k| axis(k).unwrap_or(true))
        })
    }

    /// Does the arrow take material away? Abziehen chosen, or a face pushed in.
    pub(super) fn push_cuts(&self, push: &Push, d: f64) -> bool {
        match push.target {
            PushTarget::Region { .. } => OPERATIONS[self.values.operation].0 == "cut",
            PushTarget::Face(_) => d < 0.0,
        }
    }

    /// A sketch with more regions than the one just extruded stays on screen, so its other
    /// regions can be extruded too (the kernel hides a sketch once a feature uses it), unless
    /// the user hid it. Set directly rather than by a command: showing it again is not a step
    /// of its own that Undo would have to take back first.
    fn keep_sketch_shown(&mut self, id: u64) {
        let regions = self.session.world_state().ok().and_then(|st| st.sketch(id).map(|ss| ss.profiles.len())).unwrap_or(0);
        let v = &mut self.session.visibility;
        if regions > 1 && !v.shown_sketches.contains(&id) && !v.hidden_sketches.contains(&id) {
            v.shown_sketches.push(id);
            self.view.stale = true;
            self.revision += 1;
        }
    }

    /// Bottom centre while a shape is picked by its centre: move it by typed values.
    pub(super) fn move_bar(&mut self, ctx: &egui::Context) {
        let Some(mut sel) = self.move_sel.clone() else { return };
        let mut apply = false;
        let mut cancel = false;
        let mut action: Option<(&'static str, Value, &str)> = None;
        let (_, pressed) = style::tool_bar(ctx, "movebar", |ui, buttons| {
            ui.label(egui::RichText::new(t!("Form", "Shape")).strong());
            ui.separator();
            // where its centre is, and its sizes: typed and applied together
            for (name, value) in [("X", &mut sel.x), ("Y", &mut sel.y)].into_iter().chain(sel.sizes.iter_mut().map(|s| (s.name, &mut s.value))) {
                style::dim(ui, name);
                let e = super::keypad::number(ui, egui::TextEdit::singleline(value).desired_width(76.0));
                apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            }
            buttons.main(t!("Übernehmen", "Apply"), true);
            ui.separator();
            // the shape can also be turned, mirrored and repeated in the sketch
            super::keypad::number(ui, egui::TextEdit::singleline(&mut sel.angle).desired_width(44.0));
            if ui.button(t!("° drehen", "° turn")).clicked()
                && let Ok(a) = sel.angle.trim().trim_end_matches('°').replace(',', ".").parse::<f64>()
            {
                action = Some(("sketch.transform", json!({ "entities": sel.shape.curves, "angle": a, "center": sel.shape.center }), t!("Gedreht", "Turned")));
            }
            for (axis, label) in [("y", t!("Spiegeln an Y", "Mirror at Y")), ("x", t!("Spiegeln an X", "Mirror at X"))] {
                if ui.button(label).on_hover_text(t!("An der Achse der Skizze spiegeln (Kopie)", "Mirror at the sketch's axis (copy)")).clicked() {
                    action = Some(("sketch.mirror", json!({ "entities": sel.shape.curves, "line": axis }), t!("Gespiegelt", "Mirrored")));
                }
            }
            ui.separator();
            super::keypad::number(ui, egui::TextEdit::singleline(&mut sel.count).desired_width(32.0));
            style::dim(ui, "×");
            super::keypad::number(ui, egui::TextEdit::singleline(&mut sel.spacing).desired_width(60.0));
            let count = sel.count.trim().parse::<u32>().ok().filter(|c| *c >= 2);
            if ui.button(t!("Reihe", "Row")).on_hover_text(t!("Als Reihe entlang X wiederholen", "Repeat as a row along X")).clicked()
                && let (Some(n), Some(d)) = (count, parse_mm(&sel.spacing))
            {
                action = Some(("sketch.pattern.rectangular", json!({ "entities": sel.shape.curves, "count": n, "spacing": d }), t!("Als Reihe wiederholt", "Repeated as a row")));
            }
            if ui.button(t!("Kreis", "Circle")).on_hover_text(t!("Rund um den Ursprung der Skizze wiederholen", "Repeat around the sketch's origin")).clicked()
                && let Some(n) = count
            {
                action = Some(("sketch.pattern.circular", json!({ "entities": sel.shape.curves, "center": [0.0, 0.0], "count": n }), t!("Im Kreis wiederholt", "Repeated in a circle")));
            }
            buttons.cancel(t!("Abbrechen", "Cancel"));
        });
        apply |= pressed.main;
        cancel |= pressed.cancel;
        self.move_sel = Some(sel.clone());
        if let Some((cmd, p, ok)) = action {
            if self.run(cmd, p, ok) {
                self.move_sel = None;
            }
            return;
        }
        if cancel {
            self.move_sel = None;
        } else if apply {
            let Some([dx, dy]) = sel.shift() else {
                self.status = (t!("Bitte gültige Werte für X und Y eingeben", "Please enter valid values for X and Y").into(), true);
                return;
            };
            // the sizes first (a size keeps the centre where it is), then the move
            for s in sel.sizes.iter().filter(|s| s.value != s.was) {
                if !self.set_size(&s.curve, s.kind, &s.value) {
                    return;
                }
            }
            if (dx.abs() > 1e-9 || dy.abs() > 1e-9) && !self.move_shape(&sel.shape.curves, [dx, dy]) {
                return;
            }
            self.move_sel = None;
        }
    }
}

/// One axis of a measured body's box: its min and max.
fn lo_hi(bb: &Value, k: usize) -> Option<(f64, f64)> {
    Some((bb["min"][k].as_f64()?, bb["max"][k].as_f64()?))
}

