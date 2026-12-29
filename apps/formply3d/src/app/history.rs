//! The side card's history: the design's features in order, and the inputs of the one opened
//! (a length, a radius …) to edit, linked to design parameters where they use one.

use super::*;

/// One editable input of a feature (a length, a radius, an angle ...).
#[derive(Clone, Debug)]
pub(super) struct InputEdit {
    label: String,
    param: String,
    value: String,
    /// The kernel's unit of the input ("mm", "deg", or "" for a count): decides what a bare
    /// number typed gets appended, so an angle or a count keeps no length unit.
    unit: String,
    /// The design parameter the input refers to (its expression is just that name):
    /// editing then changes the parameter, so every feature using it follows.
    linked: Option<(String, String)>,
}

/// A step of the history as its row shows it.
struct Row {
    id: u64,
    name: String,
    suppressed: bool,
    is_sketch: bool,
    label: String,
    /// Why the kernel could not compute the step with its values, when it could not: the model
    /// goes on without it, so its row says so.
    failed: Option<String>,
}

impl Row {
    fn of(f: &cad_engine::doc::Feature, failed: Option<String>) -> Row {
        Row { id: f.id, name: f.name.clone(), suppressed: f.suppressed, is_sketch: matches!(f.kind, cad_engine::doc::FeatureKind::Sketch { .. }), label: step_label(f), failed }
    }
}

impl FormPlyApp {
    /// Verlauf: the design's features in order, in the side card `at` (opened from the left rail).
    pub(super) fn history_card(&mut self, ctx: &egui::Context, at: super::bars::CardAt) {
        let width = super::bars::SIDE_CARD;
        super::bars::side_card(ctx, "history", at, t!("Verlauf", "History"), |ui, room| {
            let doc = self.session.design();
            if doc.features.is_empty() {
                style::dim(ui, t!("Noch leer. Starte mit einer Skizze.", "Still empty. Start with a sketch."));
            }
            // the step that made the body being moved, or the one opened (from a tap on its face),
            // marked and scrolled to so it is found (and changed or deleted) at once
            let marked = self.body_move().and_then(|m| self.creating_step(&m.body)).or(self.selected_feature);
            let scroll_to_marked = ctx.data_mut(|d| {
                let id = egui::Id::unique("history-marked");
                let changed = d.get_temp::<Option<u64>>(id) != Some(marked);
                d.insert_temp(id, marked);
                changed
            });
            let rows: Vec<Row> = doc.features.iter().map(|f| Row::of(f, self.step_error(f.id).map(crate::messages::step_failed))).collect();
            drop(doc);
            let mut action: Option<(&'static str, Value, String)> = None;
            let mut delete_shape: Option<(u64, Vec<String>, String)> = None;
            let mut delete: Option<(u64, String)> = None;
            let mut hot: Option<crate::direct::Shape> = None;
            // a step dragged up or down the list: its index while held, and once let go; the
            // rows' places say where to
            let (mut held, mut dropped) = (None, None);
            let mut places: Vec<egui::Rect> = Vec::new();
            let mut moved: Option<(usize, usize)> = None;
            // several steps picked with Ctrl+click are switched off or on together
            self.steps_picked.retain(|id| rows.iter().any(|r| r.id == *id && !r.is_sketch));
            if !self.steps_picked.is_empty() {
                let picked: Vec<u64> = self.steps_picked.iter().copied().collect();
                let count = plural(picked.len(), t!("Schritt gewählt", "step picked"), t!("Schritte gewählt", "steps picked"));
                let mut together = None;
                ui.horizontal_wrapped(|ui| {
                    style::dim(ui, &count);
                    if ui.small_button(t!("Ausschalten", "Switch off")).clicked() {
                        together = Some(true);
                    }
                    if ui.small_button(t!("Einschalten", "Switch on")).clicked() {
                        together = Some(false);
                    }
                    if ui.small_button("✕").on_hover_text(t!("Auswahl aufheben", "Clear the selection")).clicked() {
                        self.steps_picked.clear();
                    }
                });
                if let Some(off) = together {
                    let done = if off { t!("ausgeschaltet", "switched off") } else { t!("eingeschaltet", "switched on") };
                    action = Some(("timeline.suppress", json!({ "features": picked, "suppressed": off }), format!("{count}: {done}")));
                    self.steps_picked.clear();
                }
            }
            let mut select: Option<Option<u64>> = None;
            // a new id whenever the number of rows changes: the area takes its new height at once
            // (it would otherwise keep the old one and hide the newest row below)
            // the shapes listed under unfolded sketches are rows too
            let unfolded: Vec<u64> = rows.iter().filter(|r| r.is_sketch && self.unfolded.contains(&r.id)).map(|r| r.id).collect();
            let shape_rows: usize = unfolded.into_iter().map(|id| self.shapes_of_sketch(id).len().max(1)).sum();
            // and the reference pictures under a heading of their own
            let pictures = self.session.doc.canvases.len();
            let picture_rows = if pictures > 0 { pictures as f32 * 40.0 + 24.0 } else { 0.0 };
            egui::ScrollArea::vertical()
                .id_salt(("history", rows.len(), shape_rows, pictures))
                .auto_shrink([false, true])
                .stick_to_bottom(true)
                // as tall as the rows need (a guess on the safe side: it only matters while
                // the rows do not all fit), up to the window's height
                .min_scrolled_height((rows.len() as f32 * 46.0 + shape_rows as f32 * 32.0 + picture_rows).min(room))
                .max_height(room)
                .show(ui, |ui| {
                for (index, Row { id, name, suppressed, is_sketch, label, failed }) in rows.iter().enumerate() {
                    let active = self.session.active_sketch == Some(*id);
                    let open = self.selected_feature == Some(*id);
                    let fill = if active || open || marked == Some(*id) || self.steps_picked.contains(id) { style::pal().accent_soft } else { style::pal().panel_soft };
                    let resp = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                        ui.set_width(width - 44.0);
                        let mut text = egui::RichText::new(label.as_str());
                        if *suppressed {
                            text = text.strikethrough().color(style::pal().text_dim);
                        }
                        if active || open {
                            text = text.color(style::pal().accent).strong();
                        }
                        let mut head = None;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if *is_sketch {
                                // ▸ / ▾: the sketch's shapes, listed below it
                                let unfolded = self.unfolded.contains(id);
                                if fold_button(ui, unfolded).on_hover_text(if unfolded { t!("Formen ausblenden", "Hide the shapes") } else { t!("Formen der Skizze zeigen", "Show the sketch's shapes") }).clicked() {
                                    if unfolded {
                                        self.unfolded.remove(id);
                                    } else {
                                        self.unfolded.insert(*id);
                                    }
                                }
                            }
                            head = Some(ui.add(egui::Label::new(text).sense(egui::Sense::click())));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // the bin: the step deleted (Undo brings it back); not the
                                // sketch being drawn, which Verwerfen throws away
                                if !active {
                                    let (r, bin) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                                    icons::paint(ui.painter(), r.shrink(4.0), Icon::Trash, if bin.hovered() { style::pal().accent } else { style::pal().text_dim });
                                    if bin.on_hover_text(t!("Diesen Schritt löschen", "Delete this step")).clicked() {
                                        delete = Some((*id, label.clone()));
                                    }
                                }
                                if let Some(why) = failed {
                                    let (r, warn) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                                    icons::paint(ui.painter(), r.shrink(4.0), Icon::Warning, style::pal().accent);
                                    warn.on_hover_text(why.as_str());
                                }
                                if *is_sketch {
                                    // the eye: the sketch shown or hidden (the bodies made from it stay)
                                    let shown = cad_engine::view::sketch_shown(&self.session, *id);
                                    let (r, eye) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                                    icons::paint(ui.painter(), r.shrink(3.0), if shown { Icon::Eye } else { Icon::EyeOff }, if shown { style::pal().icon } else { style::pal().text_dim });
                                    if eye.on_hover_text(if shown { t!("Skizze ausblenden", "Hide the sketch") } else { t!("Skizze einblenden", "Show the sketch") }).clicked() {
                                        let done = if shown { tf!("{label} ausgeblendet", "{label} hidden") } else { tf!("{label} eingeblendet", "{label} shown") };
                                        action = Some(("browser.visibility", json!({ "items": [name], "visible": !shown }), done));
                                    }
                                }
                            });
                        });
                        if head.is_some_and(|h| h.clicked()) {
                            // with Ctrl, a step is picked to switch off or on with others;
                            // a plain click opens it
                            if ui.input(|i| i.modifiers.command) && !*is_sketch {
                                if !self.steps_picked.remove(id) {
                                    self.steps_picked.insert(*id);
                                }
                            } else {
                                select = Some(if open { None } else { Some(*id) });
                            }
                        }
                        if *is_sketch && self.unfolded.contains(id) {
                            self.shape_rows(ui, *id, &mut delete_shape, &mut hot);
                        }
                        if !open {
                            return;
                        }
                        if let Some(why) = failed {
                            ui.label(egui::RichText::new(why.as_str()).size(11.5).color(style::pal().accent));
                        }
                        // the feature's inputs, editable
                        if self.inputs_for != Some((*id, self.revision)) {
                            self.inputs = self.feature_inputs(*id);
                            self.inputs_for = Some((*id, self.revision));
                        }
                        for input in &mut self.inputs {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&input.label).size(12.0).color(style::pal().text_dim));
                                let e = super::keypad::number(ui, egui::TextEdit::singleline(&mut input.value).desired_width(80.0));
                                if let Some((name, _)) = &input.linked {
                                    e.clone().on_hover_text(tf!("Parameter „{name}“: ändert alle Elemente, die ihn nutzen", "Parameter “{name}”: changes every feature that uses it"));
                                    ui.label(egui::RichText::new(name).size(11.0).color(style::pal().accent));
                                }
                                if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    let target = input.linked.as_ref().map_or(input.param.clone(), |(n, _)| n.clone());
                                    action = Some(("parameters.change", json!({ "name": target, "expression": with_param_unit(&input.value, &input.unit) }), tf!("{} geändert", "{} changed", input.label)));
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if self.inputs_kind(*id) == "sketch" && ui.small_button(t!("Bearbeiten", "Edit")).clicked() {
                                action = Some(("sketch.edit", json!({ "sketch": id }), t!("Skizze geöffnet", "Sketch opened").into()));
                            }
                            // a sketch hides with its eye; a step is switched off (and on) here
                            let hide = if *suppressed { t!("Einschalten", "Switch on") } else { t!("Ausschalten", "Switch off") };
                            if !*is_sketch && ui.small_button(hide).on_hover_text(t!("Den Schritt aus- oder wieder einschalten: das Modell wird ohne ihn berechnet", "Switch the step off or on again: the model is computed without it")).clicked() {
                                action = Some(("timeline.suppress", json!({ "feature": id, "suppressed": !suppressed }), format!("{label}: {hide}")));
                            }
                        });
                    });
                    if scroll_to_marked && marked == Some(*id) {
                        resp.response.scroll_to_me(None);
                    }
                    // the row is also the grip to move its step by (not under a finger, which
                    // scrolls the list by dragging)
                    if !crate::platform::MOBILE {
                        places.push(resp.response.rect);
                        let grip = ui.interact(resp.response.rect, egui::Id::unique(("history-step", *id)), egui::Sense::drag());
                        if grip.dragged() {
                            held = Some(index);
                        }
                        if grip.drag_stopped() {
                            dropped = Some(index);
                        }
                    }
                }
                // where the step held would go: the slot before the first row whose middle is
                // below the pointer. A line shows it; let go there, the step moves
                if let Some(from) = held.or(dropped)
                    && let Some(at) = ui.ctx().pointer_interact_pos()
                {
                    let slot = places.iter().filter(|r| r.center().y < at.y).count();
                    let to = if slot > from { slot - 1 } else { slot };
                    if dropped.is_some() {
                        moved = (to != from).then_some((from, to));
                    } else if ui.input(|i| i.pointer.is_decidedly_dragging()) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        if to != from {
                            let y = places.get(slot).map_or_else(|| places[slot - 1].bottom() + 2.0, |r| r.top() - 2.0);
                            ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(2.0, style::pal().accent));
                        }
                    }
                }
                // the reference pictures: part of the design, outside the order of the steps
                if !self.session.doc.canvases.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(t!("Referenzbilder", "Reference pictures")).size(11.0).color(style::pal().text_dim));
                    self.reference_rows(ui, width);
                }
            });
            if let Some(sel) = select {
                self.selected_feature = sel;
            }
            if let Some(shape) = hot {
                self.paint_shape_hint(ctx, &shape);
            }
            if let Some((id, label)) = delete {
                self.delete_step(id, &label);
            }
            if let Some((from, to)) = moved {
                let Row { id, label, .. } = &rows[from];
                // the kernel refuses a place where a step that works would stop working
                self.run_heavy("timeline.reorder", json!({ "feature": id, "position": to }), &tf!("{label} verschoben", "{label} moved"), |_| {});
            }
            if let Some((sketch, curves, label)) = delete_shape {
                self.run_heavy_steps(delete_shape_commands(sketch, &curves), &tf!("{label} gelöscht", "{label} deleted"), |_| {});
            }
            if let Some((cmd, params, ok)) = action {
                if cmd == "browser.visibility" {
                    self.run(cmd, params, &ok);
                } else if cmd == "sketch.edit" {
                    if self.run(cmd, params, &ok) {
                        self.set_tool(Tool::Rectangle);
                        self.view.look_at_sketch(&self.session);
                    }
                } else {
                    // a changed step rebuilds what follows: off the window thread
                    self.run_heavy(cmd, params, &ok, |_| {});
                }
            }
        });
    }

    /// Opens or closes the Verlauf card, kept for the next start.
    pub(super) fn show_history(&mut self, open: bool) {
        if self.prefs.history_open != open {
            self.prefs.history_open = open;
            self.prefs.save();
        }
    }

    /// The step that made the face at `at` on screen (a face's name begins with its step's id),
    /// when that step is changed in the Verlauf rather than by pulling the face: a round, a
    /// bevel, embossed text, a hole, a thread …
    pub(super) fn edited_step_at(&self, at: egui::Pos2) -> Option<u64> {
        use cad_engine::doc::FeatureKind as K;
        let face = self.view.face_at(at)?;
        let state = self.session.world_state().ok()?;
        let name = cad_engine::doc::naming::face_names_at(&state, &[cad_record::Vec3::new(face.point[0], face.point[1], face.point[2])]).pop()?;
        let id: u64 = name.strip_prefix('F')?.split(':').next()?.parse().ok()?;
        let doc = self.session.design();
        let kind = &doc.features.iter().find(|f| f.id == id)?.kind;
        // only the steps one changes rather than pulls: a tap on a round, a bevel or embossed
        // text opens its step. The faces of a shell, a hole, a rib … stay free for pulling.
        matches!(kind, K::Fillet { .. } | K::Chamfer { .. } | K::Emboss { .. }).then_some(id)
    }

    /// The history step that made a body.
    fn creating_step(&self, body: &str) -> Option<u64> {
        self.session.world_state().ok()?.bodies.iter().find(|b| b.name == body).map(|b| b.feature)
    }

    /// Deletes a step of the history, unless later steps build on it: then it says which, and
    /// nothing changes.
    fn delete_step(&mut self, id: u64, label: &str) {
        let blocked: Vec<String> = match self.session.execute("timeline.dependents", &json!({ "feature": id })) {
            Ok(v) => v["would_fail"].as_array().into_iter().flatten().filter_map(Value::as_str).map(feature_name).collect(),
            Err(e) => {
                self.status = (tf!("Nicht möglich: {}", "Not possible: {}", crate::messages::for_user(&e.to_string())), true);
                return;
            }
        };
        if !blocked.is_empty() {
            let on = blocked.join(", ");
            self.status = (tf!("{label} lässt sich nicht löschen: {on} baut darauf auf", "{label} cannot be deleted: {on} builds on it"), true);
            return;
        }
        self.run_heavy("timeline.delete", json!({ "feature": id }), &tf!("{label} gelöscht", "{label} deleted"), |app| app.selected_feature = None);
    }

    /// An unfolded sketch's shapes, each with its size and a bin; pointing at one shows it in
    /// the view.
    fn shape_rows(&mut self, ui: &mut egui::Ui, id: u64, delete: &mut Option<(u64, Vec<String>, String)>, hot: &mut Option<crate::direct::Shape>) {
        let shapes = self.shapes_of_sketch(id);
        if shapes.is_empty() {
            ui.label(egui::RichText::new(t!("Keine Formen", "No shapes")).size(11.0).color(style::pal().text_dim));
        }
        for shape in shapes.iter() {
            let label = shape_label(shape.kind);
            let row = ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.label(egui::RichText::new(&label).size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, bin) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                    let over = bin.hovered();
                    icons::paint(ui.painter(), r.shrink(4.0), Icon::Trash, if over { style::pal().accent } else { style::pal().text_dim });
                    if bin.on_hover_text(t!("Diese Form löschen", "Delete this shape")).clicked() {
                        *delete = Some((id, shape.curves.clone(), label.clone()));
                    }
                });
            });
            if row.response.hovered() || ui.rect_contains_pointer(row.response.rect) {
                *hot = Some(shape.clone());
            }
        }
    }

    /// The shapes of sketch `id`, worked out once per revision.
    fn shapes_of_sketch(&mut self, id: u64) -> std::rc::Rc<Vec<crate::direct::Shape>> {
        match self.sketch_shapes.get(&id) {
            Some((rev, shapes)) if *rev == self.revision => shapes.clone(),
            _ => {
                let shapes = std::rc::Rc::new(crate::direct::shapes_of(&self.session, id));
                self.sketch_shapes.insert(id, (self.revision, shapes.clone()));
                shapes
            }
        }
    }

    /// The shape pointed at in the history, outlined in the view.
    fn paint_shape_hint(&self, ctx: &egui::Context, shape: &crate::direct::Shape) {
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("shape_hint"))).with_clip_rect(self.view.rect);
        for line in &shape.outline {
            let pts: Vec<egui::Pos2> = line.iter().filter_map(|q| self.view.project(shape.frame.at(*q))).collect();
            painter.add(egui::Shape::line(pts, egui::Stroke::new(3.0, style::pal().accent)));
        }
    }

    /// The editable inputs of a feature (empty for one without, e.g. a sketch).
    pub(super) fn feature_inputs(&mut self, id: u64) -> Vec<InputEdit> {
        let Ok(r) = self.session.execute("timeline.inspect", &json!({ "feature": id })) else { return Vec::new() };
        self.kinds.insert(id, r["type"].as_str().unwrap_or_default().to_string());
        let params = self.session.execute("parameters.list", &json!({})).unwrap_or(Value::Null);
        let param_value = |name: &str| -> Option<String> {
            let list = params["parameters"].as_array().or_else(|| params.as_array())?;
            let p = list.iter().find(|p| p["name"].as_str() == Some(name))?;
            Some(p["expression"].as_str().or_else(|| p["value"].as_str()).map(str::to_string).unwrap_or_else(|| p["value"].to_string()))
        };
        r["inputs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|i| {
                        let expr = i["expression"].as_str().unwrap_or_default().to_string();
                        let linked = is_name(&expr).then(|| param_value(&expr).map(|v| (expr.clone(), v))).flatten();
                        let value = linked.as_ref().map_or(expr, |(_, v)| v.clone());
                        let unit = i["unit"].as_str().unwrap_or_default().to_string();
                        let value = if unit == "deg" { shown_deg(&value) } else { value };
                        Some(InputEdit { label: input_label(i["label"].as_str()?), param: i["param"].as_str()?.to_string(), value, unit, linked })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn inputs_kind(&self, id: u64) -> &str {
        self.kinds.get(&id).map_or("", String::as_str)
    }

    /// The kernel's reason why step `id` could not be computed with its values, if it could not.
    pub(super) fn step_error(&self, id: u64) -> Option<&str> {
        self.session.model.result(id)?.error.as_deref()
    }
}

/// Deleting shapes (their curves) from a sketch that is not open: opened, deleted, closed, as
/// one step.
pub(crate) fn delete_shape_commands(sketch: u64, curves: &[String]) -> Vec<(String, Value)> {
    vec![("sketch.edit".into(), json!({ "sketch": sketch })), ("sketch.delete".into(), json!({ "entities": curves })), ("sketch.finish".into(), json!({}))]
}

/// ▸ folded, ▾ unfolded (drawn: the font has no triangles).
pub(super) fn fold_button(ui: &mut egui::Ui, unfolded: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::click());
    let c = r.center();
    let color = if resp.hovered() { style::pal().accent } else { style::pal().text_dim };
    let pts = if unfolded { vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)] } else { vec![c + egui::vec2(-2.0, -4.0), c + egui::vec2(3.0, 0.0), c + egui::vec2(-2.0, 4.0)] };
    ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    resp
}

/// Is `s` a bare parameter name (not a number or an expression)?
pub(super) fn is_name(s: &str) -> bool {
    let s = s.trim();
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// The kernel's input names in the window's language.
pub(super) fn input_label(label: &str) -> String {
    let l = label.to_ascii_lowercase();
    let t = match l.as_str() {
        "distance" => t!("Abstand", "Distance"),
        "distance 2" | "second distance" => t!("Zweiter Abstand", "Second distance"),
        "radius" => "Radius",
        "angle" => t!("Winkel", "Angle"),
        "diameter" => t!("Durchmesser", "Diameter"),
        "depth" => t!("Tiefe", "Depth"),
        "thickness" => t!("Dicke", "Thickness"),
        "height" => t!("Höhe", "Height"),
        "width" => t!("Breite", "Width"),
        "length" => t!("Länge", "Length"),
        "count" | "quantity" => t!("Anzahl", "Count"),
        "quantity 2" => t!("Anzahl (2. Richtung)", "Count (2nd direction)"),
        "spacing" => t!("Abstand", "Distance"),
        "spacing 2" => t!("Abstand (2. Richtung)", "Distance (2nd direction)"),
        "offset" => t!("Versatz", "Offset"),
        "taper" | "draft" | "draft angle" => t!("Schräge", "Taper"),
        "total angle" => t!("Winkel", "Angle"),
        "angle 2" => t!("Zweiter Winkel", "Second angle"),
        "twist" => t!("Verdrehung", "Twist"),
        "scale" | "scale factor" => t!("Faktor", "Factor"),
        "top radius" => t!("Radius oben", "Top radius"),
        "major radius" => t!("Ringradius", "Ring radius"),
        "minor radius" => t!("Rohrradius", "Tube radius"),
        "thread depth" => t!("Gewindetiefe", "Thread depth"),
        "chamfer angle" => t!("Fasenwinkel", "Chamfer angle"),
        "chamfer depth" => t!("Fasentiefe", "Chamfer depth"),
        _ => return label.to_string(),
    };
    t.to_string()
}
