//! Vorlagen: ready-made designs to start from, built step by step through the same commands
//! the tools use, so every step shows in the history and can be changed there. The Projekte
//! page shows them as tiles with a picture each: the template itself, rendered by the app (see
//! `thumbnail_step`, run with FORMPLY_THUMBNAILS=<folder> to render them anew).

use crate::i18n::Text;
use super::*;

/// A ready-made design: its name, a line about it, its picture (PNG) and how it is built.
pub(super) struct Template {
    pub name: Text,
    pub about: Text,
    pub picture: &'static [u8],
    pub script: fn() -> Value,
}

macro_rules! picture {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/templates/", $name, ".png"))
    };
}

pub(super) const TEMPLATES: [Template; 7] = [
    Template { name: Text::new("Schild", "Sign"), about: Text::new("Platte mit erhabenem Text und Loch zum Aufhängen", "Plate with raised text and a hole to hang it"), picture: picture!("sign"), script: sign },
    Template { name: Text::new("Box mit Deckel", "Box with lid"), about: Text::new("Ausgehöhlte Box und Steckdeckel mit 0,2 mm Spiel", "Shelled box and a push-on lid with 0.2 mm play"), picture: picture!("box_lid"), script: box_lid },
    Template { name: Text::new("Wandhalter", "Wall bracket"), about: Text::new("Winkel mit Senklöchern und gerundeter Innenkante", "Angle with countersunk holes and a rounded inside edge"), picture: picture!("bracket"), script: bracket },
    Template { name: Text::new("Wandhaken", "Wall hook"), about: Text::new("Haken mit Kugelende und Platte zum Anschrauben", "Hook with a ball end and a plate to screw on"), picture: picture!("hook"), script: hook },
    Template { name: Text::new("Stifthalter", "Pen holder"), about: Text::new("Ausgehöhlter Zylinder mit Lochmuster", "Shelled cylinder with a pattern of holes"), picture: picture!("pen_holder"), script: pen_holder },
    Template { name: Text::new("Schraube und Mutter", "Bolt and nut"), about: Text::new("M8 mit Sechskant, Gewinde außen und innen", "M8 with hexagons, threads outside and inside"), picture: picture!("bolt_nut"), script: bolt_nut },
    Template { name: Text::new("Einkaufswagenlöser", "Trolley token"), about: Text::new("Chip in Euro-Größe mit Öse für den Schlüsselbund", "Token the size of a euro coin with a ring for the key chain"), picture: picture!("token"), script: token },
];

fn cmd(command: &str, params: Value) -> Value {
    json!({ "command": command, "params": params })
}

/// 100 × 40 × 4 mm with rounded corners, a hole and "FormPly" raised 1 mm.
fn sign() -> Value {
    json!({ "commands": [
        cmd("solid.box", json!({ "length": 100, "width": 40, "height": 4 })),
        cmd("solid.fillet", json!({ "edges": [[0, 0, 2], [100, 0, 2], [100, 40, 2], [0, 40, 2]], "radius": "6 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 5, "height": 6, "base": [9, 20, -1], "operation": "cut" })),
        cmd("sketch.create", json!({ "plane": { "face": [50, 20, 4] } })),
        cmd("sketch.text", json!({ "text": "FormPly", "at": [20, 14], "height": 12 })),
        cmd("sketch.finish", json!({})),
        cmd("solid.emboss", json!({ "sketch": "Sketch1", "depth": "1 mm", "mode": "emboss" })),
    ]})
}

/// A box 80 × 60 × 40 with 2 mm walls, open at the top, and beside it its lid: a plate with a
/// lip that fits inside the walls with 0.2 mm play (printed upside down, lip up).
fn box_lid() -> Value {
    let (w, d, wall, play) = (80.0, 60.0, 2.0, 0.2);
    let (x0, inset) = (w + 15.0, wall + play);
    let lip = [x0 + inset, inset, x0 + w - inset, d - inset];
    json!({ "commands": [
        cmd("solid.box", json!({ "length": w, "width": d, "height": 40 })),
        cmd("solid.fillet", json!({ "edges": [[0, 0, 20], [w, 0, 20], [w, d, 20], [0, d, 20]], "radius": "5 mm" })),
        cmd("solid.shell", json!({ "faces": [[w / 2.0, d / 2.0, 40]], "thickness": format!("{wall} mm") })),
        cmd("solid.box", json!({ "length": w, "width": d, "height": 3, "corner": [x0, 0, 0], "operation": "new" })),
        cmd("solid.box", json!({ "length": lip[2] - lip[0], "width": lip[3] - lip[1], "height": 4, "corner": [lip[0], lip[1], 3], "operation": "join" })),
        cmd("solid.fillet", json!({ "edges": [[x0, 0, 1.5], [x0 + w, 0, 1.5], [x0 + w, d, 1.5], [x0, d, 1.5]], "radius": "5 mm" })),
        cmd("solid.fillet", json!({ "edges": [[lip[0], lip[1], 5], [lip[2], lip[1], 5], [lip[2], lip[3], 5], [lip[0], lip[3], 5]], "radius": format!("{} mm", 5.0 - inset) })),
        cmd("solid.shell", json!({ "faces": [[x0 + w / 2.0, d / 2.0, 7]], "thickness": format!("{wall} mm") })),
    ]})
}

/// An angle 60 × 30 mm, 4 mm thick and 50 high, rounded inside, with a countersunk hole in the
/// base and two in the upright for the wall.
fn bracket() -> Value {
    let mut c = vec![
        cmd("solid.box", json!({ "length": 60, "width": 30, "height": 4 })),
        cmd("solid.box", json!({ "length": 4, "width": 30, "height": 50, "operation": "join" })),
        cmd("solid.fillet", json!({ "edges": [[4, 15, 4]], "radius": "6 mm" })),
        cmd("solid.fillet", json!({ "edges": [[0, 15, 50], [4, 15, 50]], "radius": "1.5 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 5, "height": 6, "base": [42, 15, -1], "operation": "cut" })),
        cmd("solid.cone", json!({ "diameter": 10, "top_diameter": 5, "height": 2.5, "base": [42, 15, 4], "axis": [0, 0, -1], "operation": "cut" })),
    ];
    for y in [8, 22] {
        c.push(cmd("solid.cylinder", json!({ "diameter": 5, "height": 6, "base": [-1, y, 36], "axis": "X", "operation": "cut" })));
        c.push(cmd("solid.cone", json!({ "diameter": 10, "top_diameter": 5, "height": 2.5, "base": [0, y, 36], "axis": "X", "operation": "cut" })));
    }
    json!({ "commands": c })
}

/// A wall hook: a plate 30 × 70 × 6 mm with rounded corners and two countersunk holes, and an
/// arm rising forward from it with a ball at its end (prints lying on the plate's back).
fn hook() -> Value {
    // the arm: from inside the plate, forward (−Y) and up, 38 mm long, ending in the ball
    let (base, dir, len) = ([15.0, 3.0, 24.0], [0.0f64, -0.83, 0.56], 38.0);
    let tip = [base[0] + dir[0] * len, base[1] + dir[1] * len, base[2] + dir[2] * len];
    let mut c = vec![
        cmd("solid.box", json!({ "length": 30, "width": 6, "height": 70 })),
        cmd("solid.fillet", json!({ "edges": [[0, 3, 0], [30, 3, 0], [0, 3, 70], [30, 3, 70]], "radius": "8 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 10, "height": len, "base": base, "axis": dir, "operation": "join" })),
        cmd("solid.sphere", json!({ "radius": 7.5, "center": tip, "operation": "join" })),
    ];
    for z in [10.0, 58.0] {
        c.push(cmd("solid.cylinder", json!({ "diameter": 4.5, "height": 10, "base": [15, -2, z], "axis": "Y", "operation": "cut" })));
        c.push(cmd("solid.cone", json!({ "diameter": 9, "top_diameter": 4.5, "height": 2.25, "base": [15, 0, z], "axis": "Y", "operation": "cut" })));
    }
    json!({ "commands": c })
}

/// Ø 70 × 90 mm, rounded at the bottom, hollowed with 2.4 mm walls, and six holes round it.
fn pen_holder() -> Value {
    json!({ "commands": [
        cmd("solid.cylinder", json!({ "diameter": 70, "height": 90 })),
        cmd("solid.fillet", json!({ "edges": [[35, 0, 0]], "radius": "4 mm" })),
        cmd("solid.shell", json!({ "faces": [[0, 0, 90]], "thickness": "2.4 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 10, "height": 80, "base": [-40, 0, 55], "axis": "X", "operation": "cut", "name": "Hole" })),
        cmd("solid.pattern.circular", json!({ "features": ["Hole"], "axis": "Z", "count": 3, "angle": "360 deg" })),
    ]})
}

/// An M8 bolt (13 mm hexagon, 30 mm shank) and its nut beside it, both threaded.
fn bolt_nut() -> Value {
    let hex = 13.0 / 3f64.sqrt();
    json!({ "commands": [
        cmd("sketch.create", json!({ "plane": "XY" })),
        cmd("sketch.polygon.inscribed", json!({ "center": [0, 0], "radius": hex, "sides": 6 })),
        cmd("sketch.finish", json!({})),
        cmd("solid.extrude", json!({ "distance": "5.5 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 8, "height": 30, "base": [0, 0, 5.5], "operation": "join" })),
        cmd("solid.thread", json!({ "face": [4, 0, 25], "designation": "M8", "modeled": true })),
        cmd("sketch.create", json!({ "plane": "XY" })),
        cmd("sketch.polygon.inscribed", json!({ "center": [30, 0], "radius": hex, "sides": 6 })),
        cmd("sketch.circle.center", json!({ "center": [30, 0], "diameter": 6.8 })),
        cmd("sketch.finish", json!({})),
        cmd("solid.extrude", json!({ "distance": "6.5 mm", "profiles": [{ "point": [30.0 + hex * 0.8, 0] }], "exact_regions": true, "operation": "new" })),
        cmd("solid.thread", json!({ "face": [33.4, 0, 3], "designation": "M8", "modeled": true })),
    ]})
}

/// A trolley token: a disc the size of a 1-euro coin (23.25 × 2.33 mm) with a tab and a hole
/// for the key ring.
fn token() -> Value {
    json!({ "commands": [
        cmd("solid.cylinder", json!({ "diameter": 23.25, "height": 2.33 })),
        cmd("solid.box", json!({ "length": 24, "width": 12, "height": 2.33, "corner": [8, -6, 0], "operation": "join" })),
        cmd("solid.fillet", json!({ "edges": [[32, -6, 1.1], [32, 6, 1.1]], "radius": "5.5 mm" })),
        cmd("solid.cylinder", json!({ "diameter": 5, "height": 4, "base": [26, 0, -1], "operation": "cut" })),
    ]})
}

impl FormPlyApp {
    /// Loads a template as a new, unsaved design. It is computed off the window thread: a
    /// threaded part takes seconds, and Windows would mark the window as not answering.
    pub(super) fn load_template(&mut self, t: &Template) {
        let script = (t.script)();
        let steps = match cad_engine::script_steps(&script) {
            Ok(list) => list.iter().map(|c| (c["command"].as_str().unwrap_or_default().to_string(), c["params"].clone())).collect(),
            Err(e) => {
                self.status = (tf!("Vorlage nicht möglich: {}", "Template not possible: {}", crate::messages::for_user(&e.to_string())), true);
                return;
            }
        };
        self.repaint = 3;
        self.session = Session::default();
        self.revision += 1;
        self.end_mode();
        self.view.stale = true;
        let ok = tf!("Vorlage „{}“ geladen", "Template “{}” loaded", t.name);
        self.run_heavy_steps(steps, &ok, |app| app.view.request_fit());
    }
}

/// A tile: the picture, the name and the line about it.
pub(super) fn template_tile(ui: &mut egui::Ui, i: usize, t: &Template) -> egui::Response {
    let size = egui::vec2(170.0, 178.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hot = resp.hovered();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 12.0, if hot { style::pal().accent.gamma_multiply(0.08) } else { style::pal().panel });
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(size.x - 12.0, 102.0));
    if let Some(tex) = picture_texture(ui.ctx(), i, t) {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.add(egui::epaint::RectShape::filled(pic, 8.0, egui::Color32::WHITE).with_texture(tex.id(), uv));
    }
    p.rect_stroke(rect, 12.0, egui::Stroke::new(1.0, if hot { style::pal().accent } else { style::pal().line }), egui::StrokeKind::Inside);
    let name = p.layout_no_wrap(t.name.get().to_string(), egui::FontId::proportional(14.0), style::pal().text);
    p.galley(egui::pos2(rect.min.x + 12.0, rect.min.y + 116.0), name, style::pal().text);
    let about = p.layout(t.about.get().to_string(), egui::FontId::proportional(11.0), style::pal().text_dim, size.x - 24.0);
    p.galley(egui::pos2(rect.min.x + 12.0, rect.min.y + 136.0), about, style::pal().text_dim);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A template's picture as a texture, decoded once and kept in the context.
fn picture_texture(ctx: &egui::Context, i: usize, t: &Template) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("template-picture", i));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(tex);
    }
    let tex = style::png_texture(ctx, format!("template-{i}"), t.picture)?;
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

/// Rendering the templates' pictures anew (FORMPLY_THUMBNAILS=<folder>): each template is
/// loaded, given a moment to settle, and its view saved as <index>.png; then the app closes.
#[derive(Debug)]
pub(super) struct Thumbnails {
    dir: std::path::PathBuf,
    next: usize,
    wait: u8,
    shot: bool,
}

impl Thumbnails {
    pub fn from_env() -> Option<Self> {
        let dir = std::env::var_os("FORMPLY_THUMBNAILS")?;
        Some(Thumbnails { dir: dir.into(), next: 0, wait: 40, shot: false })
    }
}

impl FormPlyApp {
    /// One frame of rendering the pictures (see `Thumbnails`).
    pub(super) fn thumbnail_step(&mut self, ctx: &egui::Context) {
        let Some(th) = self.thumbs.as_mut() else { return };
        if self.picture.is_some() {
            return; // being taken
        }
        ctx.request_repaint();
        if th.wait > 0 {
            th.wait -= 1;
            return;
        }
        if th.shot {
            th.next += 1;
            th.shot = false;
            th.wait = 40;
            match TEMPLATES.get(th.next) {
                Some(t) => self.load_template(t),
                None => {
                    self.thumbs = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            return;
        }
        th.shot = true;
        let path = th.dir.join(format!("{}.png", th.next));
        self.picture = Some(super::pictures::Picture::to(path));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Every template builds without an error, into the bodies it should.
    #[test]
    fn every_template_builds() {
        for (t, bodies) in TEMPLATES.iter().zip([1, 2, 1, 1, 1, 2, 1]) {
            let mut s = Session::default();
            let built = s.run_script(&(t.script)());
            assert!(built.is_ok(), "{}: {:?}", t.name.de, built.err());
            let st = s.world_state().unwrap();
            assert_eq!(st.bodies.len(), bodies, "{}", t.name.de);
            let names: Vec<String> = s.design().features.iter().map(|f| f.name.clone()).collect();
            let failed: Vec<_> = names.into_iter().filter(|n| s.execute("timeline.inspect", &json!({ "feature": n })).is_ok_and(|v| !v["error"].is_null())).collect();
            assert!(failed.is_empty(), "{}: {failed:?}", t.name.de);
        }
    }
}
