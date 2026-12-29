//! Bauraum anzeigen: the printer's build volume as a box round the origin (where a slicer puts
//! the middle of its plate), and whether the model fits. The printer is chosen in the settings.

use super::*;
use cad_record::Vec3;

/// The printers to choose from: id (kept in the settings), name, and X × Y × Z in mm
/// (the makers' published build volumes).
pub(super) const PRINTERS: [(&str, &str, [f64; 3]); 10] = [
    ("kobra-s1", "Anycubic Kobra S1", [250.0, 250.0, 250.0]),
    ("kobra-3", "Anycubic Kobra 3", [250.0, 250.0, 260.0]),
    ("a1-mini", "Bambu Lab A1 mini", [180.0, 180.0, 180.0]),
    ("a1", "Bambu Lab A1", [256.0, 256.0, 256.0]),
    ("p1s", "Bambu Lab P1S / P2S / X1C", [256.0, 256.0, 256.0]),
    ("core-one", "Prusa CORE One / One+", [250.0, 220.0, 270.0]),
    ("mk4s", "Prusa MK4S", [250.0, 210.0, 220.0]),
    ("k2-plus", "Creality K2 Plus", [350.0, 350.0, 350.0]),
    ("ender-3-v3-se", "Creality Ender-3 V3 SE", [220.0, 220.0, 250.0]),
    ("centauri-carbon", "Elegoo Centauri Carbon", [256.0, 256.0, 256.0]),
];

/// The id for a build volume typed in by hand.
pub(super) const CUSTOM: &str = "eigener";

/// The chosen printer's name and build volume.
pub(super) fn printer(prefs: &crate::prefs::Prefs) -> (String, [f64; 3]) {
    if prefs.printer == CUSTOM {
        let v = prefs.printer_size.map(|v| v.max(1.0));
        return (t!("Eigener Drucker", "Own printer").into(), v);
    }
    let p = PRINTERS.iter().find(|p| p.0 == prefs.printer).unwrap_or(&PRINTERS[0]);
    (p.1.to_string(), p.2)
}

/// How far the model sticks out of the volume per axis (0 where it fits), given its size.
pub(super) fn overhang(model: [f64; 3], volume: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| (model[i] - volume[i]).max(0.0))
}

/// By how much per axis a model of that `overhang` is too large, to read: "X +12 mm, Z +3 mm".
/// `None` when it fits.
pub(super) fn too_large(overhang: [f64; 3]) -> Option<String> {
    let parts: Vec<String> = ["X", "Y", "Z"].iter().zip(overhang).filter(|(_, d)| *d > 1e-6).map(|(a, d)| format!("{a} +{}", fmt_mm(d))).collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

impl FormPlyApp {
    /// The size of everything visible (X, Y, Z), asked once per change of the design.
    pub(super) fn model_size(&mut self) -> Option<[f64; 3]> {
        if let Some((rev, size)) = self.model_size_cache
            && rev == self.revision
        {
            return size;
        }
        let size = self.session.execute("inspect.measure", &json!({})).ok().and_then(|m| {
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for b in m["bodies"].as_array()? {
                for i in 0..3 {
                    lo[i] = lo[i].min(b["bbox"]["min"][i].as_f64()?);
                    hi[i] = hi[i].max(b["bbox"]["max"][i].as_f64()?);
                }
            }
            (lo[0] <= hi[0]).then(|| [0, 1, 2].map(|i| hi[i] - lo[i]))
        });
        self.model_size_cache = Some((self.revision, size));
        size
    }

    /// The Bauraum button.
    pub(super) fn toggle_build_volume(&mut self) {
        self.show_volume = !self.show_volume;
        if !self.show_volume {
            // back to the model
            self.view.fit(&self.session);
        }
        if self.show_volume {
            let (name, v) = printer(&self.prefs);
            self.view.fit_box(&self.session, [-v[0] / 2.0, -v[1] / 2.0, 0.0], [v[0] / 2.0, v[1] / 2.0, v[2]]);
            self.status = (tf!("Bauraum {name}: {} × {} × {} mm", "Build volume {name}: {} × {} × {} mm", v[0], v[1], v[2]), false);
        }
    }

    /// Draws the build volume and, at its corner, the printer and whether the model fits.
    pub(super) fn paint_build_volume(&mut self, painter: &egui::Painter) {
        if !self.show_volume {
            return;
        }
        let (name, v) = printer(&self.prefs);
        let fit = self.model_size().map(|m| too_large(overhang(m, v)));
        let too_big = fit.as_ref().is_some_and(Option::is_some);
        // green while it fits, the accent red when it does not
        let col = if too_big { style::pal().accent } else { style::pal().ok };
        let (hx, hy) = (v[0] / 2.0, v[1] / 2.0);
        let corners = [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]];
        let at = |c: [f64; 2], z: f64| self.view.project(Vec3::new(c[0], c[1], z));
        // the plate, lightly filled, then the twelve edges
        let plate: Option<Vec<egui::Pos2>> = corners.iter().map(|c| at(*c, 0.0)).collect();
        if let Some(plate) = &plate {
            painter.add(egui::Shape::convex_polygon(plate.clone(), col.gamma_multiply(0.06), egui::Stroke::NONE));
        }
        let edge = egui::Stroke::new(1.5, col.gamma_multiply(0.75));
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            for (p, q) in [(at(a, 0.0), at(b, 0.0)), (at(a, v[2]), at(b, v[2])), (at(a, 0.0), at(a, v[2]))] {
                if let (Some(p), Some(q)) = (p, q) {
                    painter.line_segment([p, q], edge);
                }
            }
        }
        // the label at the top front left corner
        let Some(tag) = at([-hx, -hy], v[2]) else { return };
        let mut text = format!("{name} · {} × {} × {} mm", v[0], v[1], v[2]);
        match fit {
            Some(Some(by)) => text.push_str(&tf!(" · zu groß: {}", " · too large: {}", by)),
            Some(None) => text.push_str(t!(" · passt", " · fits")),
            None => {}
        }
        crate::direct::label(painter, tag + egui::vec2(0.0, -14.0), &text, too_big);
    }

    /// The printer choice in the settings.
    pub(super) fn printer_setting(&mut self, ui: &mut egui::Ui) {
        super::windows::setting_row(ui, t!("3D-Drucker", "3D printer"), |ui| {
            let names: Vec<&str> = PRINTERS.iter().map(|p| p.1).chain(std::iter::once(t!("Eigener Drucker …", "Own printer …"))).collect();
            let mut idx = PRINTERS.iter().position(|p| p.0 == self.prefs.printer).unwrap_or(if self.prefs.printer == CUSTOM { PRINTERS.len() } else { 0 });
            let before = idx;
            combo(ui, "printer", &mut idx, &names);
            if idx != before {
                self.prefs.printer = PRINTERS.get(idx).map_or(CUSTOM, |p| p.0).to_string();
                self.prefs.save();
            }
            if self.prefs.printer == CUSTOM {
                ui.horizontal(|ui| {
                    let mut changed = false;
                    for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                        style::dim(ui, *axis);
                        changed |= super::keypad::number_drag(ui, true, egui::DragValue::new(&mut self.prefs.printer_size[i]).range(10.0..=2000.0).speed(1.0).suffix(" mm")).changed();
                    }
                    if changed {
                        self.prefs.save();
                    }
                });
            } else {
                let (_, v) = printer(&self.prefs);
                super::windows::hint(ui, &tf!("Bauraum {} × {} × {} mm", "Build volume {} × {} × {} mm", v[0], v[1], v[2]));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printers_and_fit() {
        let mut p = crate::prefs::Prefs::default();
        assert_eq!(printer(&p).1, [250.0, 250.0, 250.0]);
        p.printer = "a1-mini".into();
        assert_eq!(printer(&p).1, [180.0, 180.0, 180.0]);
        p.printer = CUSTOM.into();
        p.printer_size = [300.0, 200.0, 0.0];
        assert_eq!(printer(&p).1, [300.0, 200.0, 1.0]);
        assert_eq!(overhang([260.0, 100.0, 250.0], [250.0, 250.0, 250.0]), [10.0, 0.0, 0.0]);
        let ids: std::collections::HashSet<&str> = PRINTERS.iter().map(|p| p.0).collect();
        assert_eq!(ids.len(), PRINTERS.len());
    }
}
