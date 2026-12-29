//! Tools that work on whole bodies or between sketches: combine bodies, scale, split, move a
//! face, emboss a sketch (text), loft and sweep, and construction planes, axes and points. Each
//! has a bar at the
//! bottom, picks by tapping where it needs to, and shows its result as a live preview until
//! Anwenden. Each tool keeps only what it needs ([`Setup`]).

use crate::i18n::Text;
use super::*;
use crate::viewport::FacePick;
use super::construct::Anchor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BodyTool {
    Combine,
    Scale,
    Split,
    OffsetFace,
    Emboss,
    Loft,
    Sweep,
    Plane,
    Axis,
    Point,
    /// Brings a body onto another: face on face, corner on corner (Übersetzen) or middle on middle.
    Align,
}

impl BodyTool {
    fn title(self) -> &'static str {
        match self {
            BodyTool::Combine => t!("Kombinieren", "Combine"),
            BodyTool::Scale => t!("Skalieren", "Scale"),
            BodyTool::Split => t!("Körper teilen", "Split body"),
            BodyTool::OffsetFace => t!("Fläche versetzen", "Offset face"),
            BodyTool::Emboss => t!("Prägen", "Emboss"),
            BodyTool::Loft => t!("Loft", "Loft"),
            BodyTool::Sweep => t!("Sweep", "Sweep"),
            BodyTool::Plane => t!("Ebene", "Plane"),
            BodyTool::Axis => t!("Achse", "Axis"),
            BodyTool::Point => t!("Punkt", "Point"),
            BodyTool::Align => t!("Ausrichten", "Align"),
        }
    }

    /// What the status line says once the tool has done its work.
    fn done(self) -> &'static str {
        match self {
            BodyTool::Combine => t!("Kombiniert", "Combined"),
            BodyTool::Scale => t!("Skaliert", "Scaled"),
            BodyTool::Split => t!("Geteilt", "Split"),
            BodyTool::OffsetFace => t!("Fläche versetzt", "Face offset"),
            BodyTool::Emboss => t!("Geprägt", "Embossed"),
            BodyTool::Loft => t!("Loft erstellt", "Loft made"),
            BodyTool::Sweep => t!("Sweep erstellt", "Sweep made"),
            BodyTool::Plane => t!("Ebene angelegt", "Plane made"),
            BodyTool::Axis => t!("Achse angelegt", "Axis made"),
            BodyTool::Point => t!("Punkt angelegt", "Point made"),
            BodyTool::Align => t!("Ausgerichtet", "Aligned"),
        }
    }

    /// Construction geometry: no body changes, so there is no live preview.
    fn constructs(self) -> bool {
        matches!(self, BodyTool::Plane | BodyTool::Axis | BodyTool::Point)
    }

    pub(super) fn hint(self) -> &'static str {
        match self {
            BodyTool::Combine => t!("Kombinieren: erst den Körper antippen, der bleibt, dann die Werkzeugkörper", "Combine: tap the body that stays first, then the tool bodies"),
            BodyTool::Scale => t!("Skalieren: Körper antippen, Faktor unten", "Scale: tap a body, factor below"),
            BodyTool::Split => t!("Körper teilen: Körper antippen, Schnittebene unten wählen", "Split body: tap a body, choose the cutting plane below"),
            BodyTool::OffsetFace => t!("Fläche versetzen: Flächen antippen (auch runde), Abstand unten", "Offset face: tap faces (round ones too), distance below"),
            BodyTool::Emboss => t!("Prägen: Fläche antippen (auch eine runde Wand) und Text schreiben", "Emboss: tap a face (a round wall too) and write text"),
            BodyTool::Loft => t!("Loft: Skizzen der Reihe nach anhaken", "Loft: tick the sketches in order"),
            BodyTool::Sweep => t!("Sweep: Profil-Skizze und Pfad-Skizze wählen", "Sweep: choose the profile sketch and the path sketch"),
            BodyTool::Plane => t!("Ebene: Grundebene wählen oder eine flache Fläche antippen", "Plane: choose a base plane or tap a flat face"),
            BodyTool::Axis => t!("Achse: gerade oder runde Kante oder runde Fläche antippen", "Axis: tap a straight or round edge or a round face"),
            BodyTool::Point => t!("Punkt: Ecke, Kante (Mitte) oder runde Fläche (Mittelpunkt) antippen", "Point: tap a corner, an edge (middle) or a round face (centre)"),
            BodyTool::Align => t!("Ausrichten: erst die Stelle am Körper antippen, der sich bewegt, dann das Ziel", "Align: tap the spot on the body that moves first, then the target"),
        }
    }
}

const COMBINE_OPS: [(&str, Text); 3] = [("join", Text::new("Vereinigung", "Union")), ("cut", Text::new("Subtrahieren", "Subtract")), ("intersect", Text::new("Schnittmenge", "Intersect"))];
const BASES: [(&str, Text); 3] = [("XY", Text::new("Oben (XY)", "Top (XY)")), ("XZ", Text::new("Vorne (XZ)", "Front (XZ)")), ("YZ", Text::new("Rechts (YZ)", "Right (YZ)"))];
/// The axis each base plane's normal runs along (for split planes and offsets).
const BASE_AXIS: [usize; 3] = [2, 1, 0];
/// The axes lying in each base plane: a plane can only be turned about one of those.
const BASE_TURN: [[usize; 2]; 3] = [[0, 1], [0, 2], [1, 2]];
const AXES: [&str; 3] = ["X", "Y", "Z"];
const CHOOSE: Text = Text::new("– wählen –", "– choose –");
/// How Ausrichten brings the spots together: face flat on face, the nearest corners onto each
/// other (Übersetzen), or the faces' middles onto each other.
const ALIGN_HOW: [Text; 3] = [Text::new("Fläche auf Fläche", "Face on face"), Text::new("Ecke auf Ecke", "Corner on corner"), Text::new("Mitte auf Mitte", "Middle on middle")];

/// A body tapped, and its middle (where its marker is drawn).
#[derive(Clone, Debug)]
pub(super) struct Picked {
    pub name: String,
    pub center: [f64; 3],
}

/// What each tool has picked (taps) and typed or chosen (its bar).
#[derive(Clone, Debug)]
pub(super) enum Setup {
    /// The first body stays, the others are the tools.
    Combine { bodies: Vec<Picked>, op: usize, keep_tools: bool },
    /// Percent, or percent per axis; about the middle of the underside (the body stays standing
    /// on what it stands on: `bottom` is its lowest z) or about its middle.
    Scale { body: Option<Picked>, bottom: Option<f64>, from_middle: bool, factor: String, per_axis: bool, factors: [String; 3] },
    /// Cut parallel to a base plane (index into BASES) at a position (mm).
    Split { body: Option<Picked>, base: usize, at: String },
    OffsetFace { faces: Vec<FacePick>, distance: String },
    Emboss { sketch: Option<u64>, deboss: bool, depth: String },
    /// The sections, in order.
    Loft { sketches: Vec<u64>, new_body: bool },
    Sweep { profile: Option<u64>, path: Option<u64>, new_body: bool },
    /// At a base plane or a flat face: moved out by `at` (mm), or turned by `angle` (degrees)
    /// about an axis lying in the base plane.
    Plane { face: Option<FacePick>, base: usize, at: String, angled: bool, angle: String, axis: usize },
    Axis { from: Option<Anchor> },
    Point { from: Option<Anchor> },
    /// The body that moves and the spot on it, then the target spot; `how` indexes ALIGN_HOW.
    Align { body: Option<Picked>, from: Option<[f64; 3]>, to: Option<[f64; 3]>, how: usize },
}

/// A body tool in use: its setup, and the design revision its picks belong to.
#[derive(Clone, Debug)]
pub(super) struct BodyState {
    pub setup: Setup,
    pub revision: u64,
}

impl Setup {
    fn new(tool: BodyTool) -> Self {
        match tool {
            BodyTool::Combine => Setup::Combine { bodies: Vec::new(), op: 0, keep_tools: false },
            BodyTool::Scale => Setup::Scale { body: None, bottom: None, from_middle: false, factor: "100".into(), per_axis: false, factors: ["100".into(), "100".into(), "100".into()] },
            BodyTool::Split => Setup::Split { body: None, base: 0, at: "0".into() },
            BodyTool::OffsetFace => Setup::OffsetFace { faces: Vec::new(), distance: fmt_mm(2.0) },
            BodyTool::Emboss => Setup::Emboss { sketch: None, deboss: false, depth: fmt_mm(1.0) },
            BodyTool::Loft => Setup::Loft { sketches: Vec::new(), new_body: false },
            BodyTool::Sweep => Setup::Sweep { profile: None, path: None, new_body: false },
            BodyTool::Plane => Setup::Plane { face: None, base: 0, at: "0".into(), angled: false, angle: "45".into(), axis: 0 },
            BodyTool::Axis => Setup::Axis { from: None },
            BodyTool::Point => Setup::Point { from: None },
            BodyTool::Align => Setup::Align { body: None, from: None, to: None, how: 0 },
        }
    }

    pub(super) fn tool(&self) -> BodyTool {
        match self {
            Setup::Combine { .. } => BodyTool::Combine,
            Setup::Scale { .. } => BodyTool::Scale,
            Setup::Split { .. } => BodyTool::Split,
            Setup::OffsetFace { .. } => BodyTool::OffsetFace,
            Setup::Emboss { .. } => BodyTool::Emboss,
            Setup::Loft { .. } => BodyTool::Loft,
            Setup::Sweep { .. } => BodyTool::Sweep,
            Setup::Plane { .. } => BodyTool::Plane,
            Setup::Axis { .. } => BodyTool::Axis,
            Setup::Point { .. } => BodyTool::Point,
            Setup::Align { .. } => BodyTool::Align,
        }
    }

    /// The bodies picked, for their markers in the view.
    fn bodies(&self) -> Vec<&Picked> {
        match self {
            Setup::Combine { bodies, .. } => bodies.iter().collect(),
            Setup::Scale { body, .. } | Setup::Split { body, .. } | Setup::Align { body, .. } => body.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The faces picked, for marking them.
    fn faces(&self) -> Vec<&FacePick> {
        match self {
            Setup::OffsetFace { faces, .. } => faces.iter().collect(),
            Setup::Plane { face, .. } => face.iter().collect(),
            Setup::Axis { from: Some(Anchor::Face(f)) } | Setup::Point { from: Some(Anchor::Face(f)) } => vec![f],
            _ => Vec::new(),
        }
    }

    /// After the design changed: the bodies and faces tapped start over (the values typed
    /// stay), and sketches that are gone (used up or undone) are no longer offered. With
    /// `spent`, the sketches used are let go too, for the next one.
    fn start_over(&mut self, sketches: &[u64], spent: bool) {
        let there = |id: &Option<u64>| id.filter(|id| !spent && sketches.contains(id));
        match self {
            Setup::Combine { bodies, .. } => bodies.clear(),
            Setup::Scale { body, bottom, .. } => {
                *body = None;
                *bottom = None;
            }
            Setup::Split { body, .. } => *body = None,
            Setup::OffsetFace { faces, .. } => faces.clear(),
            Setup::Plane { face, .. } => *face = None,
            Setup::Axis { from } | Setup::Point { from } => *from = None,
            Setup::Align { body, from, to, .. } => {
                *body = None;
                *from = None;
                *to = None;
            }
            Setup::Emboss { sketch, .. } => *sketch = there(sketch),
            Setup::Loft { sketches: picked, .. } => picked.retain(|id| !spent && sketches.contains(id)),
            Setup::Sweep { profile, path, .. } => {
                *profile = there(profile);
                *path = there(path);
            }
        }
    }

    /// The sketches a body is made from: hidden once it stands (as an extrusion's is).
    fn sketches_used(&self) -> Vec<u64> {
        match self {
            Setup::Emboss { sketch, .. } => sketch.iter().copied().collect(),
            Setup::Loft { sketches, .. } => sketches.clone(),
            Setup::Sweep { profile, path, .. } => profile.iter().chain(path).copied().collect(),
            _ => Vec::new(),
        }
    }
}

impl FormPlyApp {
    /// Starts a body tool (or ends it when it is already on).
    pub(super) fn toggle_body_tool(&mut self, tool: BodyTool) {
        if self.body_state().is_some_and(|b| b.setup.tool() == tool) {
            self.end_mode();
            return;
        }
        let mut setup = Setup::new(tool);
        let free = self.free_sketches();
        match &mut setup {
            // Prägen takes the newest sketch still on show (nothing made from it yet)
            Setup::Emboss { sketch, .. } => *sketch = free.last().copied(),
            // Zug takes the two newest sketches still on show (profile, then path), if there are
            // two: sketches already used for a body are only chosen on purpose
            Setup::Sweep { profile, path, .. } => {
                if let [.., p, q] = free[..] {
                    *profile = Some(p);
                    *path = Some(q);
                }
            }
            _ => {}
        }
        self.set_mode(Mode::Body(BodyState { setup, revision: self.revision }));
        self.status = (tool.hint().into(), false);
    }

    /// Kombinieren with its kind chosen: 0 join, 1 cut, 2 intersect. Another kind while it is
    /// on only switches the kind; the same one ends it.
    pub(super) fn start_combine(&mut self, kind: usize) {
        if let Some(BodyState { setup: Setup::Combine { op, .. }, .. }) = self.body_state_mut()
            && *op != kind
        {
            *op = kind;
            return;
        }
        self.toggle_body_tool(BodyTool::Combine);
        if let Some(BodyState { setup: Setup::Combine { op, .. }, .. }) = self.body_state_mut() {
            *op = kind;
        }
    }

    /// The body tool in use, if one is.
    pub(super) fn body_state(&self) -> Option<&BodyState> {
        match &self.mode {
            Mode::Body(b) => Some(b),
            _ => None,
        }
    }

    fn body_state_mut(&mut self) -> Option<&mut BodyState> {
        match &mut self.mode {
            Mode::Body(b) => Some(b),
            _ => None,
        }
    }

    /// The construction planes to sketch on: name, and how the menu shows it.
    pub(super) fn plane_names(&self) -> Vec<(String, String)> {
        cad_engine::view::construction_planes(&self.session).into_iter().map(|(_, name, _)| (name.clone(), feature_name(&name))).collect()
    }

    /// Sketches on show that nothing is made from yet (a text waiting to be embossed), oldest
    /// first.
    fn free_sketches(&self) -> Vec<u64> {
        self.sketch_list().into_iter().map(|(id, _)| id).filter(|id| cad_engine::view::sketch_shown(&self.session, *id) && !cad_engine::view::sketch_consumed(&self.session, *id)).collect()
    }

    /// The newest such sketch lying on the plane of `face`.
    fn free_sketch_on(&self, face: &FacePick) -> Option<u64> {
        use cad_view::vec::Vec3Ops;
        let st = self.session.world_state().ok()?;
        let n = cad_record::Vec3::new(face.normal[0], face.normal[1], face.normal[2]);
        let p = cad_record::Vec3::new(face.point[0], face.point[1], face.point[2]);
        self.free_sketches().into_iter().rev().find(|id| {
            st.sketch(*id).is_some_and(|k| {
                let pl = &k.plane;
                let m = pl.x.cross(pl.y);
                let len = m.dot(m).sqrt().max(1e-12);
                (m.dot(n) / len).abs() > 0.999 && ((p - pl.origin).dot(m) / len).abs() < 0.01
            })
        })
    }

    /// The design's sketches: id and name, in history order.
    pub(super) fn sketch_list(&self) -> Vec<(u64, String)> {
        let Ok(st) = self.session.world_state() else { return Vec::new() };
        self.session.design().features.iter().filter(|f| st.sketch(f.id).is_some()).map(|f| (f.id, f.name.clone())).collect()
    }

    /// A sketch's own curves (not construction or projected ones), in their order.
    fn sketch_curve_ids(&self, id: u64) -> Vec<String> {
        let Ok(st) = self.session.world_state() else { return Vec::new() };
        let Some(s) = st.sketch(id) else { return Vec::new() };
        s.sketch.curves.iter().filter(|c| !c.construction && c.link.is_none()).map(|c| c.id.clone()).collect()
    }

    /// The command `b` would run, for the preview and Anwenden.
    fn body_command(&self, b: &BodyState) -> Option<(&'static str, Value)> {
        if b.revision != self.revision {
            return None;
        }
        let pct = |t: &str| t.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0).map(|v| v / 100.0);
        let num = |t: &str| t.trim().trim_end_matches('°').trim().replace(',', ".").parse::<f64>().ok();
        match &b.setup {
            Setup::Combine { bodies, op, keep_tools } => {
                let (target, tools) = bodies.split_first()?;
                if tools.is_empty() {
                    return None;
                }
                let tools: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
                Some(("solid.combine", json!({ "target": target.name, "tools": tools, "operation": COMBINE_OPS[*op].0, "keep_tools": keep_tools })))
            }
            Setup::Scale { body, bottom, from_middle, factor, per_axis, factors } => {
                let body = body.as_ref()?;
                let mut p = json!({ "bodies": [body.name] });
                if *per_axis {
                    let f: Vec<f64> = factors.iter().map(|t| pct(t)).collect::<Option<_>>()?;
                    p["factors"] = json!(f);
                } else {
                    p["factor"] = json!(pct(factor)?);
                }
                let mut c = body.center;
                // about the middle of the underside: the body stays on what it stands on
                if let (false, Some(z)) = (from_middle, bottom) {
                    c[2] = *z;
                }
                p["origin"] = json!(c);
                Some(("solid.scale", p))
            }
            Setup::Split { body, base, at } => {
                let body = body.as_ref()?;
                let axis = BASE_AXIS[*base];
                let mut origin = body.center;
                origin[axis] = parse_mm(at)?;
                let mut normal = [0.0; 3];
                normal[axis] = 1.0;
                Some(("solid.split_body", json!({ "body": body.name, "plane": { "origin": origin, "normal": normal } })))
            }
            Setup::OffsetFace { faces, distance } => {
                if faces.is_empty() {
                    return None;
                }
                let faces: Vec<[f64; 3]> = faces.iter().map(|f| f.point).collect();
                Some(("solid.offset_face", json!({ "faces": faces, "distance": format!("{} mm", parse_mm(distance)?) })))
            }
            Setup::Emboss { sketch, deboss, depth } => {
                let depth = parse_mm(depth).filter(|d| *d > 0.0)?;
                Some(("solid.emboss", json!({ "sketch": (*sketch)?, "depth": format!("{depth} mm"), "mode": if *deboss { "deboss" } else { "emboss" } })))
            }
            Setup::Loft { sketches, new_body } => {
                if sketches.len() < 2 {
                    return None;
                }
                let sections: Vec<Value> = sketches.iter().map(|id| json!({ "sketch": id })).collect();
                let mut p = json!({ "sections": sections });
                if *new_body {
                    p["operation"] = json!("new");
                }
                Some(("solid.loft", p))
            }
            Setup::Sweep { profile, path, new_body } => {
                let (profile, path) = ((*profile)?, (*path)?);
                if profile == path {
                    return None;
                }
                let curves = self.sketch_curve_ids(path);
                if curves.is_empty() {
                    return None;
                }
                let mut p = json!({ "sketch": profile, "path_sketch": path, "path": curves });
                if *new_body {
                    p["operation"] = json!("new");
                }
                Some(("solid.sweep", p))
            }
            Setup::Align { body, from, to, how } => {
                let (body, from, to) = (body.as_ref()?, (*from)?, (*to)?);
                let mut p = json!({ "bodies": [body.name] });
                match how {
                    0 => {
                        p["from_face"] = json!(from);
                        p["to_face"] = json!(to);
                    }
                    k => {
                        let snap = if *k == 1 { "vertex" } else { "face_center" };
                        p["from"] = json!({ "snap": snap, "at": from });
                        p["to"] = json!({ "snap": snap, "at": to });
                    }
                }
                Some(("solid.align", p))
            }
            Setup::Plane { face, base, at, angled, angle, axis } => {
                let on = match face {
                    Some(f) => json!({ "face": f.point }),
                    None => json!(BASES[*base].0),
                };
                if *angled {
                    // turned only about an axis in a base plane (a face has no named axes)
                    if face.is_some() || !BASE_TURN[*base].contains(axis) {
                        return None;
                    }
                    Some(("construct.plane.at_angle", json!({ "base": on, "axis": AXES[*axis], "angle": format!("{} deg", num(angle)?) })))
                } else {
                    Some(("construct.plane.offset", json!({ "base": on, "offset": format!("{} mm", parse_mm(at)?) })))
                }
            }
            Setup::Axis { from } => from.as_ref()?.axis(),
            Setup::Point { from } => Some(from.as_ref()?.point()),
        }
    }

    /// The preview while a body tool (not the construction plane) is set up.
    pub(super) fn body_preview(&self, b: &BodyState) -> Option<(&'static str, Value)> {
        if b.setup.tool().constructs() {
            return None;
        }
        self.body_command(b)
    }

    /// After the view: taps pick bodies or faces, and what is picked is marked.
    pub(super) fn body_tool_after(&mut self, painter: &egui::Painter) {
        let Some(b) = self.body_state() else { return };
        if b.revision != self.revision {
            // the design changed (an Anwenden or an undo): picks start over, values stay
            let ids: Vec<u64> = self.sketch_list().into_iter().map(|(id, _)| id).collect();
            let revision = self.revision;
            if let Some(b) = self.body_state_mut() {
                b.setup.start_over(&ids, false);
                b.revision = revision;
            }
        }
        if let Some(at) = self.view.clicked_at.take() {
            self.body_tool_tap(at);
        }
        let Some(b) = self.body_state() else { return };
        if !self.live.showing() {
            for f in b.setup.faces() {
                self.view.draw_face(painter, f, style::pal().accent.gamma_multiply(0.45));
            }
        }
        if let Setup::Axis { from } | Setup::Point { from } = &b.setup {
            self.paint_anchors(painter, from.as_ref(), b.setup.tool() == BodyTool::Point);
        }
        // what is picked, marked at each body's middle (the first one in Kombinieren stays)
        let combine = b.setup.tool() == BodyTool::Combine;
        for (i, body) in b.setup.bodies().into_iter().enumerate() {
            let c = body.center;
            let Some(at) = self.view.project(cad_record::Vec3::new(c[0], c[1], c[2])) else { continue };
            let name = feature_name(&body.name);
            let text = match (combine, i) {
                (true, 0) => tf!("bleibt · {name}", "stays · {name}"),
                (true, _) => tf!("Werkzeug · {name}", "tool · {name}"),
                _ => name,
            };
            painter.circle_filled(at, 4.0, style::pal().accent);
            crate::direct::label(painter, at + egui::vec2(0.0, -18.0), &text, true);
        }
    }

    /// A tap in the view while a body tool is on.
    fn body_tool_tap(&mut self, at: egui::Pos2) {
        let Some(tool) = self.body_state().map(|b| b.setup.tool()) else { return };
        match tool {
            BodyTool::Combine | BodyTool::Scale | BodyTool::Split => {
                let Some((name, c)) = self.body_at(at) else { return };
                let picked = Picked { center: [c.x, c.y, c.z], name };
                let bottom = if tool == BodyTool::Scale { self.body_bbox(&picked.name).map(|(lo, _)| lo.z) } else { None };
                let Some(b) = self.body_state_mut() else { return };
                match &mut b.setup {
                    Setup::Combine { bodies, .. } => ops::toggle(bodies, picked, |a, b| a.name == b.name),
                    Setup::Scale { body, bottom: low, .. } => {
                        *body = Some(picked);
                        *low = bottom;
                    }
                    Setup::Split { body, base, at } => {
                        *at = fmt_mm(picked.center[BASE_AXIS[*base]]);
                        *body = Some(picked);
                    }
                    _ => {}
                }
            }
            BodyTool::Emboss => {
                // a tap on a face: the text already written on it, or else a new text written
                // right there (then back to Prägen). On a round wall the text is written on the
                // plane touching it there, and the kernel wraps it around the wall.
                let Some(face) = self.view.face_at(at) else { return };
                if let Some(id) = self.free_sketch_on(&face) {
                    if let Some(BodyState { setup: Setup::Emboss { sketch, .. }, .. }) = self.body_state_mut() {
                        *sketch = Some(id);
                    }
                    return;
                }
                let plane = if self.view.face_is_planar(&face) { json!({ "face": face.point }) } else { touching_plane(&face) };
                if self.sketch_on(plane, Tool::Text, t!("Text auf die Fläche schreiben, dann Fertig", "Write the text on the face, then Done")) {
                    self.end_mode();
                    self.after_sketch = Some(BodyTool::Emboss);
                }
            }
            BodyTool::Align => {
                let Some(face) = self.view.face_at(at) else { return };
                let first = matches!(self.body_state().map(|b| &b.setup), Some(Setup::Align { from: None, .. }));
                let moving = if first { self.body_at(at) } else { None };
                // the target is on another body: a body cannot be put against itself
                let own = |b: &BodyState| match &b.setup {
                    Setup::Align { body: Some(p), .. } => Some(p.name.clone()),
                    _ => None,
                };
                if !first && let Some(mine) = self.body_state().and_then(own) && self.body_at(at).is_some_and(|(n, _)| n == mine) {
                    self.status = (t!("Das Ziel muss auf einem anderen Körper liegen", "The target has to be on another body").into(), true);
                    return;
                }
                if let Some(Setup::Align { body, from, to, .. }) = self.body_state_mut().map(|b| &mut b.setup) {
                    if let Some((name, c)) = moving {
                        *body = Some(Picked { center: [c.x, c.y, c.z], name });
                        *from = Some(face.point);
                    } else if from.is_some() {
                        *to = Some(face.point);
                    }
                }
            }
            BodyTool::OffsetFace | BodyTool::Plane => {
                let Some(face) = self.view.face_at(at) else { return };
                if tool == BodyTool::Plane && !self.view.face_is_planar(&face) {
                    self.status = (t!("Eine Ebene braucht eine flache Fläche", "A construction plane needs a flat face").into(), true);
                    return;
                }
                let same = |a: &FacePick, b: &FacePick| a.mesh == b.mesh && a.face == b.face;
                match self.body_state_mut().map(|b| &mut b.setup) {
                    Some(Setup::OffsetFace { faces, .. }) => ops::toggle(faces, face, same),
                    Some(Setup::Plane { face: picked, .. }) => *picked = if picked.as_ref().is_some_and(|p| same(p, &face)) { None } else { Some(face) },
                    _ => {}
                }
            }
            BodyTool::Axis | BodyTool::Point => {
                let Some(picked) = self.anchor_at(at, tool == BodyTool::Point) else {
                    self.status = (tool.hint().into(), true);
                    return;
                };
                if let Some(Setup::Axis { from } | Setup::Point { from }) = self.body_state_mut().map(|b| &mut b.setup) {
                    *from = Some(picked);
                }
            }
            BodyTool::Loft | BodyTool::Sweep => {}
        }
    }

    /// Bottom centre while a body tool is on.
    pub(super) fn body_tool_bar(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.body_state().cloned() else { return };
        let tool = b.setup.tool();
        let mut apply = false;
        let mut close = false;
        let sketches = self.sketch_list();
        // edited on a copy: the tool's state as it was stays readable meanwhile (the preview
        // label reads it)
        let (_, pressed) = style::tool_bar(ctx, "bodytoolbar", |ui, buttons| {
            ui.label(egui::RichText::new(tool.title()).strong().color(style::pal().accent));
            ui.separator();
            setup_inputs(ui, &mut b.setup, &sketches);
            let ready = self.body_command(&b).is_some();
            if ready {
                if !tool.constructs() {
                    self.live_preview_label(ui);
                }
                buttons.main(t!("Fertig", "Done"), true);
                // Enter (on the keyboard or the number pad) applies, as in the other bars
                apply |= ui.input(|i| i.key_pressed(egui::Key::Enter));
            }
            buttons.cancel(t!("Abbrechen", "Cancel"));
            // a tap on empty space: Fertig when there is something to do, else just close; not in
            // the tools that pick several things one after another, where a missed tap is no "done"
            let picks_several = matches!(tool, BodyTool::Combine | BodyTool::Split | BodyTool::Loft | BodyTool::Sweep | BodyTool::Plane | BodyTool::Axis | BodyTool::Point | BodyTool::Align);
            if std::mem::take(&mut self.empty_tap) && !picks_several {
                apply |= ready;
                close |= !ready;
            }
        });
        apply |= pressed.main;
        close |= pressed.cancel;
        if close {
            self.end_mode();
            return;
        }
        let command = if apply { self.body_command(&b) } else { None };
        if let Some(state) = self.body_state_mut() {
            *state = b.clone();
        }
        let Some((cmd, p)) = command else { return };
        let ok = match &b.setup {
            Setup::Combine { op, .. } => [t!("Verbunden", "Joined"), t!("Ausgeschnitten", "Cut"), t!("Schnittmenge gebildet", "Intersected")].get(*op).copied().unwrap_or_default().to_string(),
            s => s.tool().done().to_string(),
        };
        let used = b.setup.sketches_used();
        let used: Vec<String> = sketches.iter().filter(|(id, _)| used.contains(id)).map(|(_, n)| n.clone()).collect();
        let done = self.run(cmd, p, &ok);
        if done && !used.is_empty() {
            match self.session.execute("browser.visibility", &json!({ "items": used, "visible": false })) {
                Ok(_) => self.view.stale = true,
                Err(e) => log::warn!("Skizzen ausblenden: {e}"),
            }
        }
        // done: Fertig closes the tool; not done: what was picked stays picked
        if done {
            self.end_mode();
            return;
        }
        let revision = self.revision;
        if let Some(b) = self.body_state_mut() {
            b.revision = revision;
        }
    }
}

/// The bar's choices and fields for a tool's setup.
fn setup_inputs(ui: &mut egui::Ui, setup: &mut Setup, sketches: &[(u64, String)]) {
    use style::dim;
    let field = |ui: &mut egui::Ui, v: &mut String, w: f32| super::keypad::number(ui, egui::TextEdit::singleline(v).desired_width(w));
    let body_or = |ui: &mut egui::Ui, body: &Option<Picked>| match body {
        None => dim(ui, t!("Körper antippen", "Tap a body")),
        Some(b) => {
            ui.label(egui::RichText::new(feature_name(&b.name)).strong());
        }
    };
    match setup {
        Setup::Combine { bodies, op, keep_tools } => {
            combo(ui, "combineop", op, &COMBINE_OPS.map(|o| o.1.get()));
            match bodies.split_first() {
                None => dim(ui, t!("Körper antippen, der bleibt", "Tap the body that stays")),
                Some((t, rest)) => {
                    ui.label(egui::RichText::new(feature_name(&t.name)).strong());
                    if rest.is_empty() {
                        dim(ui, t!("· jetzt Werkzeugkörper antippen", "· now tap the tool bodies"));
                    } else {
                        dim(ui, &tf!("mit {}", "with {}", rest.iter().map(|b| feature_name(&b.name)).collect::<Vec<_>>().join(", ")));
                    }
                }
            }
            ui.checkbox(keep_tools, t!("Werkzeuge behalten", "Keep tools"));
        }
        Setup::Scale { body, from_middle, factor, per_axis, factors, .. } => {
            body_or(ui, body);
            ui.checkbox(per_axis, t!("je Achse", "per axis"));
            if *per_axis {
                for (i, a) in AXES.iter().enumerate() {
                    dim(ui, *a);
                    field(ui, &mut factors[i], 44.0);
                }
            } else {
                dim(ui, t!("Faktor", "Factor"));
                field(ui, factor, 50.0);
            }
            dim(ui, "%");
            let mut about = usize::from(*from_middle);
            combo(ui, "scaleabout", &mut about, &[t!("Boden bleibt", "Base stays"), t!("um die Mitte", "about the middle")]);
            *from_middle = about == 1;
        }
        Setup::Split { body, base, at } => {
            body_or(ui, body);
            dim(ui, t!("Schnitt parallel zu", "Cut parallel to"));
            let before = *base;
            combo(ui, "splitbase", base, &BASES.map(|b| b.1.get()));
            if *base != before
                && let Some(b) = body
            {
                *at = fmt_mm(b.center[BASE_AXIS[*base]]);
            }
            dim(ui, [t!("bei Z", "at Z"), t!("bei Y", "at Y"), t!("bei X", "at X")][*base]);
            field(ui, at, style::LENGTH_FIELD);
        }
        Setup::OffsetFace { faces, distance } => {
            match faces.len() {
                0 => dim(ui, t!("Flächen antippen", "Tap faces")),
                n => {
                    ui.label(egui::RichText::new(if n == 1 { t!("1 Fläche", "1 face").to_string() } else { tf!("{n} Flächen", "{n} faces") }).strong());
                }
            }
            dim(ui, t!("Abstand (− = hinein)", "Distance (− = inwards)"));
            field(ui, distance, style::LENGTH_FIELD);
        }
        Setup::Emboss { sketch, deboss, depth } => {
            // what is embossed is picked in the view: a tap on a face
            match sketch.and_then(|id| sketches.iter().find(|(i, _)| *i == id)) {
                Some((_, name)) => {
                    ui.label(egui::RichText::new(feature_name(name)).strong());
                    if ui.small_button(t!("neuer Text", "new text")).on_hover_text(t!("Danach eine Fläche antippen und neuen Text schreiben", "Then tap a face and write new text")).clicked() {
                        *sketch = None;
                    }
                }
                None => dim(ui, t!("Fläche antippen, dann Text schreiben", "Tap a face, then write text")),
            }
            let mut mode = usize::from(*deboss);
            combo(ui, "embossmode", &mut mode, &[t!("erhaben", "raised"), t!("vertieft", "sunk")]);
            *deboss = mode == 1;
            dim(ui, t!("Tiefe", "Depth"));
            field(ui, depth, 60.0);
        }
        Setup::Loft { sketches: picked, new_body } => {
            if sketches.len() < 2 {
                dim(ui, t!("Es braucht mindestens zwei Skizzen", "At least two sketches are needed"));
            }
            for (id, name) in sketches {
                let pos = picked.iter().position(|i| i == id);
                let label = match pos {
                    Some(p) => format!("{}. {}", p + 1, feature_name(name)),
                    None => feature_name(name),
                };
                if ui.add(egui::Button::new(label).selected(pos.is_some())).clicked() {
                    ops::toggle(picked, *id, |a, b| a == b);
                }
            }
            ui.checkbox(new_body, t!("Neuer Körper", "New body"));
        }
        Setup::Sweep { profile, path, new_body } => {
            if sketches.len() < 2 {
                dim(ui, t!("Es braucht eine Profil- und eine Pfad-Skizze", "A profile sketch and a path sketch are needed"));
            } else {
                dim(ui, t!("Profil", "Profile"));
                pick_sketch(ui, "sweepprofile", sketches, profile);
                dim(ui, t!("Pfad", "Path"));
                pick_sketch(ui, "sweeppath", sketches, path);
            }
            ui.checkbox(new_body, t!("Neuer Körper", "New body"));
        }
        Setup::Align { body, from, to, how } => {
            combo(ui, "alignhow", how, &ALIGN_HOW.map(|t| t.get()));
            match (body.as_ref().map(|b| feature_name(&b.name)), to.is_some()) {
                (None, _) => dim(ui, t!("Stelle am Körper antippen, der sich bewegt", "Tap the spot on the body that moves")),
                (Some(name), false) => {
                    ui.label(egui::RichText::new(name).strong());
                    dim(ui, t!("· jetzt das Ziel antippen", "· now tap the target"));
                }
                (Some(name), true) => {
                    ui.label(egui::RichText::new(name).strong());
                    dim(ui, t!("→ Ziel", "→ target"));
                    if ui.small_button("×").on_hover_text(t!("Neu wählen", "Pick again")).clicked() {
                        *body = None;
                        *from = None;
                        *to = None;
                    }
                }
            }
        }
        Setup::Plane { face, base, at, angled, angle, axis } => {
            if face.is_none() {
                combo(ui, "planebase", base, &BASES.map(|b| b.1.get()));
                dim(ui, t!("oder Fläche antippen", "or tap a face"));
                let mut mode = usize::from(*angled);
                combo(ui, "planemode", &mut mode, &[t!("versetzt", "offset"), t!("gedreht", "turned")]);
                *angled = mode == 1;
            } else {
                ui.label(egui::RichText::new(t!("an der Fläche", "at the face")).strong());
                if ui.small_button("×").on_hover_text(t!("Fläche abwählen", "Unpick the face")).clicked() {
                    *face = None;
                }
                // at a face only an offset: it has no axes to turn about
                *angled = false;
            }
            if *angled {
                dim(ui, t!("um", "about"));
                let turn = BASE_TURN[*base];
                let mut i = turn.iter().position(|a| a == axis).unwrap_or(0);
                combo(ui, "planeaxis", &mut i, &turn.map(|a| AXES[a]));
                *axis = turn[i];
                field(ui, angle, 44.0);
                dim(ui, "°");
            } else {
                dim(ui, t!("Abstand", "Distance"));
                field(ui, at, style::LENGTH_FIELD);
            }
        }
        Setup::Axis { from: Some(a) } | Setup::Point { from: Some(a) } => {
            ui.label(egui::RichText::new(a.name()).strong());
        }
        Setup::Axis { from: None } => dim(ui, t!("Kante oder runde Fläche antippen", "Tap an edge or a round face")),
        Setup::Point { from: None } => dim(ui, t!("Ecke, Kante oder runde Fläche antippen", "Tap a corner, an edge or a round face")),
    }
}

/// The plane touching a round face where it was tapped, for text to wrap around it: its y
/// along the world's up (a standing cylinder's axis; the world's Y for one lying along Z), so the
/// line of text runs around the wall.
fn touching_plane(face: &FacePick) -> Value {
    let n = face.normal;
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    let n = [n[0] / len, n[1] / len, n[2] / len];
    let up = if n[2].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    // y: up with its part along the normal taken out; x: y × n (so x, y, n turn right-handed)
    let d = up[0] * n[0] + up[1] * n[1] + up[2] * n[2];
    let y = [up[0] - d * n[0], up[1] - d * n[1], up[2] - d * n[2]];
    let yl = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt().max(1e-12);
    let y = [y[0] / yl, y[1] / yl, y[2] / yl];
    let x = [y[1] * n[2] - y[2] * n[1], y[2] * n[0] - y[0] * n[2], y[0] * n[1] - y[1] * n[0]];
    json!({ "origin": face.point, "x_dir": x, "y_dir": y })
}

/// A sketch to choose, or none yet ("– wählen –").
fn pick_sketch(ui: &mut egui::Ui, id: &str, sketches: &[(u64, String)], pick: &mut Option<u64>) {
    let names: Vec<String> = std::iter::once(CHOOSE.to_string()).chain(sketches.iter().map(|(_, n)| feature_name(n))).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut idx = pick.and_then(|p| sketches.iter().position(|(i, _)| *i == p)).map_or(0, |i| i + 1);
    combo(ui, id, &mut idx, &refs);
    *pick = idx.checked_sub(1).map(|i| sketches[i].0);
}
