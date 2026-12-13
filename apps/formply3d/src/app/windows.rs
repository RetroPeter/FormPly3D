//! The windows over the view: settings, shortcuts, the questions before replacing a design or
//! recovering one, and About; with the small widgets they share.

use super::*;

impl FormPlyApp {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.is_open(Panel::Settings);
        let mut shortcuts = false;
        // inside the screen's safe area, so the title bar never covers the first row; about
        // three quarters of its height (more to read at once, the rest scrolls)
        let room = ctx.content_rect();
        let tall = room.height() * 0.78;
        egui::Window::new(t!("Einstellungen", "Settings")).open(&mut open).collapsible(false).resizable(false).default_width(720.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .constrain_to(room)
            .min_height(tall)
            .max_height(tall)
            .vscroll(true)
            .show(ctx, |ui| {
            ui.add_space(6.0);
            // one row per setting: its name on the left, the choices as pills, a short hint below
            egui::Grid::new("prefs").num_columns(2).min_col_width(220.0).spacing([24.0, ROW_GAP]).show(ui, |ui| {
                // the language first: in the other language, too, it is found right away
                row_label(ui, "Sprache / Language");
                let mut idx = usize::from(self.prefs.language == "en");
                if pills(ui, &mut idx, &["Deutsch", "English"]) {
                    self.prefs.language = if idx == 1 { "en" } else { "de" }.into();
                    crate::i18n::set_english(idx == 1);
                    self.prefs.save();
                }
                ui.end_row();
                rule(ui);
                row_label(ui, t!("Maßeinheit", "Units"));
                ui.vertical(|ui| {
                    let mut idx = crate::prefs::UNITS.iter().position(|(u, _)| *u == self.prefs.units).unwrap_or(0);
                    if pills(ui, &mut idx, &crate::prefs::UNITS.map(|u| u.0)) {
                        self.prefs.units = crate::prefs::UNITS[idx].0.to_string();
                        crate::prefs::set_units(&self.prefs.units);
                        let u = self.prefs.units.clone();
                        let was_clean = !self.session.is_dirty();
                        self.run("document.units", json!({ "units": u }), t!("Maßeinheit geändert", "Units changed"));
                        // an empty, untouched design just takes the new units: nothing to save
                        if was_clean && self.session.design().features.is_empty() {
                            self.session.mark_saved();
                        }
                        self.prefs.save();
                    }
                    hint(ui, crate::prefs::UNITS[idx].1.get());
                });
                ui.end_row();
                rule(ui);
                self.printer_setting(ui);
                rule(ui);
                row_label(ui, t!("Automatisch sichern", "Autosave"));
                ui.vertical(|ui| {
                    let mut idx = usize::from(!self.prefs.autosave);
                    if pills(ui, &mut idx, &[t!("Ein", "On"), t!("Aus", "Off")]) {
                        self.prefs.autosave = idx == 0;
                        self.prefs.save();
                        self.start_autosave();
                    }
                    hint(ui, t!("Jede Minute, mit Wiederherstellung nach einem Absturz.", "Every minute, with recovery after a crash."));
                });
                ui.end_row();
                rule(ui);
                row_label(ui, t!("Kantenglättung", "Anti-aliasing"));
                ui.vertical(|ui| {
                    let mut idx = usize::from(self.prefs.msaa < 4);
                    if pills(ui, &mut idx, &[t!("Hoch (4×)", "High (4×)"), t!("Aus (flüssiger)", "Off (smoother)")]) {
                        self.prefs.msaa = if idx == 0 { 4 } else { 1 };
                        self.prefs.save();
                        self.status = (t!("Kantenglättung gilt ab dem nächsten Start", "Anti-aliasing applies from the next start").into(), false);
                    }
                    hint(ui, t!("Gilt ab dem nächsten Start.", "Applies from the next start."));
                });
                ui.end_row();
                // a tablet has one graphics API: nothing to choose
                if !crate::platform::MOBILE {
                    rule(ui);
                    row_label(ui, t!("Grafikschnittstelle", "Graphics API"));
                    ui.vertical(|ui| {
                        const BACKENDS: [(&str, Text); 3] = [("auto", Text::new("Automatisch", "Automatic")), ("dx12", Text::new("DirectX 12", "DirectX 12")), ("vulkan", Text::new("Vulkan", "Vulkan"))];
                        let mut idx = BACKENDS.iter().position(|b| b.0 == self.prefs.backend).unwrap_or(0);
                        if pills(ui, &mut idx, &BACKENDS.map(|b| b.1.get())) {
                            self.prefs.backend = BACKENDS[idx].0.into();
                            self.prefs.save();
                            self.status = (t!("Grafikschnittstelle gilt ab dem nächsten Start", "Graphics API applies from the next start").into(), false);
                        }
                        hint(ui, t!("Gilt ab dem nächsten Start. Bei Bildfehlern die andere probieren.", "Applies from the next start. On display glitches, try the other one."));
                    });
                    ui.end_row();
                }
                rule(ui);
                row_label(ui, t!("Finger", "Finger"));
                ui.vertical(|ui| {
                    use crate::prefs::Finger;
                    const MODES: [Finger; 3] = [Finger::Direct, Finger::Confirm, Finger::Pencil];
                    let mut idx = MODES.iter().position(|m| *m == self.prefs.finger).unwrap_or(0);
                    if pills(ui, &mut idx, &[t!("Wie die Maus", "Like the mouse"), t!("Zweimal tippen", "Tap twice"), t!("Nur Pencil zeichnet", "Pencil draws only")]) {
                        self.prefs.finger = MODES[idx];
                        self.prefs.save();
                        self.finger_point = None;
                    }
                    hint(ui, match self.prefs.finger {
                        Finger::Direct => t!("Der Finger zeichnet und wählt aus wie die Maus.", "A finger draws and picks like the mouse."),
                        Finger::Confirm => t!("Skizzenpunkte werden erst beim zweiten Tippen gesetzt.", "Sketch points are placed on the second tap."),
                        Finger::Pencil => t!("Nur der Apple Pencil zeichnet, der Finger bewegt die Ansicht.", "Only the Apple Pencil draws; a finger moves the view."),
                    });
                });
                ui.end_row();
                rule(ui);
                row_label(ui, t!("Beschriftung der Werkzeuge", "Tool labels"));
                ui.vertical(|ui| {
                    let mut idx = usize::from(!self.prefs.rail_labels);
                    if pills(ui, &mut idx, &[t!("Ein", "On"), t!("Aus", "Off")]) {
                        self.prefs.rail_labels = idx == 0;
                        self.prefs.save();
                    }
                    hint(ui, t!("Namen neben den Knöpfen links und rechts. Ohne Namen bleibt mehr Platz für das Modell.", "Names beside the buttons on the left and right. Without them the model has more room."));
                });
                ui.end_row();
                rule(ui);
                row_label(ui, t!("Bildrate anzeigen", "Show frame rate"));
                ui.vertical(|ui| {
                    let mut idx = usize::from(!self.show_perf);
                    if pills(ui, &mut idx, &[t!("Ein", "On"), t!("Aus", "Off")]) {
                        self.show_perf = idx == 0;
                    }
                    hint(ui, if crate::platform::has_keyboard() { t!("Bildrate und Grafikkarte oben einblenden (F3).", "Show frame rate and graphics card at the top (F3).") } else { t!("Bildrate und Grafikkarte oben einblenden.", "Show frame rate and graphics card at the top.") });
                });
                ui.end_row();
                if crate::platform::has_keyboard() {
                    rule(ui);
                    row_label(ui, t!("Tastenkürzel", "Shortcuts"));
                    if ui.add(egui::Button::new(egui::RichText::new(t!("Anzeigen (F1)", "Show (F1)")).size(14.5))).clicked() {
                        shortcuts = true;
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
        });
        if !open {
            self.close_panel(Panel::Settings);
        }
        if shortcuts {
            self.panel = Some(Panel::Shortcuts);
        }
    }

    pub(super) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.is_open(Panel::Shortcuts);
        egui::Window::new(t!("Tastenkürzel", "Shortcuts")).open(&mut open).collapsible(false).resizable(false).default_width(380.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::Grid::new("keys").num_columns(2).spacing([24.0, 6.0]).striped(true).show(ui, |ui| {
                for (k, what) in [
                    (t!("Strg+N", "Ctrl+N"), t!("Neues Design", "New design")),
                    (t!("Strg+O", "Ctrl+O"), t!("Öffnen oder importieren", "Open or import")),
                    (t!("Strg+S", "Ctrl+S"), t!("Speichern", "Save")),
                    (t!("Strg+Z", "Ctrl+Z"), t!("Rückgängig", "Undo")),
                    (t!("Strg+Y / Strg+Umschalt+Z", "Ctrl+Y / Ctrl+Shift+Z"), t!("Wiederholen", "Redo")),
                    ("Enter", t!("Wert übernehmen, Linienzug beenden", "Take the value, end the lines")),
                    ("Esc", t!("Werkzeug oder Auswahl abbrechen", "Cancel the tool or selection")),
                    ("F", t!("Alles einpassen", "Fit all")),
                    ("F1", t!("Diese Übersicht", "This overview")),
                    ("F3", t!("Bildrate und Grafikkarte anzeigen", "Show frame rate and graphics card")),
                    (t!("Linke Maustaste ziehen", "Drag with the left mouse button"), t!("Ansicht drehen", "Orbit the view")),
                    (t!("Rechte/mittlere Maustaste, Umschalt+links", "Right/middle mouse button, Shift+left"), t!("Verschieben", "Pan")),
                    (t!("Mausrad, zwei Finger", "Mouse wheel, two fingers"), t!("Zoomen / verschieben", "Zoom / pan")),
                    (t!("Datei ins Fenster ziehen", "Drop a file into the window"), t!("Öffnen bzw. importieren", "Open or import")),
                ] {
                    ui.label(egui::RichText::new(crate::platform::keys(k)).strong());
                    ui.label(what);
                    ui.end_row();
                }
            });
        });
        if !open {
            self.close_panel(Panel::Shortcuts);
        }
    }

    /// "Unsaved changes" before replacing the design, and designs to recover after a crash.
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(what) = self.confirm.clone() {
            egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
                ui.set_width(400.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(t!("Ungespeicherte Änderungen", "Unsaved changes")).size(17.0).strong());
                    ui.add_space(2.0);
                    ui.label(tf!("„{}“ hat Änderungen, die noch nicht gespeichert sind.", "“{}” has changes that are not saved yet.", self.file_name()));
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                match centered_buttons(ui, &[Btn::Plain(t!("Abbrechen", "Cancel")), Btn::Plain(t!("Nicht speichern", "Don't save")), Btn::Main(t!("Speichern", "Save"), true)]) {
                    Some(2) => {
                        self.save(false);
                        if !self.session.is_dirty() {
                            self.confirm = None;
                            self.replace(what.clone());
                        }
                    }
                    Some(1) => {
                        self.session.mark_saved();
                        self.confirm = None;
                        self.replace(what.clone());
                    }
                    Some(_) => self.confirm = None,
                    None => {}
                }
            });
        }
        if !self.recovery.is_empty() && self.confirm.is_none() {
            egui::Window::new(t!("Wiederherstellen", "Recover")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.vertical_centered(|ui| ui.label(t!("Diese Designs wurden beim letzten Mal nicht gespeichert:", "These designs were not saved last time:")));
                for e in self.recovery.clone() {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        let when = e.saved_at;
                        let name = e
                            .path
                            .as_deref()
                            .and_then(|p| std::path::Path::new(p).file_stem())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| if e.name.is_empty() || e.name == "Untitled" { t!("Unbenannt", "Untitled").into() } else { e.name.clone() });
                        ui.label(egui::RichText::new(name).strong());
                        ui.label(egui::RichText::new(tf!("{} Elemente · gesichert vor {}", "{} items · saved {} ago", e.features, ago(when))).size(11.5).color(style::TEXT_DIM));
                    });
                    ui.add_space(4.0);
                    ui.push_id(&e.id, |ui| match centered_buttons(ui, &[Btn::Plain(t!("Verwerfen", "Discard")), Btn::Main(t!("Öffnen", "Open"), true)]) {
                        Some(1) => self.replace(Replace::Recover(e.id.clone())),
                        Some(_) => {
                            if let Some(dir) = crate::prefs::recovery_dir() {
                                let _ = cad_engine::recovery::remove(&dir, &e.id);
                            }
                            self.recovery.retain(|x| x.id != e.id);
                        }
                        None => {}
                    });
                }
            });
        }
    }

    /// Version, copyright, a way to support the project, the license and the intended use.
    pub(super) fn about(&mut self, ctx: &egui::Context) {
        let mut open = self.is_open(Panel::About);
        // as tall as the screen allows: egui would otherwise keep a scrolled window small
        let tall = (ctx.content_rect().height() - 160.0).max(200.0);
        egui::Window::new(t!("Über FormPly3D", "About FormPly3D")).open(&mut open).collapsible(false).resizable(false).default_width(600.0).max_width(600.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).show(ui, |ui| {
                ui.vertical_centered(about_body);
            });
        });
        if !open {
            self.close_panel(Panel::About);
        }
    }
}

/// A button of [`centered_buttons`]: the main action (filled with the accent, and whether it can
/// be pressed yet) or a plain one. The main action goes last, on the right.
pub(crate) enum Btn<'a> {
    Plain(&'a str),
    Main(&'a str, bool),
}

/// A row of buttons in the middle of a dialog, all as wide as the widest (or each as wide as its
/// text when that would not fit): which was pressed.
pub(crate) fn centered_buttons(ui: &mut egui::Ui, buttons: &[Btn]) -> Option<usize> {
    let texts: Vec<String> = buttons.iter().map(|b| match b { Btn::Plain(t) | Btn::Main(t, _) => (*t).to_string() }).collect();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let own: Vec<f32> = texts.iter().map(|t| (ui.fonts_mut(|f| f.layout_no_wrap(t.clone(), font.clone(), style::TEXT).size().x) + 28.0).max(96.0)).collect();
    let gap = 8.0;
    let gaps = gap * (buttons.len().saturating_sub(1)) as f32;
    // all as wide as the widest, unless that row would not fit: then each as wide as its text
    let widest = own.iter().copied().fold(0.0, f32::max);
    let widths = if widest * own.len() as f32 + gaps <= ui.available_width() { vec![widest; own.len()] } else { own };
    let total = widths.iter().sum::<f32>() + gaps;
    let mut pressed = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
        for (i, ((button, text), w)) in buttons.iter().zip(&texts).zip(widths).enumerate() {
            let (b, enabled) = match button {
                Btn::Main(_, enabled) => (egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE)).fill(style::ACCENT), *enabled),
                Btn::Plain(_) => (egui::Button::new(text.as_str()), true),
            };
            if ui.add_enabled_ui(enabled, |ui| ui.add_sized([w, 32.0], b.corner_radius(14.0))).inner.clicked() {
                pressed = Some(i);
            }
        }
    });
    pressed
}

/// A small dropdown of fixed choices.
pub(super) fn combo(ui: &mut egui::Ui, id: &str, value: &mut usize, choices: &[&str]) {
    egui::ComboBox::from_id_salt(id).selected_text(choices.get(*value).copied().unwrap_or("")).width(130.0).height(420.0).show_ui(ui, |ui| {
        for (i, c) in choices.iter().enumerate() {
            ui.selectable_value(value, i, *c);
        }
    });
}

/// The gap between two rows of the settings, with the line in its middle.
const ROW_GAP: f32 = 12.0;

/// A grey line across the settings, in the middle of the gap above the row that starts here.
fn rule(ui: &mut egui::Ui) {
    let y = ui.cursor().top() - ROW_GAP / 2.0;
    ui.painter().hline(ui.max_rect().x_range(), y, ui.visuals().widgets.noninteractive.bg_stroke);
}

/// A setting's name, in the left column of the settings.
pub(super) fn row_label(ui: &mut egui::Ui, text: &str) {
    // centred on the height of a row of pills, so the name sits level with the choices
    ui.allocate_ui_with_layout(egui::vec2(200.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(egui::RichText::new(text).size(15.0).color(style::TEXT));
    });
}

/// A short explanation under a setting's choices.
pub(super) fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(style::TEXT_DIM)).wrap());
}

/// Choices as round pills, the picked one filled in the accent. True when the pick changed.
pub(super) fn pills(ui: &mut egui::Ui, value: &mut usize, choices: &[&str]) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, c) in choices.iter().enumerate() {
            let on = *value == i;
            let text = egui::RichText::new(*c).size(14.5).color(if on { egui::Color32::WHITE } else { style::TEXT });
            let b = egui::Button::new(text)
                .fill(if on { style::ACCENT } else { style::PANEL_SOFT })
                .stroke(egui::Stroke::new(1.0, if on { style::ACCENT } else { style::LINE }))
                .corner_radius(18.0)
                .min_size(egui::vec2(0.0, 34.0));
            if ui.add(b).clicked() && !on {
                *value = i;
                changed = true;
            }
        }
    });
    changed
}


const REPO: &str = "https://github.com/RetroPeter/FormPly3D";

/// The about window's content, centred.
fn about_body(ui: &mut egui::Ui) {
    let dim = egui::Color32::from_rgb(0x4A, 0x50, 0x5C);
    ui.add_space(8.0);
    // name and version
    let mut head = egui::text::LayoutJob::default();
    head.append("FormPly3D  ", 0.0, egui::TextFormat { font_id: egui::FontId::proportional(28.0), color: style::TEXT, ..Default::default() });
    head.append(env!("CARGO_PKG_VERSION"), 0.0, egui::TextFormat { font_id: egui::FontId::proportional(20.0), color: style::TEXT_DIM, valign: egui::Align::BOTTOM, ..Default::default() });
    ui.label(head);
    ui.add_space(4.0);
    ui.label(egui::RichText::new("© 2026 Peter Schäfer (RetroPeter)").size(14.0));
    ui.label(egui::RichText::new(t!("FormPly3D, FormPly3D Sync und FormPly3D Vault", "FormPly3D, FormPly3D Sync and FormPly3D Vault")).size(14.0));
    link_row(ui, &[("www.FormPly3D.de", "https://www.FormPly3D.de".into()), ("www.RetroPeter.de", "https://www.RetroPeter.de".into())]);
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(12.0);
    // supporting the project
    egui::Frame::new().fill(egui::Color32::from_rgb(0xFF, 0xF8, 0xE1)).stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(0xF3, 0xE2, 0xA6))).corner_radius(12.0).inner_margin(16.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(t!("Wenn du das Projekt unterstützen willst, freue ich mich über einen Kaffee. FormPly3D bleibt kostenlos und frei.", "If you want to support the project, I'd be glad of a coffee. FormPly3D stays free of charge and free software.")).size(14.0).color(style::TEXT));
            ui.add_space(8.0);
            let b = egui::Button::new(egui::RichText::new("      Buy me a coffee").size(15.0).strong().color(egui::Color32::BLACK)).fill(egui::Color32::from_rgb(0xFF, 0xDD, 0x00)).stroke(egui::Stroke::NONE).corner_radius(10.0).min_size(egui::vec2(0.0, 40.0));
            let r = ui.add(b);
            coffee_cup(ui.painter(), egui::pos2(r.rect.left() + 22.0, r.rect.center().y));
            if r.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://www.buymeacoffee.com/RetroPeter"));
            }
        });
    });
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(12.0);
    // the license and where to go
    ui.label(egui::RichText::new(t!("Freie Software unter der GNU Affero General Public License, Version 3 oder später.", "Free software under the GNU Affero General Public License, version 3 or later.")).size(13.0).color(dim));
    link_row(ui, &[(t!("Quellcode", "Source code"), REPO.to_string()), (t!("Fehler melden", "Report a problem"), format!("{REPO}/issues")), (t!("Lizenzen", "Licenses"), format!("{REPO}/blob/main/THIRD_PARTY_LICENSES.md"))]);
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    // the intended use (product liability law from 9 December 2026: what the program is for)
    ui.label(egui::RichText::new(t!("Zweckbestimmung und Nutzungshinweise", "Intended use and notes")).size(17.0).strong().color(style::TEXT));
    ui.add_space(6.0);
    for (head, body) in INTENDED_USE {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        job.halign = egui::Align::Center;
        job.append(head.get(), 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.5), color: style::TEXT, ..Default::default() });
        // the font has no bold face: the heading stands out in the darker text colour
        job.append(" ", 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: dim, ..Default::default() });
        job.append(body.get(), 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: dim, ..Default::default() });
        ui.label(job);
        ui.add_space(6.0);
    }
    ui.hyperlink_to(egui::RichText::new(t!("Fehler und Sicherheitslücken melden", "Report problems and security issues")).size(13.0).color(style::ACCENT), format!("{REPO}/issues"));
    ui.add_space(8.0);
}

/// Links side by side, centred.
fn link_row(ui: &mut egui::Ui, links: &[(&str, String)]) {
    let font = egui::FontId::proportional(14.0);
    let gap = 18.0;
    let total: f32 = links.iter().map(|(l, _)| ui.fonts_mut(|f| f.layout_no_wrap((*l).to_string(), font.clone(), style::ACCENT).size().x)).sum::<f32>() + gap * (links.len() - 1) as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
        for (label, url) in links {
            ui.hyperlink_to(egui::RichText::new(*label).size(14.0).color(style::ACCENT), url);
        }
    });
}

/// A small coffee cup in lines, for the support button.
fn coffee_cup(p: &egui::Painter, at: egui::Pos2) {
    let s = egui::Stroke::new(1.8, egui::Color32::BLACK);
    let q = |x: f32, y: f32| at + egui::vec2(x, y);
    p.add(egui::Shape::closed_line(vec![q(-8.0, -3.0), q(4.0, -3.0), q(4.0, 3.0), q(1.0, 7.0), q(-5.0, 7.0), q(-8.0, 3.0)], s));
    p.add(egui::Shape::line(vec![q(4.0, -1.0), q(7.0, -1.0), q(8.0, 1.0), q(7.0, 3.0), q(4.0, 3.0)], s));
    p.line_segment([q(-4.0, -9.0), q(-3.0, -6.0)], s);
    p.line_segment([q(0.0, -9.0), q(1.0, -6.0)], s);
}

/// What FormPly3D is for and what not: shown in the about window.
const INTENDED_USE: [(Text, Text); 8] = [
    (Text::new("1. Wofür FormPly3D gedacht ist.", "1. What FormPly3D is for."), Text::new("Erstellen, Bearbeiten und Exportieren von 3D-Modellen (z. B. STEP, IGES, STL, 3MF, OBJ, DXF) für Design, Prototypen, 3D-Druck und Hobby.", "Creating, editing and exporting 3D models (e.g. STEP, IGES, STL, 3MF, OBJ, DXF) for design, prototypes, 3D printing and hobby use.")),
    (Text::new("2. Was FormPly3D nicht macht.", "2. What FormPly3D does not do."), Text::new("Keine Berechnungen zu Statik, Festigkeit, Belastung, Material oder Toleranzen, und keine Maschinenbefehle (z. B. G-Code). Die Aufbereitung für die Maschine geschieht im Slicer oder CAM-Programm.", "No calculations of statics, strength, load, material or tolerances, and no machine commands (e.g. G-code). Preparing for the machine happens in the slicer or CAM program.")),
    (Text::new("3. Nicht für sicherheitskritische Teile.", "3. Not for safety-critical parts."), Text::new("Nicht entwickelt oder geprüft für Teile, deren Versagen Menschen verletzen oder erhebliche Schäden verursachen kann (Luft- und Raumfahrt, Fahrzeuge, Medizintechnik, tragende Bauwerke).", "Not developed or tested for parts whose failure can injure people or cause serious damage (aerospace, vehicles, medical devices, load-bearing structures).")),
    (Text::new("4. Vor dem Fertigen prüfen.", "4. Check before making."), Text::new("Maße, Maßeinheit, Skalierung und ein geschlossenes Netz bitte im Slicer bzw. CAM-Programm kontrollieren.", "Please check sizes, units, scale and a closed mesh in the slicer or CAM program.")),
    (Text::new("5. Daten sichern.", "5. Back up your data."), Text::new("Designs regelmäßig zusätzlich auf einem anderen Datenträger sichern. Ohne deine Sync-Passphrase kann niemand verschlüsselte Designs wiederherstellen.", "Back up your designs regularly on another drive as well. Without your sync passphrase nobody can recover encrypted designs.")),
    (Text::new("6. Open Source.", "6. Open source."), Text::new("Kostenlos und außerhalb einer Geschäftstätigkeit bereitgestellt; der Quellcode ist öffentlich.", "Provided free of charge and outside any business activity; the source code is public.")),
    (Text::new("7. Updates.", "7. Updates."), Text::new("Fehlerbehebungen und Sicherheits-Updates nach Möglichkeit. Bitte immer die aktuelle Version nutzen.", "Fixes and security updates where possible. Please always use the latest version.")),
    (Text::new("8. Kontakt.", "8. Contact."), Text::new("Fehler und Sicherheitslücken bitte über GitHub Issues melden.", "Please report problems and security issues via GitHub Issues.")),
];
