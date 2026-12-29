//! The design's name at the top, and renaming it with a tap on it: a small field with
//! "Fertig" and "Abbrechen" (Enter and Esc do the same). A design not saved yet keeps the name
//! for its first save; a saved one has its file renamed at once.

use super::*;

/// Characters no file name may have (on Windows; the iPad takes the same rule).
const NOT_IN_NAMES: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

impl FormPlyApp {
    /// Top centre, between the rails (as they were last frame): the title pill with Projekte,
    /// the design's name (tap to rename), sync and the design's menu “⋯”. Where the rails leave
    /// no room for it (a narrow screen), it goes a row lower.
    pub(super) fn title(&mut self, ctx: &egui::Context) {
        let dirty = if self.session.is_dirty() { "  •" } else { "" };
        let name = format!("{}{dirty}", self.file_name());
        let (left, right) = style::rails(ctx);
        let width = ctx.memory(|m| m.area_rect(egui::Id::unique("title"))).map_or(0.0, |r| r.width());
        let mid = ctx.content_rect().center().x;
        let fits = right - left >= width + 24.0;
        let x = if fits { mid.clamp(left + 12.0 + width / 2.0, right - 12.0 - width / 2.0) } else { mid };
        let mut rename = false;
        let shown = egui::Area::new(egui::Id::unique("title")).pivot(egui::Align2::CENTER_TOP).fixed_pos(egui::pos2(x, if fits { 12.0 } else { super::bars::BELOW_LOCKUP })).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if Self::icon_button(ui, Icon::Folder, self.start_page, true, t!("Projekte: Zuletzt geöffnet und Vorlagen", "Projects: recently opened and templates")) {
                        self.start_page = true;
                    }
                    let label = ui.add(egui::Label::new(egui::RichText::new(name).strong().size(15.0)).extend().selectable(false).sense(egui::Sense::click()));
                    rename = label.on_hover_cursor(egui::CursorIcon::Text).on_hover_text(t!("Antippen zum Umbenennen", "Tap to rename")).clicked();
                    if self.sync.button(ui, self.is_open(Panel::Sync)) {
                        self.toggle_panel(Panel::Sync);
                    }
                    let (rect, menu) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                    if menu.hovered() {
                        ui.painter().rect_filled(rect, 10.0, style::pal().panel_soft);
                    }
                    icons::paint(ui.painter(), rect.shrink(8.0), Icon::Dots, style::pal().icon);
                    let menu = menu.on_hover_text(t!("Speichern, exportieren, an Slicer senden …", "Save, export, send to a slicer …"));
                    egui::Popup::menu(&menu).align(egui::RectAlign::BOTTOM_END).gap(6.0).show(|ui| self.design_menu(ui));
                });
            });
        });
        if rename {
            self.start_rename();
            ctx.request_repaint();
        }
        if self.rename.is_some() {
            let field = egui::Area::new(egui::Id::unique("rename")).order(egui::Order::Foreground);
            self.rename_field(ctx, field.fixed_pos(shown.response.rect.center_bottom() + egui::vec2(0.0, 10.0)).pivot(egui::Align2::CENTER_TOP));
        }
    }

    /// Opens the field for a new name; an untitled design starts with an empty one.
    pub(super) fn start_rename(&mut self) {
        if self.rename.is_none() {
            let named = self.session.path.is_some() || self.design_name.is_some();
            self.rename = Some(if named { self.file_name() } else { String::new() });
        }
    }

    /// The field for the new name, in `area` (below or above the name).
    fn rename_field(&mut self, ctx: &egui::Context, area: egui::Area) {
        let Some(mut text) = self.rename.take() else { return };
        let (mut done, mut cancel, mut replace) = (false, false, false);
        let id = egui::Id::unique("rename_design");
        let error = self.rename_error.clone();
        area.constrain_to(ctx.content_rect()).show(ctx, |ui| {
            style::pill().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let field = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(220.0).hint_text(t!("Name des Designs", "Design name")));
                    if !field.has_focus() && !field.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                        field.request_focus();
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        done = true;
                    }
                    cancel |= ui.button(t!("Abbrechen", "Cancel")).clicked();
                    done |= style::main_button(ui, t!("Fertig", "Done"), true);
                });
                // why the name was refused, right under it
                if let Some((msg, can_replace)) = &error {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).size(12.5).color(style::pal().accent));
                        if *can_replace {
                            replace = ui.button(t!("Ersetzen", "Replace")).on_hover_text(t!("Die andere Datei wird überschrieben", "The other file is overwritten")).clicked();
                        }
                    });
                }
            });
        });
        if cancel {
            self.rename_error = None;
            return;
        }
        if !(done || replace) {
            // the complaint goes once the name is changed
            if self.rename_error.is_some() && self.rename.as_deref().is_some_and(|t| t != text) {
                self.rename_error = None;
            }
            self.rename = Some(text);
            return;
        }
        match self.rename_design(text.trim(), replace) {
            Ok(msg) => {
                self.rename_error = None;
                self.status = (msg, false);
            }
            Err(e) => {
                // the field stays open to correct the name
                self.rename_error = Some(e);
                self.rename = Some(text);
            }
        }
    }

    /// Gives the design the name `name`: the name of its first save, or its file renamed.
    fn rename_design(&mut self, name: &str, replace: bool) -> Result<String, (String, bool)> {
        check_name(name).map_err(|e| (e, false))?;
        let Some(old) = self.session.path.clone() else {
            self.design_name = Some(name.to_string());
            return Ok(tf!("Heißt jetzt „{name}“ – so wird es gespeichert", "Now called “{name}” – it is saved so"));
        };
        let Some(new) = rename_file(&mut self.session, name, replace)? else { return Ok(String::new()) };
        for p in &mut self.prefs.recent {
            if *p == old {
                p.clone_from(&new);
            }
        }
        self.prefs.save();
        self.design_pictures.remove(std::path::Path::new(&old));
        self.sync.sync_now();
        Ok(tf!("Umbenannt in „{name}“", "Renamed to “{name}”"))
    }
}

/// Whether `name` can be a file name (trimmed already).
fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(t!("Bitte einen Namen eingeben", "Please enter a name").into());
    }
    if let Some(c) = name.chars().find(|c| NOT_IN_NAMES.contains(c) || c.is_control()) {
        return Err(tf!("Das Zeichen „{c}“ ist in Namen nicht möglich", "The character “{c}” is not possible in names"));
    }
    if name.starts_with('.') {
        return Err(t!("Ein Name darf nicht mit einem Punkt beginnen", "A name must not begin with a dot").into());
    }
    Ok(())
}

/// Renames the saved design's file to `name` (same folder and extension), and the session
/// follows it: the new path, or None when the name is the same.
fn rename_file(session: &mut Session, name: &str, replace: bool) -> Result<Option<String>, (String, bool)> {
    let Some(old) = session.path.clone() else { return Ok(None) };
    let old_path = std::path::Path::new(&old);
    if old_path.file_stem().is_some_and(|s| s.to_string_lossy() == name) {
        return Ok(None);
    }
    let ext = old_path.extension().map_or_else(|| "formply".to_string(), |e| e.to_string_lossy().to_string());
    let new_path = old_path.with_file_name(format!("{name}.{ext}"));
    // another file of that name (a mere change of case on a case-blind disk is no other file)
    let same_file = new_path.to_string_lossy().to_lowercase() == old.to_lowercase();
    if new_path.exists() && !same_file && !replace {
        return Err((tf!("Eine Datei „{name}“ gibt es schon.", "A file “{name}” already exists."), true));
    }
    let clean = !session.is_dirty();
    std::fs::rename(old_path, &new_path).map_err(|e| (tf!("Umbenennen nicht möglich: {e}", "Renaming not possible: {e}"), false))?;
    let new = new_path.to_string_lossy().to_string();
    session.follow_file_rename(&old, &new);
    // the file keeps the design's name inside too: a design saved before stays saved
    if clean {
        session.execute("file.save", &json!({ "path": new, "overwrite": true, "preview": true })).map_err(|e| (tf!("Umbenannt, aber nicht gespeichert: {}", "Renamed, but not saved: {}", crate::messages::for_user(&e.to_string())), false))?;
        // the copy the save keeps of the file it replaced is the same design
        let _ = std::fs::remove_file(format!("{new}.bak"));
    }
    Ok(Some(new))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_design_is_renamed_with_its_file() {
        let dir = std::env::temp_dir().join(format!("formply-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::default();
        s.execute("file.save", &json!({ "path": dir.join("Halter.formply").to_string_lossy() })).unwrap();
        let new = rename_file(&mut s, "Wandhalter", false).unwrap().unwrap();
        assert!(dir.join("Wandhalter.formply").exists());
        assert!(!dir.join("Halter.formply").exists());
        assert!(!dir.join("Wandhalter.formply.bak").exists());
        assert_eq!(s.path.as_deref(), Some(new.as_str()));
        assert!(!s.is_dirty());
        // the same name again changes nothing; a name that is taken is refused
        assert_eq!(rename_file(&mut s, "Wandhalter", false).unwrap(), None);
        std::fs::write(dir.join("Belegt.formply"), b"x").unwrap();
        assert!(rename_file(&mut s, "Belegt", false).is_err());
        assert!(dir.join("Wandhalter.formply").exists());
        // saving again goes to the new file
        s.execute("file.save", &json!({})).unwrap();
        assert!(!dir.join("Halter.formply").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_no_file_can_have_are_refused() {
        assert!(check_name("Deckel 2").is_ok());
        for bad in ["", "a/b", "a:b", ".versteckt", "x?"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }
}
