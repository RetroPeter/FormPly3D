//! The two menus: Projekt (the lockup at the top left: files and the program) and the design's
//! (“⋯” in the title: saving, sending and exporting this design).

use super::bars::icon_atom;
use super::*;

/// A menu row: icon, text and, where there is one and a keyboard to type it on, its shortcut.
fn row(ui: &mut egui::Ui, icon: Icon, text: &str, keys: &str) -> bool {
    let icon = icon_atom(icon, style::pal().icon);
    let button = egui::Button::new((icon, text)).min_size(egui::vec2(0.0, 34.0));
    let button = if keys.is_empty() || !crate::platform::has_keyboard() { button } else { button.shortcut_text(egui::RichText::new(crate::platform::keys(keys)).size(12.0).color(style::pal().text_dim)) };
    let clicked = ui.add(button).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

impl FormPlyApp {
    /// Projekt: new, open, import, recent, all projects; tips, shortcuts, settings, about.
    pub(super) fn project_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(290.0);
        if row(ui, Icon::New, t!("Neues Design", "New design"), t!("Strg+N", "Ctrl+N")) {
            self.replace(Replace::New);
        }
        if row(ui, Icon::Open, t!("Öffnen …", "Open …"), t!("Strg+O", "Ctrl+O")) {
            self.open();
        }
        if row(ui, Icon::Import, t!("Importieren …", "Import …"), "") {
            self.import();
        }
        ui.menu_button((icon_atom(Icon::Recent, style::pal().icon), t!("Zuletzt geöffnet", "Recently opened")), |ui| {
            ui.set_min_width(300.0);
            let recent: Vec<String> = self.prefs.recent.iter().filter(|p| std::path::Path::new(p).exists()).cloned().collect();
            if recent.is_empty() {
                style::dim(ui, t!("Noch nichts", "Nothing yet"));
            }
            for p in recent {
                let path = std::path::Path::new(&p);
                let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let dir = path.parent().map(crate::platform::shown).unwrap_or_default();
                if ui.add(egui::Button::new(egui::RichText::new(&name).strong()).right_text(egui::RichText::new(dir).size(11.0).color(style::pal().text_dim))).clicked() {
                    ui.close();
                    self.replace(Replace::Open(p.clone()));
                }
            }
        });
        if row(ui, Icon::Folder, t!("Alle Projekte", "All projects"), "") {
            self.start_page = true;
        }
        ui.separator();
        if row(ui, Icon::Tips, t!("Tipps und Erste Schritte", "Tips and first steps"), "") {
            self.panel = Some(Panel::Tips);
        }
        if crate::platform::has_keyboard() && row(ui, Icon::Keyboard, t!("Tastenkürzel", "Keyboard shortcuts"), "F1") {
            self.panel = Some(Panel::Shortcuts);
        }
        if row(ui, Icon::Settings, t!("Einstellungen", "Settings"), "") {
            self.panel = Some(Panel::Settings);
        }
        if row(ui, Icon::Info, t!("Über FormPly3D", "About FormPly3D"), "") {
            self.panel = Some(Panel::About);
        }
    }

    /// “⋯”: save, rename, send to a slicer, export, picture, drawing, DXF.
    pub(super) fn design_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(290.0);
        if row(ui, Icon::Save, t!("Speichern", "Save"), t!("Strg+S", "Ctrl+S")) {
            self.save(false);
        }
        if row(ui, Icon::Save, t!("Speichern unter …", "Save as …"), "") {
            self.save(true);
        }
        if row(ui, Icon::Text, t!("Umbenennen", "Rename"), "") {
            self.start_rename();
        }
        ui.separator();
        if crate::platform::MOBILE {
            if row(ui, Icon::Slicer, t!("An Slicer senden", "Send to slicer"), "") {
                self.print_file();
            }
        } else {
            ui.menu_button((icon_atom(Icon::Slicer, style::pal().icon), t!("An Slicer senden", "Send to slicer")), |ui| self.slicer_menu(ui));
        }
        ui.menu_button((icon_atom(Icon::Export, style::pal().icon), t!("Exportieren", "Export")), |ui| {
            ui.set_min_width(300.0);
            for (label, format, ext) in Self::EXPORTS {
                if ui.button(*label).clicked() {
                    ui.close();
                    self.export(label.get(), format, ext);
                }
            }
        });
        if row(ui, Icon::Picture, t!("Bild speichern …", "Save picture …"), "") {
            self.save_picture(ui.ctx());
        }
        if row(ui, Icon::Dimension, t!("Zeichnung als PDF …", "Drawing as PDF …"), "") {
            self.save_drawing();
        }
        if row(ui, Icon::Sketch, t!("DXF – Skizze oder Fläche (Laser, Plotter) …", "DXF – sketch or face (laser, plotter) …"), "") {
            self.start_dxf();
        }
    }
}
