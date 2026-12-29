//! Referenzbild: a photo or drawing laid on a plane to draw over (the kernel's canvas). It lies on
//! the ground (top view), upright on the front or side plane, on the open sketch's plane or on a
//! flat face; it is listed in the Verlauf, and can be sized, turned, faded and moved, its scale set
//! from a stretch of known length, and its outline traced into a sketch. Like a sketch it is
//! part of the design, and every change is an undo step.

use super::*;
use crate::i18n::Text;

/// The origin planes a Referenzbild can be laid on from its window, and the view that faces each.
const PLANES: [(&str, Text, StandardView); 3] = [
    ("XY", Text::new("Boden", "Ground"), StandardView::Top),
    ("XZ", Text::new("Vorne", "Front"), StandardView::Front),
    ("YZ", Text::new("Seite", "Side"), StandardView::Right),
];

/// The image formats a Referenzbild can be made from.
pub(super) const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "svg"];

/// The open Referenzbild window: which image, the field values while they are edited, and the
/// scale being set.
#[derive(Clone, Debug)]
pub(super) struct RefUi {
    pub canvas: u64,
    width: f64,
    angle: f64,
    opacity: f64,
    center: [f64; 2],
    /// Setting the scale: the points tapped on the image (plane coordinates) and the true length.
    scale: Option<(Vec<[f64; 2]>, f64)>,
}

impl RefUi {
    pub(super) fn of(c: &cad_engine::doc::canvas::Canvas) -> RefUi {
        RefUi { canvas: c.id, width: c.width, angle: c.angle.to_degrees(), opacity: c.opacity, center: [c.center.x, c.center.y], scale: None }
    }
}

/// An angle for the status line ("12,5").
fn degrees(a: f64) -> String {
    let s = format!("{}", (a * 10.0).round() / 10.0 + 0.0);
    if crate::i18n::english() { s } else { s.replace('.', ",") }
}

/// A length field: one decimal, the window's decimal mark, no "-0".
fn length<'a>(value: &'a mut f64, prefix: &str) -> egui::DragValue<'a> {
    let prefix = prefix.to_string();
    egui::DragValue::new(value)
        .speed(0.5)
        .custom_formatter(move |v, _| {
            let s = format!("{prefix}{} mm", (v * 10.0).round() / 10.0 + 0.0);
            if crate::i18n::english() { s } else { s.replace('.', ",") }
        })
        .custom_parser(|s| s.replace(',', ".").trim_start_matches(['X', 'Y', ' ']).trim_end_matches("mm").trim().parse().ok())
}

/// Whether `path` is an image a Referenzbild can be made from.
pub(super) fn is_image(path: &str) -> bool {
    let lower = path.to_lowercase();
    IMAGE_EXTS.iter().any(|e| lower.ends_with(&format!(".{e}")))
}

impl FormPlyApp {
    /// The toolbar button: the window on the newest image, or a new image when there is none;
    /// pressed again, the window closes (the image stays).
    pub(super) fn reference_button(&mut self) {
        if self.reference.take().is_some() {
            return;
        }
        match self.session.doc.canvases.last() {
            Some(c) => self.reference = Some(RefUi::of(c)),
            None => self.pick_reference(None),
        }
    }

    /// Asks for an image to lay on `plane` (the ground when None). On the iPad the app's own
    /// list answers later, through [`FormPlyApp::open_chosen`].
    pub(super) fn pick_reference(&mut self, plane: Option<Value>) {
        self.reference_plane = plane;
        if crate::platform::pick_picture() {
            return;
        }
        if let Some(path) = self.file_dialog().add_filter(t!("Bilder", "Pictures"), &IMAGE_EXTS).pick_file() {
            self.insert_reference(&path.to_string_lossy());
        }
    }

    /// Lays the image at `path` on the chosen plane (else the open sketch's, else the ground),
    /// about as wide as the model, half see-through.
    pub(super) fn insert_reference(&mut self, path: &str) {
        let sketch = crate::viewport::View::sketch_frame(&self.session).map(|f| json!({ "origin": [f.origin.x, f.origin.y, f.origin.z], "x_dir": [f.x.x, f.x.y, f.x.z], "y_dir": [f.y.x, f.y.y, f.y.z] }));
        let plane = self.reference_plane.take().or(sketch);
        let on_ground = plane.is_none();
        // on the ground: under the model's middle, a little wider than it
        let range = self.model_range();
        let width = range.map_or(100.0, |r| ((r[0].1 - r[0].0).max(r[1].1 - r[1].0) * 1.2 / 10.0).ceil().max(1.0) * 10.0);
        let name = std::path::Path::new(path).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let mut params = json!({ "path": path, "plane": plane.unwrap_or_else(|| json!("XY")), "width": width, "opacity": 0.5 });
        if !name.is_empty() && !self.session.doc.canvases.iter().any(|c| c.name == name) {
            params["name"] = json!(name);
        }
        if on_ground && let Some(r) = range {
            params["center"] = json!([((r[0].0 + r[0].1) / 2.0 * 10.0).round() / 10.0, ((r[1].0 + r[1].1) / 2.0 * 10.0).round() / 10.0]);
        }
        let Some(r) = self.run_value("canvas.insert", params, t!("Referenzbild eingelegt · mit „Maßstab setzen“ stimmen die Maße", "Reference picture laid in · “Set scale” makes its sizes true")) else { return };
        let id = r["canvas"].as_u64();
        if let Some(c) = self.session.doc.canvases.iter().find(|c| Some(c.id) == id) {
            self.reference = Some(RefUi::of(c));
        }
        if on_ground && !self.sketching() {
            self.view.set_standard(StandardView::Top);
        }
    }

    /// Esc: stops setting the scale, else closes the window (the image stays).
    pub(super) fn reference_escape(&mut self) -> bool {
        match self.reference.as_mut() {
            Some(r) if r.scale.is_some() => r.scale = None,
            Some(_) => self.reference = None,
            None => return false,
        }
        true
    }

    /// The plane the image lies on, as a frame (to tap points on it).
    fn reference_frame(&self, id: u64) -> Option<crate::direct::Frame> {
        let doc = &self.session.doc;
        let c = doc.canvases.iter().find(|c| c.id == id)?;
        let (vals, _) = doc.param_values();
        let p = doc.canvas_plane(&vals, c, &self.session.model.state()).ok()?;
        Some(crate::direct::Frame { origin: p.origin, x: p.x, y: p.y })
    }

    /// Setting the scale: a tap on the image takes the place of a click on the model.
    pub(super) fn reference_setting_scale(&self) -> bool {
        self.reference.as_ref().is_some_and(|r| r.scale.as_ref().is_some_and(|(pts, _)| pts.len() < 2))
    }

    /// After the view: while the scale is set, taps pick the stretch's ends; its line is drawn.
    pub(super) fn reference_after(&mut self, painter: &egui::Painter, clicked: &mut Option<crate::viewport::SketchPoint>) {
        let Some(r) = self.reference.as_ref() else { return };
        let Some((pts, _)) = r.scale.as_ref() else { return };
        let Some(frame) = self.reference_frame(r.canvas) else { return };
        let mut pts = pts.clone();
        if pts.len() < 2
            && let Some(at) = self.view.clicked_at.take()
        {
            *clicked = None;
            let (o, d) = self.view.ray(at);
            if let Some((q, _)) = frame.hit(o, d) {
                pts.push(q);
            }
        }
        // the line so far, to the pointer while the second end is still open
        let hover = (pts.len() == 1).then(|| painter.ctx().input(|i| i.pointer.hover_pos())).flatten().and_then(|p| {
            let (o, d) = self.view.ray(p);
            frame.hit(o, d).map(|(q, _)| q)
        });
        let screen: Vec<egui::Pos2> = pts.iter().chain(hover.as_ref()).filter_map(|q| self.view.project(frame.at(*q))).collect();
        if screen.len() == 2 {
            painter.line_segment([screen[0], screen[1]], egui::Stroke::new(2.0, style::pal().accent));
        }
        for p in &screen {
            painter.circle(*p, 5.0, egui::Color32::WHITE, egui::Stroke::new(2.0, style::pal().accent));
        }
        if let Some(r) = self.reference.as_mut()
            && let Some(s) = r.scale.as_mut()
        {
            s.0 = pts;
        }
    }

    /// The Referenzbild window, while it is open.
    pub(super) fn reference_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.reference.clone() else { return };
        // undone, or deleted elsewhere
        let Some(c) = self.session.doc.canvases.iter().find(|c| c.id == r.canvas).cloned() else {
            self.reference = None;
            return;
        };
        if self.reference_seen != self.revision {
            self.reference_seen = self.revision;
            let scale = r.scale.take();
            r = RefUi { scale, ..RefUi::of(&c) };
        }
        let id = json!(c.id);
        let mut edit: Option<(Value, String)> = None;
        let mut action: Option<(&str, Value, String)> = None;
        let (mut another, mut delete) = (false, false);
        // the view facing the plane the picture is moved to
        let mut face: Option<StandardView> = None;
        let mut cancel = false;
        let mut open = true;
        // to the right of the left rail and the Verlauf card, which now sits there
        let left = style::rails(ctx).0 + 12.0;
        egui::Window::new(t!("Referenzbild", "Reference picture")).id(egui::Id::unique("reference_window")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::LEFT_TOP, [left, 80.0]).show(ctx, |ui| {
            ui.set_width(270.0);
            style::dim(ui, &c.name);
            ui.add_space(4.0);
            let applied = |resp: &egui::Response| (resp.changed() && !resp.dragged()) || resp.drag_stopped();
            egui::Grid::new("reference_grid").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label(t!("Breite", "Width"));
                let w = super::keypad::number_drag(ui, !c.locked, length(&mut r.width, "").range(1.0..=100_000.0));
                if applied(&w) {
                    edit = Some((json!({ "width": r.width }), tf!("Referenzbild {} breit", "Reference picture {} wide", fmt_mm(r.width))));
                }
                ui.end_row();
                ui.label(t!("Drehung", "Rotation"));
                ui.horizontal(|ui| {
                    let a = super::keypad::number_drag(ui, !c.locked, egui::DragValue::new(&mut r.angle).speed(0.5).custom_formatter(|v, _| format!("{}°", degrees(v))).custom_parser(|s| s.replace(',', ".").trim_end_matches('°').trim().parse().ok()));
                    let quarter = ui.add_enabled(!c.locked, egui::Button::new("+90°")).clicked();
                    if quarter {
                        r.angle = (r.angle + 90.0) % 360.0;
                    }
                    if applied(&a) || quarter {
                        edit = Some((json!({ "angle": r.angle }), tf!("Referenzbild auf {}° gedreht", "Reference picture turned to {}°", degrees(r.angle))));
                    }
                });
                ui.end_row();
                ui.label(t!("Lage", "Position"));
                ui.horizontal(|ui| {
                    let x = super::keypad::number_drag(ui, !c.locked, length(&mut r.center[0], "X "));
                    let y = super::keypad::number_drag(ui, !c.locked, length(&mut r.center[1], "Y "));
                    if applied(&x) || applied(&y) {
                        edit = Some((json!({ "center": r.center }), t!("Referenzbild verschoben", "Reference picture moved").into()));
                    }
                });
                ui.end_row();
                ui.label(t!("Ebene", "Plane"));
                ui.horizontal(|ui| {
                    let on = |name: &str| matches!(&c.plane, cad_engine::doc::PlaneRef::Origin { name: n } if n == name);
                    for (name, label, view) in PLANES {
                        if ui.add_enabled(!c.locked, egui::Button::new(label.get()).selected(on(name))).clicked() && !on(name) {
                            edit = Some((json!({ "plane": name }), tf!("Referenzbild liegt jetzt: {}", "Reference picture now lies: {}", label.get())));
                            face = Some(view);
                        }
                    }
                });
                ui.end_row();
                ui.label(t!("Deckkraft", "Opacity"));
                let o = ui.add(egui::Slider::new(&mut r.opacity, 0.1..=1.0).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
                if applied(&o) {
                    edit = Some((json!({ "opacity": r.opacity }), t!("Deckkraft des Referenzbilds geändert", "Reference picture opacity changed").into()));
                }
                ui.end_row();
            });
            ui.add_space(6.0);
            match r.scale.as_mut() {
                None => {
                    if ui.add_enabled(!c.locked, egui::Button::new(t!("Maßstab setzen …", "Set scale …")).min_size(egui::vec2(ui.available_width(), 32.0))).on_hover_text(t!("Zwei Punkte einer bekannten Strecke im Bild antippen und ihre echte Länge eingeben", "Tap both ends of a stretch of known length in the picture and type its true length")).clicked() {
                        r.scale = Some((Vec::new(), 0.0));
                    }
                }
                Some((pts, mm)) => {
                    egui::Frame::new().fill(style::pal().accent_soft).corner_radius(8.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match pts.len() {
                            0 => ui.label(t!("Tippe im Bild auf den Anfang einer Strecke, deren Länge du kennst.", "Tap the start of a stretch in the picture whose length you know.")),
                            1 => ui.label(t!("Jetzt auf ihr Ende tippen.", "Now tap its end.")),
                            _ => {
                                let shown = ((pts[1][0] - pts[0][0]).hypot(pts[1][1] - pts[0][1]) * 10.0).round() / 10.0;
                                if *mm <= 0.0 {
                                    *mm = shown;
                                }
                                ui.label(tf!("Im Bild jetzt {}. Wie lang ist sie wirklich?", "{} in the picture now. How long is it really?", fmt_mm(shown)))
                            }
                        };
                        ui.horizontal(|ui| {
                            if pts.len() == 2 {
                                super::keypad::number_drag(ui, true, length(mm, "").speed(0.1).range(0.1..=100_000.0));
                            }
                            if ui.button(t!("Abbrechen", "Cancel")).clicked() {
                                cancel = true;
                            }
                            if pts.len() == 2 && style::main_button(ui, t!("Übernehmen", "Apply"), *mm > 0.0) {
                                action = Some(("canvas.calibrate", json!({ "canvas": c.id, "a": pts[0], "b": pts[1], "distance": *mm }), tf!("Maßstab gesetzt: die Strecke ist {} lang", "Scale set: the stretch is {} long", fmt_mm(*mm))));
                            }
                        });
                    });
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(t!("Umriss als Skizze", "Outline as sketch")).on_hover_text(t!("Zeichnet die Umrisse des Bildes als Skizze nach (für Logos und klare Zeichnungen)", "Traces the picture's outlines into a sketch (for logos and clear drawings)")).clicked() {
                    action = Some(("canvas.to_sketch", json!({ "canvas": c.id }), t!("Umriss als Skizze nachgezeichnet", "Outline traced into a sketch").into()));
                }
                let (label, msg) = if c.visible { (t!("Ausblenden", "Hide"), t!("Referenzbild ausgeblendet", "Reference picture hidden")) } else { (t!("Einblenden", "Show"), t!("Referenzbild eingeblendet", "Reference picture shown")) };
                if ui.button(label).clicked() {
                    edit = Some((json!({ "visible": !c.visible }), msg.into()));
                }
                another = ui.button(t!("Weiteres Bild …", "Another picture …")).clicked();
                delete = ui.add(egui::Button::new(egui::RichText::new(t!("Löschen", "Delete")).color(style::pal().accent))).clicked();
            });
        });
        if cancel {
            r.scale = None;
        }
        if let Some((mut params, msg)) = edit {
            params["canvas"] = id;
            if self.run("canvas.edit", params, &msg)
                && let Some(v) = face
                && !self.sketching()
            {
                self.view.set_standard(v);
            }
        }
        if let Some((cmd, params, msg)) = action
            && self.run(cmd, params, &msg)
        {
            r.scale = None;
        }
        self.reference = (open && !delete).then_some(r);
        if delete {
            self.run("canvas.delete", json!({ "canvas": c.id }), t!("Referenzbild gelöscht · Rückgängig holt es zurück", "Reference picture deleted · Undo brings it back"));
        }
        if another {
            self.pick_reference(None);
        }
    }

    /// The Referenzbilder at the end of the Verlauf: each with an eye and a bin; its name opens
    /// its window.
    pub(super) fn reference_rows(&mut self, ui: &mut egui::Ui, width: f32) {
        let canvases: Vec<(u64, String, bool)> = self.session.doc.canvases.iter().map(|c| (c.id, c.name.clone(), c.visible)).collect();
        let mut open = None;
        let mut action: Option<(&str, Value, String)> = None;
        for (id, name, visible) in canvases {
            let opened = self.reference.as_ref().is_some_and(|r| r.canvas == id);
            egui::Frame::new().fill(if opened { style::pal().accent_soft } else { style::pal().panel_soft }).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(width - 44.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Picture, style::pal().icon);
                    let mut text = egui::RichText::new(&name);
                    if opened {
                        text = text.color(style::pal().accent).strong();
                    }
                    if ui.add(egui::Label::new(text).sense(egui::Sense::click())).on_hover_text(t!("Referenzbild bearbeiten", "Edit the reference picture")).clicked() {
                        open = Some(id);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (r, bin) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                        icons::paint(ui.painter(), r.shrink(4.0), Icon::Trash, if bin.hovered() { style::pal().accent } else { style::pal().text_dim });
                        if bin.on_hover_text(t!("Referenzbild löschen", "Delete the reference picture")).clicked() {
                            action = Some(("canvas.delete", json!({ "canvas": id }), tf!("{name} gelöscht · Rückgängig holt es zurück", "{name} deleted · Undo brings it back")));
                        }
                        let (r, eye) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                        icons::paint(ui.painter(), r.shrink(3.0), if visible { Icon::Eye } else { Icon::EyeOff }, if visible { style::pal().icon } else { style::pal().text_dim });
                        if eye.on_hover_text(if visible { t!("Ausblenden", "Hide") } else { t!("Einblenden", "Show") }).clicked() {
                            let done = if visible { tf!("{name} ausgeblendet", "{name} hidden") } else { tf!("{name} eingeblendet", "{name} shown") };
                            action = Some(("canvas.edit", json!({ "canvas": id, "visible": !visible }), done));
                        }
                    });
                });
            });
        }
        if let Some(id) = open
            && let Some(c) = self.session.doc.canvases.iter().find(|c| c.id == id)
        {
            self.reference = Some(RefUi::of(c));
        }
        if let Some((cmd, params, msg)) = action {
            self.run(cmd, params, &msg);
        }
    }
}
