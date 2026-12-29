//! Elemente, the card on the left: every body with an eye to show or hide it, a colour swatch,
//! its name (tap to rename), zoom to it, show it alone, put it in a folder, and a bin to delete
//! it. Folders (the design's body groups) fold open and shut.

use crate::i18n::Text;
use super::*;

/// The colours offered for a body: a neutral grey first, then the accent and friends.
pub(super) const COLORS: [(&str, Text); 10] = [
    ("#A9AFBA", Text::new("Grau", "Grey")),
    ("#D6304F", Text::new("Rot", "Red")),
    ("#F28C28", Text::new("Orange", "Orange")),
    ("#FFBF1F", Text::new("Gelb", "Yellow")),
    ("#30A46C", Text::new("Grün", "Green")),
    ("#12A594", Text::new("Türkis", "Teal")),
    ("#2F6FDB", Text::new("Blau", "Blue")),
    ("#8E4EC6", Text::new("Violett", "Violet")),
    ("#2B2D31", Text::new("Schwarz", "Black")),
    ("#F4F4F5", Text::new("Weiß", "White")),
];

/// A body folder: its group id, name and the bodies in it.
type Folder = (u64, String, Vec<String>);

/// A body as the list shows it.
#[derive(Clone, Debug)]
pub(super) struct BodyRow {
    pub name: String,
    pub color: Option<egui::Color32>,
}

pub(super) fn hex_color(s: &str) -> Option<egui::Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() < 6 {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    Some(egui::Color32::from_rgb(v(0)?, v(2)?, v(4)?))
}

impl FormPlyApp {
    /// The design's bodies and their colours (asked once per change of the design).
    fn body_rows(&mut self) -> Vec<BodyRow> {
        if let Some((rev, rows)) = &self.bodies_cache
            && *rev == self.revision
        {
            return rows.clone();
        }
        let names: Vec<String> = self.session.world_state().map(|st| st.bodies.iter().map(|b| b.name.clone()).collect()).unwrap_or_default();
        let looks = self.session.execute("appearance.list", &json!({})).unwrap_or_default();
        let rows: Vec<BodyRow> = names
            .into_iter()
            .map(|name| {
                let color = looks["bodies"][&name]["color"].as_str().and_then(hex_color);
                BodyRow { name, color }
            })
            .collect();
        self.bodies_cache = Some((self.revision, rows.clone()));
        rows
    }

    /// Elemente: the bodies and their folders in the side card `at` (opened from the right rail).
    /// Returns where the card ends.
    pub(super) fn bodies_card(&mut self, ctx: &egui::Context, at: super::bars::CardAt) -> f32 {
        super::bars::side_card(ctx, "bodies", at, t!("Elemente", "Elements"), |ui, room| {
            ui.add_space(4.0);
            self.bodies_tab(ui, super::bars::SIDE_CARD, room);
        })
    }

    /// The bodies and their folders, scrolled within `room`.
    fn bodies_tab(&mut self, ui: &mut egui::Ui, width: f32, room: f32) {
        let rows = self.body_rows();
        if rows.is_empty() {
            style::dim(ui, t!("Noch keine Körper.", "No bodies yet."));
            return;
        }
        let hidden: Vec<String> = self.session.visibility.hidden_bodies.clone();
        let folders: Vec<Folder> = self
            .session
            .design()
            .browser_groups
            .iter()
            .filter(|g| g.folder == "bodies" && g.parent.is_none())
            .map(|g| (g.id, g.name.clone(), g.items.iter().filter_map(|e| if let cad_engine::doc::BrowserEntry::Item(k) = e { Some(k.clone()) } else { None }).collect()))
            .collect();
        let in_folder = |name: &str| folders.iter().any(|f| f.2.iter().any(|k| k == name));
        // loose bodies first, then each folder with its bodies (unless folded shut)
        let mut list: Vec<(Option<&Folder>, Option<&BodyRow>)> = rows.iter().filter(|r| !in_folder(&r.name)).map(|r| (None, Some(r))).collect();
        for f in &folders {
            list.push((Some(f), None));
            if !self.folded.contains(&f.0) {
                list.extend(rows.iter().filter(|r| f.2.contains(&r.name)).map(|r| (Some(f), Some(r))));
            }
        }
        let mut action: Option<(&'static str, Value, String)> = None;
        let mut zoom_to: Option<String> = None;
        let mut fold: Option<u64> = None;
        egui::ScrollArea::vertical().id_salt(("bodies", list.len())).auto_shrink([false, true]).min_scrolled_height((list.len() as f32 * 46.0).min(room)).max_height(room).show(ui, |ui| {
            for (folder, row) in &list {
                let Some(row) = row else {
                    // a folder's header: fold, its name, an eye for all its bodies, and ✕ to dissolve it
                    let Some((id, name, items)) = folder else { continue };
                    ui.horizontal(|ui| {
                        let open = !self.folded.contains(id);
                        let head = super::history::fold_button(ui, open);
                        let label = ui.add(egui::Label::new(egui::RichText::new(name).strong()).sense(egui::Sense::click()));
                        if head.clicked() || label.clicked() {
                            fold = Some(*id);
                        }
                        let all_hidden = !items.is_empty() && items.iter().all(|k| hidden.contains(k));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text(t!("Ordner auflösen (die Körper bleiben)", "Dissolve the folder (the bodies stay)")).clicked() {
                                action = Some(("browser.ungroup", json!({ "group": id }), tf!("Ordner {name} aufgelöst", "Folder {name} dissolved")));
                            }
                            let (r, eye) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                            icons::paint(ui.painter(), r.shrink(3.0), if all_hidden { Icon::EyeOff } else { Icon::Eye }, style::pal().icon);
                            if eye.on_hover_text(t!("Ordner ein-/ausblenden", "Show/hide the folder")).clicked() {
                                action = Some(("browser.visibility", json!({ "items": items, "visible": all_hidden }), tf!("Ordner {name}", "Folder {name}")));
                            }
                        });
                    });
                    continue;
                };
                let row = *row;
                if folder.is_some() {
                    ui.add_space(0.0);
                }
                let is_hidden = hidden.contains(&row.name);
                egui::Frame::new().fill(style::pal().panel_soft).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        // eye
                        let (r, eye) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                        if eye.hovered() {
                            ui.painter().rect_filled(r, 6.0, style::pal().panel);
                        }
                        icons::paint(ui.painter(), r.shrink(3.0), if is_hidden { Icon::EyeOff } else { Icon::Eye }, if is_hidden { style::pal().text_dim } else { style::pal().icon });
                        if eye.on_hover_text(if is_hidden { t!("Einblenden", "Show") } else { t!("Ausblenden", "Hide") }).clicked() {
                            let name = feature_name(&row.name);
                            let done = if is_hidden { tf!("{name} eingeblendet", "{name} shown") } else { tf!("{name} ausgeblendet", "{name} hidden") };
                            action = Some(("browser.visibility", json!({ "items": [row.name], "visible": is_hidden }), done));
                        }
                        // colour
                        let (r, sw) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                        let c = row.color.unwrap_or(egui::Color32::from_rgb(0xA9, 0xAF, 0xBA));
                        ui.painter().circle_filled(r.center(), 7.5, c);
                        ui.painter().circle_stroke(r.center(), 7.5, egui::Stroke::new(1.0, style::pal().line));
                        let sw = sw.on_hover_text(t!("Farbe", "Colour"));
                        egui::Popup::menu(&sw).show(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.set_max_width(5.0 * 28.0);
                                for (hex, name) in COLORS {
                                    let Some(col) = hex_color(hex) else { continue };
                                    let (r, b) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                                    ui.painter().circle_filled(r.center(), 10.0, col);
                                    ui.painter().circle_stroke(r.center(), 10.0, egui::Stroke::new(if b.hovered() { 2.0 } else { 1.0 }, if b.hovered() { style::pal().accent } else { style::pal().line }));
                                    if b.on_hover_text(name).clicked() {
                                        action = Some(("appearance.assign", json!({ "bodies": [row.name], "color": hex }), tf!("{} ist jetzt {name}", "{} is now {name}", feature_name(&row.name))));
                                        ui.close();
                                    }
                                }
                            });
                        });
                        // name, or the field to rename it
                        match self.renaming.as_mut() {
                            Some((old, new)) if *old == row.name => {
                                let e = ui.add(egui::TextEdit::singleline(new).desired_width(width - 190.0));
                                if !e.has_focus() && !e.lost_focus() {
                                    e.request_focus();
                                }
                                if e.lost_focus() {
                                    let keep = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    let new = new.trim().to_string();
                                    if !keep && !new.is_empty() && new != *old && new != feature_name(old) {
                                        action = Some(("body.rename", json!({ "body": old.clone(), "name": new }), t!("Umbenannt", "Renamed").into()));
                                    }
                                    self.renaming = None;
                                }
                            }
                            _ => {
                                let mut text = egui::RichText::new(feature_name(&row.name));
                                if is_hidden {
                                    text = text.color(style::pal().text_dim);
                                }
                                if ui.add(egui::Label::new(text).sense(egui::Sense::click())).on_hover_text(t!("Antippen zum Umbenennen", "Tap to rename")).clicked() {
                                    self.renaming = Some((row.name.clone(), feature_name(&row.name)));
                                }
                            }
                        }
                        // bin, at the right end: the body goes (Undo brings it back)
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (r, bin) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                            if bin.hovered() {
                                ui.painter().rect_filled(r, 6.0, style::pal().accent_soft);
                            }
                            icons::paint(ui.painter(), r.shrink(3.0), Icon::Trash, if bin.hovered() { style::pal().accent } else { style::pal().text_dim });
                            if bin.on_hover_text(t!("Körper löschen", "Delete body")).clicked() {
                                action = Some(("solid.remove", json!({ "bodies": [row.name] }), tf!("{} gelöscht · Rückgängig holt ihn zurück", "{} deleted · Undo brings it back", feature_name(&row.name))));
                            }
                            let mut small = |icon: Icon, tip: &str| {
                                let (r, b) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                                icons::paint(ui.painter(), r.shrink(3.0), icon, if b.hovered() { style::pal().accent } else { style::pal().text_dim });
                                b.on_hover_text(tip)
                            };
                            // folder: into one of the folders, a new one, or out again
                            let f = small(Icon::Folder, t!("In einen Ordner legen", "Put into a folder"));
                            egui::Popup::menu(&f).show(|ui| {
                                for (id, name, _) in &folders {
                                    if ui.button(name).clicked() {
                                        action = Some(("browser.move", json!({ "folder": "bodies", "items": [row.name], "group": id }), tf!("In {name} gelegt", "Put into {name}")));
                                        ui.close();
                                    }
                                }
                                if ui.button(t!("Neuer Ordner", "New folder")).clicked() {
                                    let name = tf!("Ordner {}", "Folder {}", folders.len() + 1);
                                    action = Some(("browser.group", json!({ "folder": "bodies", "name": name, "items": [row.name] }), tf!("{name} angelegt", "{name} made")));
                                    ui.close();
                                }
                                if in_folder(&row.name) && ui.button(t!("Aus dem Ordner nehmen", "Take out of the folder")).clicked() {
                                    action = Some(("browser.move", json!({ "folder": "bodies", "items": [row.name] }), t!("Aus dem Ordner genommen", "Taken out of the folder").into()));
                                    ui.close();
                                }
                            });
                            // only this body shown (again: all shown)
                            let others: Vec<&String> = rows.iter().map(|r| &r.name).filter(|n| **n != row.name).collect();
                            let alone = !others.is_empty() && others.iter().all(|n| hidden.contains(*n)) && !is_hidden;
                            if small(Icon::Isolate, if alone { t!("Alle wieder zeigen", "Show all again") } else { t!("Nur diesen Körper zeigen (Isolieren)", "Show only this body (isolate)") }).clicked() {
                                action = Some(if alone {
                                    ("browser.visibility", json!({ "items": others, "visible": true }), t!("Alle Körper sichtbar", "All bodies shown").into())
                                } else {
                                    ("browser.visibility", json!({ "items": others, "visible": false }), tf!("Nur {} sichtbar", "Only {} shown", feature_name(&row.name)))
                                });
                            }
                            if small(Icon::ZoomSel, t!("Auf diesen Körper zoomen", "Zoom to this body")).clicked() {
                                zoom_to = Some(row.name.clone());
                            }
                        });
                    });
                });
            }
        });
        if let Some(id) = fold
            && !self.folded.remove(&id)
        {
            self.folded.insert(id);
        }
        if let Some(name) = zoom_to {
            self.zoom_to_body(ui.ctx(), &name);
        }
        if let Some((cmd, params, ok)) = action {
            self.run(cmd, params, &ok);
        }
    }

    /// Glides the view in on one body.
    pub(super) fn zoom_to_body(&mut self, ctx: &egui::Context, name: &str) {
        if let Some((lo, hi)) = self.body_bbox(name) {
            self.view.glide_to(ctx, &cad_view::vec::Bounds { min: lo, max: hi });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_read_back() {
        assert_eq!(hex_color("#2f6fdb"), Some(egui::Color32::from_rgb(0x2F, 0x6F, 0xDB)));
        assert_eq!(hex_color("nope"), None);
        assert!(COLORS.iter().all(|(h, _)| hex_color(h).is_some()));
    }
}
