//! The menu on a right click (or a long press) in the view: what can be done with the body and
//! the face under the pointer, or with the view itself when nothing is there.

use super::body_list::COLORS;
use super::move_body::BodyMove;
use super::*;

/// How wide the menu is.
const MENU_W: f32 = 210.0;

/// What the menu was opened on.
#[derive(Clone, Debug)]
pub(super) struct ContextMenu {
    pub pos: egui::Pos2,
    /// The body under the pointer, and its middle.
    pub body: Option<(String, cad_record::Vec3)>,
    /// The face under the pointer, and whether it is flat (a sketch or a pull needs that).
    pub face: Option<(FacePick, bool)>,
    /// The menu was drawn once: a press outside it from now on closes it.
    pub shown: bool,
}

/// What a menu entry asks for (done once the menu is closed, outside its drawing).
enum Pick {
    SketchHere,
    Pull,
    Section,
    Template,
    Move,
    Color(&'static str, &'static str),
    Rename,
    Hide,
    Only,
    Delete,
    ShowAll,
    Fit,
    Picture,
    Drawing,
}

impl FormPlyApp {
    /// After the view: a right click opens the menu on what is under the pointer.
    pub(super) fn context_open(&mut self) {
        let Some(at) = self.view.context_at.take() else { return };
        // in a sketch a right click undoes the step begun (a long press is no right click there)
        if self.sketching() && self.input == super::touch::Input::Mouse {
            self.cancel_step();
        }
        if self.sketching() || matches!(self.mode, Mode::Op(_) | Mode::Body(_)) {
            return;
        }
        let body = self.body_at(at);
        let face = self.view.face_at(at).map(|f| {
            let flat = self.view.face_is_planar(&f);
            (f, flat)
        });
        self.context = Some(ContextMenu { pos: at, body, face, shown: false });
    }

    /// The open menu, and what was picked in it.
    pub(super) fn context_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.context.clone() else { return };
        let mut pick = None;
        let hidden_any = !self.session.visibility.hidden_bodies.is_empty();
        let area = egui::Area::new(egui::Id::unique("context_menu")).order(egui::Order::Foreground).fixed_pos(menu.pos + egui::vec2(4.0, 4.0)).constrain(true).show(ctx, |ui| {
            style::card().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_min_width(MENU_W);
                ui.set_max_width(MENU_W);
                ui.spacing_mut().item_spacing.y = 2.0;
                let item = |ui: &mut egui::Ui, pick: &mut Option<Pick>, icon: Icon, text: &str, what: Pick, danger: bool| {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(MENU_W, 30.0), egui::Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 7.0, if danger { style::pal().accent_soft } else { style::pal().panel_soft });
                    }
                    let color = if danger { style::pal().accent } else { style::pal().icon };
                    icons::paint(ui.painter(), egui::Rect::from_center_size(r.left_center() + egui::vec2(16.0, 0.0), egui::vec2(18.0, 18.0)), icon, color);
                    ui.painter().text(r.left_center() + egui::vec2(34.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), if danger { style::pal().accent } else { style::pal().text });
                    if resp.clicked() {
                        *pick = Some(what);
                    }
                };
                match &menu.body {
                    Some((body, _)) => {
                        ui.label(egui::RichText::new(feature_name(body)).strong().size(12.5).color(style::pal().text_dim));
                        ui.add_space(2.0);
                        if menu.face.as_ref().is_some_and(|(_, flat)| *flat) {
                            item(ui, &mut pick, Icon::Sketch, t!("Skizze auf dieser Fläche", "Sketch on this face"), Pick::SketchHere, false);
                            item(ui, &mut pick, Icon::Pull, t!("Fläche ziehen", "Pull face"), Pick::Pull, false);
                            item(ui, &mut pick, Icon::Section, t!("Schnitt parallel zur Fläche", "Section parallel to face"), Pick::Section, false);
                            item(ui, &mut pick, Icon::Picture, t!("Bild auf diese Fläche legen …", "Lay a picture on this face …"), Pick::Template, false);
                        }
                        item(ui, &mut pick, Icon::Move, t!("Bewegen/Drehen", "Move / rotate"), Pick::Move, false);
                        item(ui, &mut pick, Icon::Pointer, t!("Umbenennen", "Rename"), Pick::Rename, false);
                        // colours in a row
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (hex, name) in COLORS {
                                let Some(col) = super::body_list::hex_color(hex) else { continue };
                                let (r, b) = ui.allocate_exact_size(egui::vec2(16.0, 22.0), egui::Sense::click());
                                ui.painter().circle_filled(r.center(), 7.0, col);
                                ui.painter().circle_stroke(r.center(), 7.0, egui::Stroke::new(if b.hovered() { 2.0 } else { 1.0 }, if b.hovered() { style::pal().accent } else { style::pal().line }));
                                if b.on_hover_text(name).clicked() {
                                    pick = Some(Pick::Color(hex, name.get()));
                                }
                            }
                        });
                        item(ui, &mut pick, Icon::EyeOff, t!("Ausblenden", "Hide"), Pick::Hide, false);
                        item(ui, &mut pick, Icon::Eye, t!("Nur diesen zeigen", "Show only this one"), Pick::Only, false);
                        ui.separator();
                        item(ui, &mut pick, Icon::Trash, t!("Löschen", "Delete"), Pick::Delete, true);
                    }
                    None => {
                        item(ui, &mut pick, Icon::Fit, t!("Alles einpassen", "Fit all"), Pick::Fit, false);
                        if hidden_any {
                            item(ui, &mut pick, Icon::Eye, t!("Alles einblenden", "Show all"), Pick::ShowAll, false);
                        }
                        item(ui, &mut pick, Icon::Export, t!("Bild speichern …", "Save picture …"), Pick::Picture, false);
                        item(ui, &mut pick, Icon::Dimension, t!("Zeichnung als PDF …", "Drawing as PDF …"), Pick::Drawing, false);
                    }
                }
            });
        });
        // a press elsewhere, or Esc, closes the menu without doing anything
        let outside = menu.shown && ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.context = None;
            return;
        }
        if let Some(m) = self.context.as_mut() {
            m.shown = true;
        }
        let Some(pick) = pick else { return };
        self.context = None;
        let body = menu.body.as_ref().map(|(b, _)| b.clone());
        let name = body.as_deref().map(feature_name).unwrap_or_default();
        match pick {
            Pick::SketchHere => {
                if let Some((face, _)) = menu.face {
                    self.sketch_on_face(&face);
                }
            }
            Pick::Pull => {
                if let Some((face, _)) = menu.face {
                    self.set_mode(Mode::Op(ops::Op::Pull(face)));
                }
            }
            Pick::Section => {
                if let Some((face, _)) = menu.face {
                    self.section_on_face(&face);
                }
            }
            Pick::Template => {
                if let Some((face, _)) = menu.face {
                    self.pick_reference(Some(json!({ "face": face.point })));
                }
            }
            Pick::Move => {
                if let Some((body, center)) = menu.body {
                    let picked = BodyMove::new(body, center, self.revision);
                    self.set_mode(Mode::Move(move_body::MoveState { body: Some(picked), drag: None }));
                }
            }
            Pick::Color(hex, color) => {
                if let Some(b) = body {
                    self.run("appearance.assign", json!({ "bodies": [b], "color": hex }), &tf!("{name} ist jetzt {color}", "{name} is now {color}"));
                }
            }
            Pick::Rename => {
                if let Some(b) = body {
                    self.show_bodies = true;
                    self.renaming = Some((b, name));
                }
            }
            Pick::Hide => {
                if let Some(b) = body {
                    self.run("browser.visibility", json!({ "items": [b], "visible": false }), &tf!("{name} ausgeblendet", "{name} hidden"));
                }
            }
            Pick::Only => {
                if let Some(b) = body {
                    let others: Vec<String> = self.session.world_state().map(|st| st.bodies.iter().map(|x| x.name.clone()).filter(|x| *x != b).collect()).unwrap_or_default();
                    if !others.is_empty() {
                        self.run("browser.visibility", json!({ "items": others, "visible": false }), &tf!("Nur {name} sichtbar", "Only {name} visible"));
                    }
                    if self.session.visibility.hidden_bodies.contains(&b) {
                        self.run("browser.visibility", json!({ "items": [b], "visible": true }), &tf!("Nur {name} sichtbar", "Only {name} visible"));
                    }
                }
            }
            Pick::Delete => {
                if let Some(b) = body {
                    self.run("solid.remove", json!({ "bodies": [b] }), &tf!("{name} gelöscht · Rückgängig holt ihn zurück", "{name} deleted · Undo brings it back"));
                }
            }
            Pick::ShowAll => {
                let hidden = self.session.visibility.hidden_bodies.clone();
                self.run("browser.visibility", json!({ "items": hidden, "visible": true }), t!("Alles eingeblendet", "All shown"));
            }
            Pick::Fit => self.view.fit(&self.session),
            Pick::Picture => self.save_picture(ctx),
            Pick::Drawing => self.save_drawing(),
        }
    }
}
