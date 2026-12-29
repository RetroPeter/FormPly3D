//! Grundkörper: a box, cylinder, sphere, cone or torus of one size, set on the ground to the
//! right of the bodies already there (in an empty design: under the middle of the view).

use super::*;

impl FormPlyApp {
    /// Bottom: the kinds of body to insert and their size.
    pub(super) fn primitive_bar(&mut self, ctx: &egui::Context) {
        let Some(mut size) = self.primitives.clone() else { return };
        let mut pick: Option<usize> = None;
        let mut close = false;
        let (_, pressed) = style::tool_bar(ctx, "primitivebar", |ui, buttons| {
            ui.label(egui::RichText::new(t!("Grundkörper", "Primitives")).strong().color(style::pal().accent));
            ui.separator();
            style::dim(ui, t!("Größe", "Size"));
            super::keypad::number(ui, egui::TextEdit::singleline(&mut size).desired_width(style::LENGTH_FIELD));
            for (i, name) in [t!("Quader", "Box"), t!("Zylinder", "Cylinder"), t!("Kugel", "Sphere"), t!("Kegel", "Cone"), t!("Ring", "Torus")].iter().enumerate() {
                if ui.button(*name).clicked() {
                    pick = Some(i);
                }
            }
            buttons.cancel(t!("Fertig", "Done"));
            close = std::mem::take(&mut self.empty_tap);
        });
        close |= pressed.cancel;
        self.primitives = if close { None } else { Some(size.clone()) };
        let (Some(kind), Some(d)) = (pick, parse_mm(&size).filter(|d| *d > 0.0)) else { return };
        let model = cad_engine::view::bounds(&self.session).ok().filter(|b| !b.is_empty());
        let at = match model {
            Some(b) => beside([b.min.x, b.min.y], [b.max.x, b.max.y], kind, d),
            None => [self.view.cam.target.x, self.view.cam.target.y],
        };
        let (cmd, p, ok) = primitive(kind, d, at);
        self.run(cmd, p, ok);
    }
}

/// Where primitive `kind` of size `d` stands so it clears the model's ground box (`lo`, `hi`):
/// to its right, half its size apart, level with the model's middle.
fn beside(lo: [f64; 2], hi: [f64; 2], kind: usize, d: f64) -> [f64; 2] {
    // a torus reaches out by its major plus its minor radius; every other kind by d / 2
    let reach = if kind == 4 { d * 2.0 / 3.0 } else { d / 2.0 };
    [hi[0] + d / 2.0 + reach, (lo[1] + hi[1]) / 2.0]
}

/// The command for primitive `kind` of size `d` (mm) standing on the ground at `at`.
fn primitive(kind: usize, d: f64, at: [f64; 2]) -> (&'static str, Value, &'static str) {
    let base = json!([at[0], at[1], 0.0]);
    match kind {
        0 => ("solid.box", json!({ "length": d, "width": d, "height": d, "center": [at[0], at[1], d / 2.0], "operation": "new" }), t!("Quader eingefügt", "Box inserted")),
        1 => ("solid.cylinder", json!({ "diameter": d, "height": d, "base": base, "operation": "new" }), t!("Zylinder eingefügt", "Cylinder inserted")),
        2 => ("solid.sphere", json!({ "diameter": d, "center": [at[0], at[1], d / 2.0], "operation": "new" }), t!("Kugel eingefügt", "Sphere inserted")),
        3 => ("solid.cone", json!({ "diameter": d, "height": d, "base": base, "operation": "new" }), t!("Kegel eingefügt", "Cone inserted")),
        _ => ("solid.torus", json!({ "major": d / 2.0, "minor": d / 6.0, "center": [at[0], at[1], d / 6.0], "operation": "new" }), t!("Ring eingefügt", "Torus inserted")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Every primitive is made, standing on the ground (its lowest point at z = 0).
    #[test]
    fn each_primitive_stands_on_the_ground() {
        for kind in 0..5 {
            let mut s = Session::default();
            let (cmd, p, _) = primitive(kind, 20.0, [5.0, -3.0]);
            s.execute(cmd, &p).unwrap();
            let b = cad_engine::view::bounds(&s).unwrap();
            assert!(b.min.z.abs() < 1e-6, "{cmd}: lowest z {}", b.min.z);
            assert!(b.max.z > 1.0, "{cmd}");
        }
    }

    /// A second primitive stands beside the first, clear of it.
    #[test]
    fn a_primitive_is_set_beside_the_model() {
        for kind in 0..5 {
            let mut s = Session::default();
            let (cmd, p, _) = primitive(kind, 20.0, [0.0, 0.0]);
            s.execute(cmd, &p).unwrap();
            let first = cad_engine::view::bounds(&s).unwrap();
            let (cmd, p, _) = primitive(kind, 20.0, beside([first.min.x, first.min.y], [first.max.x, first.max.y], kind, 20.0));
            s.execute(cmd, &p).unwrap();
            let both = cad_engine::view::bounds(&s).unwrap();
            assert!(both.max.x - first.max.x > (first.max.x - first.min.x) + 9.0, "{cmd}: overlaps");
        }
    }
}
