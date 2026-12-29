//! Druckprüfung: what a 3D printer would struggle with, shaded on the model (the kernel's
//! `inspect.print`): overhangs in red, thin walls in yellow, with a card of its settings and
//! findings beside the button.

use serde_json::{Value, json};

use super::*;

/// What a check found: each problem's area (mm²) and where to look.
pub(super) struct Found {
    overhang: (f64, Option<[f64; 3]>),
    thin: (f64, Option<[f64; 3]>),
}

impl Found {
    fn from(r: &Value) -> Found {
        let at = |k: &str| r[k].as_array().and_then(|a| Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?]));
        Found {
            overhang: (r["overhang_mm2"].as_f64().unwrap_or_default(), at("overhang_at")),
            thin: (r["thin_mm2"].as_f64().unwrap_or_default(), at("thin_at")),
        }
    }
}

impl FormPlyApp {
    /// Turns Druckprüfung on or off.
    pub(super) fn toggle_print_check(&mut self) {
        if self.print_check.take().is_some() {
            let _ = self.session.execute("inspect.print", &json!({ "clear": true }));
            self.view.stale = true;
        } else {
            self.print_check_run();
        }
    }

    /// Druckprüfung's card beside its `button` while it is on, checked again after each change of
    /// the design.
    pub(super) fn print_check_card(&mut self, button: &egui::Response) {
        if self.print_check.as_ref().is_some_and(|(rev, _)| *rev != self.revision) {
            self.print_check_run();
        }
        let Some((_, found)) = &self.print_check else { return };
        let (overhang, thin) = (found.overhang, found.thin);
        // whether the model fits the printer chosen in the settings, by its size
        let (printer, volume) = build_volume::printer(&self.prefs);
        let too_large = self.model_size().map(|m| build_volume::too_large(build_volume::overhang(m, volume)));
        let mut changed = false;
        let mut look = None;
        egui::Popup::from_response(button)
            .open(true)
            .align(egui::RectAlign::LEFT_START)
            .gap(10.0)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .show(|ui| {
                ui.label(egui::RichText::new(t!("Druckprüfung", "Print check")).strong());
                egui::Grid::new("print-check").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(t!("Überhang ab", "Overhang from"));
                    changed |= ui.add(egui::DragValue::new(&mut self.prefs.print_overhang).range(5.0..=85.0).speed(1.0).suffix(" °")).changed();
                    ui.end_row();
                    ui.label(t!("Wand mindestens", "Wall at least"));
                    let wall = egui::DragValue::new(&mut self.prefs.print_wall)
                        .range(0.1..=10.0)
                        .speed(0.05)
                        .suffix(" mm")
                        .custom_formatter(|v, _| decimal(&format!("{v:.2}")))
                        .custom_parser(|t| t.trim().replace(',', ".").parse().ok());
                    changed |= ui.add(wall).changed();
                    ui.end_row();
                });
                ui.separator();
                // `below`: seen from underneath (an overhang faces down)
                let mut finding = |ui: &mut egui::Ui, (area, at): (f64, Option<[f64; 3]>), name: &str, color: egui::Color32, below: bool| {
                    if area <= 0.0 {
                        return;
                    }
                    ui.horizontal(|ui| {
                        let (swatch, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(swatch, 2.0, color);
                        ui.label(format!("{name}: {} mm²", fmt_area(area)));
                        if let Some(at) = at
                            && ui.small_button(t!("Zeigen", "Show")).clicked()
                        {
                            look = Some((at, below));
                        }
                    });
                };
                finding(ui, overhang, t!("Überhänge", "Overhangs"), OVERHANG, true);
                finding(ui, thin, t!("Dünne Wände", "Thin walls"), THIN, false);
                if overhang.0 <= 0.0 && thin.0 <= 0.0 {
                    ui.colored_label(style::pal().ok, t!("Alles druckbar", "All printable"));
                }
                match &too_large {
                    Some(Some(by)) => ui.colored_label(style::pal().accent, tf!("Zu groß für {printer}: {by}", "Too large for {printer}: {by}")),
                    Some(None) => ui.colored_label(style::pal().ok, tf!("Passt auf {printer}", "Fits {printer}")),
                    None => return,
                };
            });
        if changed {
            self.prefs.save();
            self.print_check_run();
        }
        if let Some(([x, y, z], below)) = look {
            let mut to = self.view.cam;
            to.target = cad_record::Vec3::new(x, y, z);
            if below {
                to.pitch = to.pitch.min(-LOOK_UP);
            }
            self.view.glide(&button.ctx, to);
        }
    }

    /// Runs the check with the settings and keeps what it found.
    fn print_check_run(&mut self) {
        let p = json!({ "overhang": self.prefs.print_overhang, "wall": self.prefs.print_wall });
        match self.session.execute("inspect.print", &p) {
            Ok(r) => {
                self.print_check = Some((self.revision, Found::from(&r)));
                self.view.stale = true;
            }
            Err(e) => {
                self.print_check = None;
                self.status = (crate::messages::for_user(&e.to_string()), true);
            }
        }
    }
}

/// How steeply "Zeigen" looks up at an overhang (radians below the horizon).
const LOOK_UP: f64 = 0.6;

/// The colours the view shades them in (the kernel's analysis colours: negative draft, between).
const OVERHANG: egui::Color32 = egui::Color32::from_rgb(217, 56, 51);
const THIN: egui::Color32 = egui::Color32::from_rgb(242, 204, 38);

/// An area to read at a glance: whole mm² from 10 on, one decimal below.
fn fmt_area(a: f64) -> String {
    if a >= 10.0 { format!("{a:.0}") } else { decimal(&format!("{a:.1}")) }
}

/// A number written with the window language's decimal mark.
fn decimal(n: &str) -> String {
    if crate::i18n::english() { n.to_string() } else { n.replace('.', ",") }
}
