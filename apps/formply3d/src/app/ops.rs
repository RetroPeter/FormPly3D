//! Operations that wait for picks in the view and a value in the bottom bar: extrude, revolve,
//! fillet, chamfer, shell, pull a face, a sketch dimension, mirror, pattern and measure. Each
//! carries what it has picked ([`Op`]); the values typed are remembered between uses
//! ([`OpValues`]).

use super::*;

/// An operation in progress and what it has picked.
#[derive(Clone, Debug)]
pub(super) enum Op {
    Extrude,
    Revolve,
    Fillet(Vec<EdgePick>),
    Chamfer(Vec<EdgePick>),
    /// The faces to open.
    Shell(Vec<FacePick>),
    /// The face pulled out or pushed in.
    Pull(FacePick),
    /// The sketch curve to dimension.
    Dimension(CurveHit),
    /// The bodies tapped (name and middle) to mirror.
    Mirror(Vec<(String, [f64; 3])>),
    /// The bodies tapped to repeat.
    Pattern(Vec<(String, [f64; 3])>),
    Measure { picks: Vec<MeasurePick>, result: Vec<String> },
}

impl Op {
    /// What to do next, for the hint line.
    pub(super) fn hint(&self) -> Option<&'static str> {
        Some(match self {
            Op::Fillet(_) => t!("Abrundung: Kanten antippen (nochmal antippen hebt die Auswahl auf), dann Radius und Fertig", "Fillet: tap edges (tap again to unpick), then radius and Done"),
            Op::Chamfer(_) => t!("Abschrägung: Kanten antippen, dann Abstand und Fertig", "Chamfer: tap edges, then distance and Done"),
            Op::Shell(_) => t!("Gehäuse: Flächen antippen, die offen sein sollen, dann Wandstärke", "Shell: tap the faces to leave open, then the wall thickness"),
            Op::Revolve => t!("Rotation: Achse und Winkel wählen (die letzte Skizze wird gedreht)", "Revolve: choose axis and angle (the last sketch is revolved)"),
            Op::Mirror(_) => t!("Spiegeln: Körper antippen (oder ein Element im Verlauf öffnen), Ebene wählen", "Mirror: tap bodies (or open a feature in the history), choose the plane"),
            Op::Pattern(_) => t!("Muster: Körper antippen (oder ein Element im Verlauf öffnen), Anzahl und Abstand", "Pattern: tap bodies (or open a feature in the history), count and spacing"),
            Op::Measure { .. } => t!("Messen: Kante, Fläche oder Punkt antippen, für Abstand und Winkel ein zweites", "Measure: tap an edge, face or point, a second one for distance and angle"),
            Op::Extrude | Op::Pull(_) | Op::Dimension(_) => return None,
        })
    }
}

/// A picked edge, face or construction point for measuring.
#[derive(Clone, Debug)]
pub(super) enum MeasurePick {
    /// An edge or face, with the body seen there when it was picked (where bodies touch, the
    /// point lies on both).
    Edge(EdgePick, Option<String>),
    Face(FacePick, Option<String>),
    Point { name: String, at: cad_record::Vec3 },
}

impl MeasurePick {
    /// The pick as `inspect.measure` takes it, on the body seen there or (`on_seen` false) on any.
    fn item(&self, on_seen: bool) -> Value {
        let (kind, point, body) = match self {
            MeasurePick::Edge(e, body) => ("edge", e.point, body),
            MeasurePick::Face(f, body) => ("face", f.point, body),
            MeasurePick::Point { name, .. } => return json!({ "type": "construction_point", "name": name }),
        };
        let mut item = json!({ "type": kind, "point": point });
        if let Some(body) = body.as_ref().filter(|_| on_seen) {
            item["body"] = json!(body);
        }
        item
    }
}

pub(super) const AXES: [(&str, Text); 5] = [
    ("y", Text::new("Skizzen-Y-Achse", "Sketch Y axis")),
    ("x", Text::new("Skizzen-X-Achse", "Sketch X axis")),
    ("X", Text::new("Welt X", "World X")),
    ("Y", Text::new("Welt Y", "World Y")),
    ("Z", Text::new("Welt Z", "World Z")),
];
const PLANES: [(&str, Text); 3] = [("YZ", Text::new("YZ (links/rechts)", "YZ (left/right)")), ("XZ", Text::new("XZ (vorne/hinten)", "XZ (front/back)")), ("XY", Text::new("XY (oben/unten)", "XY (top/bottom)"))];
const DIRS: [([f64; 3], &str); 3] = [([1.0, 0.0, 0.0], "X"), ([0.0, 1.0, 0.0], "Y"), ([0.0, 0.0, 1.0], "Z")];

/// A choice in a bar: what the kernel is told, and what the menu shows.
type Choice = (String, String);

/// The kernel value of choice `i` (the first, when the design no longer has the one chosen).
fn chosen(choices: &[Choice], i: usize) -> &str {
    choices.get(i).or(choices.first()).map_or("", |c| c.0.as_str())
}

/// Texts as a menu takes them.
fn refs(texts: &[String]) -> Vec<&str> {
    texts.iter().map(String::as_str).collect()
}
/// How a new extrusion combines with the bodies already there.
pub(super) const OPERATIONS: [(&str, Text); 5] = [
    ("auto", Text::new("Automatisch", "Automatic")),
    ("new", Text::new("Neuer Körper", "New body")),
    ("join", Text::new("Verbinden", "Join")),
    ("cut", Text::new("Ausschneiden", "Cut")),
    ("intersect", Text::new("Schnittmenge", "Intersect")),
];

/// The values typed or chosen in the bars, kept for the next use.
pub(super) struct OpValues {
    pub extrude_distance: String,
    /// Index into [`OPERATIONS`] (also the extrude arrow's choice).
    pub operation: usize,
    pub flip: bool,
    pub through_all: bool,
    pub fillet_radius: String,
    pub chamfer_distance: String,
    /// Rounding and bevelling take the edges running on without a kink along (the kernel's
    /// tangent chain).
    pub edge_chain: bool,
    pub shell_thickness: String,
    /// Into [`FormPlyApp::revolve_axes`].
    pub revolve_axis: usize,
    pub revolve_angle: String,
    /// Into [`FormPlyApp::mirror_planes`].
    pub mirror_plane: usize,
    pub mirror_join: bool,
    pub pattern_circular: bool,
    /// Into [`FormPlyApp::pattern_dirs`].
    pub pattern_dir: usize,
    pub pattern_count: String,
    pub pattern_spacing: String,
    pub pattern_angle: String,
    pub pull_distance: String,
    /// The size typed for the sketch curve being dimensioned.
    pub dim_value: String,
    /// A circle's size typed as its radius (else its diameter).
    pub dim_radius: bool,
}

impl Default for OpValues {
    fn default() -> Self {
        OpValues {
            extrude_distance: "20 mm".into(),
            operation: 0,
            flip: false,
            through_all: false,
            fillet_radius: "2 mm".into(),
            chamfer_distance: "1 mm".into(),
            edge_chain: true,
            shell_thickness: "2 mm".into(),
            revolve_axis: 0,
            revolve_angle: "360".into(),
            mirror_plane: 0,
            mirror_join: true,
            pattern_circular: false,
            pattern_dir: 0,
            pattern_count: "3".into(),
            pattern_spacing: "10 mm".into(),
            pattern_angle: "360".into(),
            pull_distance: "5 mm".into(),
            dim_value: String::new(),
            dim_radius: false,
        }
    }
}

impl OpValues {
    /// What Extrudieren runs (also for its preview).
    pub(super) fn extrude_params(&self) -> Value {
        let mut p = json!({ "operation": OPERATIONS[self.operation].0 });
        if self.through_all {
            p["through_all"] = json!(true);
        } else {
            p["distance"] = json!(self.extrude_distance.clone());
        }
        if self.flip {
            p["direction"] = json!("negative");
        }
        p
    }

    /// What Drehen runs (also for its preview).
    fn revolve_params(&self, axis: &str) -> Value {
        let mut p = json!({ "axis": axis, "angle": with_deg(&self.revolve_angle) });
        // a revolve knows no "auto": then the kernel's own choice (a new body or join)
        if OPERATIONS[self.operation].0 != "auto" {
            p["operation"] = json!(OPERATIONS[self.operation].0);
        }
        p
    }
}

/// Picks `item` if it is not picked yet, else unpicks it.
pub(super) fn toggle<T>(list: &mut Vec<T>, item: T, same: impl Fn(&T, &T) -> bool) {
    match list.iter().position(|x| same(x, &item)) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(item),
    }
}

impl FormPlyApp {
    /// The axes to turn about: the sketch's and the world's, then the construction axes.
    fn revolve_axes(&self) -> Vec<Choice> {
        AXES.iter().map(|(k, t)| (k.to_string(), t.get().to_string())).chain(self.axis_names()).collect()
    }

    /// The planes to mirror at: the base planes, then the construction planes.
    fn mirror_planes(&self) -> Vec<Choice> {
        PLANES.iter().map(|(k, t)| (k.to_string(), t.get().to_string())).chain(self.plane_names()).collect()
    }

    /// The directions to repeat along (or axes to repeat about): X, Y, Z, then the construction
    /// axes; each with its direction.
    fn pattern_dirs(&self) -> Vec<(Choice, [f64; 3])> {
        let world = DIRS.iter().map(|(d, k)| ((k.to_string(), k.to_string()), *d));
        let made = cad_engine::view::construction_axes(&self.session).into_iter().map(|(_, name, _, d)| ((name.clone(), feature_name(&name)), [d.x, d.y, d.z]));
        world.chain(made).collect()
    }

    fn revolve_params(&self) -> Value {
        self.values.revolve_params(chosen(&self.revolve_axes(), self.values.revolve_axis))
    }

    /// The command the operation runs on Apply, for its live preview: shown as soon as the
    /// value makes sense.
    pub(super) fn op_preview(&self, op: &Op) -> Option<(&'static str, Value)> {
        let v = &self.values;
        match op {
            Op::Extrude if v.through_all || parse_mm(&v.extrude_distance).is_some_and(|d| d > 0.0) => Some(("solid.extrude", v.extrude_params())),
            Op::Revolve if v.revolve_angle.trim().trim_end_matches('°').trim().replace(',', ".").parse::<f64>().is_ok_and(|a| a > 0.0) => Some(("solid.revolve", self.revolve_params())),
            Op::Fillet(edges) if !edges.is_empty() => {
                let r = parse_mm(&v.fillet_radius).filter(|r| *r > 0.0)?;
                Some(("solid.fillet", json!({ "edges": points(edges), "radius": format!("{r} mm"), "tangent_chain": v.edge_chain })))
            }
            Op::Chamfer(edges) if !edges.is_empty() => {
                let d = parse_mm(&v.chamfer_distance).filter(|d| *d > 0.0)?;
                Some(("solid.chamfer", json!({ "edges": points(edges), "distance": format!("{d} mm"), "tangent_chain": v.edge_chain })))
            }
            // the faces to open picked: a closed shell looks the same from outside
            Op::Shell(faces) if !faces.is_empty() && parse_mm(&v.shell_thickness).is_some_and(|t| t > 0.0) => Some(("solid.shell", shell_params(faces, &v.shell_thickness))),
            Op::Mirror(_) | Op::Pattern(_) => self.copy_command(op),
            _ => None,
        }
    }

    /// The command of a mirror or pattern with the values typed (for Apply and the preview).
    fn copy_command(&self, op: &Op) -> Option<(&'static str, Value)> {
        let v = &self.values;
        match op {
            Op::Mirror(bodies) => {
                let (key, names) = self.op_target(bodies)?;
                let mut p = json!({ key: names, "plane": chosen(&self.mirror_planes(), v.mirror_plane) });
                if v.mirror_join {
                    p["combine"] = json!(true);
                }
                Some(("solid.mirror", p))
            }
            Op::Pattern(bodies) => {
                let (key, names) = self.op_target(bodies)?;
                let count = v.pattern_count.trim().parse::<u32>().ok().filter(|c| *c >= 2)?;
                let dirs = self.pattern_dirs();
                let ((axis, _), dir) = dirs.get(v.pattern_dir).or(dirs.first())?;
                Some(if v.pattern_circular {
                    ("solid.pattern.circular", json!({ key: names, "axis": axis, "count": count, "angle": with_deg(&v.pattern_angle) }))
                } else {
                    parse_mm(&v.pattern_spacing).filter(|d| d.abs() > 1e-9)?;
                    ("solid.pattern.rectangular", json!({ key: names, "dir1": dir, "count1": count, "spacing1": with_unit(&v.pattern_spacing) }))
                })
            }
            _ => None,
        }
    }

    /// What mirror and pattern act on: the bodies tapped, else the feature opened in the
    /// history (not a sketch): the command's key ("bodies" or "features") and the names.
    /// The pattern's spacing set to the body's size in the pattern's direction, so the copies
    /// stand side by side and do not overlap.
    pub(super) fn pattern_spacing_for(&mut self, body: &str) {
        let dir = self.pattern_dirs().get(self.values.pattern_dir).map_or([1.0, 0.0, 0.0], |(_, d)| *d);
        if let Some((lo, hi)) = self.body_bbox(body) {
            // the box's reach along the direction
            let len = dir.iter().map(|d| d * d).sum::<f64>().sqrt().max(1e-12);
            let size = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z].iter().zip(dir).map(|(s, d)| s * d.abs() / len).sum::<f64>();
            if size > 1e-6 {
                self.values.pattern_spacing = fmt_mm(size);
            }
        }
    }

    fn op_target(&self, bodies: &[(String, [f64; 3])]) -> Option<(&'static str, Vec<String>)> {
        if !bodies.is_empty() {
            return Some(("bodies", bodies.iter().map(|(n, _)| n.clone()).collect()));
        }
        let doc = self.session.design();
        let f = self.selected_feature.and_then(|id| doc.features.iter().find(|f| f.id == id))?;
        (!matches!(f.kind, cad_engine::doc::FeatureKind::Sketch { .. })).then(|| ("features", vec![f.name.clone()]))
    }

    /// Mirror and pattern start with the only body picked when there is just one (and no
    /// feature is open in the history to act on).
    pub(super) fn bodies_to_start_with(&mut self) -> Vec<(String, [f64; 3])> {
        if self.selected_feature.is_some() {
            return Vec::new();
        }
        let names: Vec<String> = self.session.execute("inspect.measure", &json!({ "names_only": true })).ok().and_then(|v| v["bodies"].as_array().map(|a| a.iter().filter_map(|b| b["name"].as_str().map(str::to_string)).collect())).unwrap_or_default();
        match names.as_slice() {
            [one] => {
                let c = self.body_bbox(one).map_or([0.0; 3], |(lo, hi)| [(lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, (lo.z + hi.z) / 2.0]);
                vec![(one.clone(), c)]
            }
            _ => Vec::new(),
        }
    }

    /// What one or two picks measure, one value (or the three axes) a part. An edge or face is on
    /// the body seen there when it was picked; failing that, the kernel takes the nearest body with one.
    fn measure(&mut self, picks: &[MeasurePick]) -> Vec<String> {
        let items = |on_seen: bool| -> Vec<Value> { picks.iter().map(|m| m.item(on_seen)).collect() };
        let (seen, anywhere) = (items(true), items(false));
        let result = self.session.execute("inspect.measure", &json!({ "items": seen })).or_else(|_| self.session.execute("inspect.measure", &json!({ "items": anywhere })));
        let Ok(r) = result else { return vec![t!("Nicht messbar", "Not measurable").into()] };
        let mut parts = Vec::new();
        for (i, it) in r["items"].as_array().into_iter().flatten().enumerate() {
            let f = |k: &str| it[k].as_f64();
            // an edge's length from the drawn edge itself: the kernel's answer can belong to
            // another edge of the face (a circle gave the seam's length)
            if let Some(MeasurePick::Edge(e, _)) = picks.get(i) {
                parts.push(tf!("Länge {}", "Length {}", fmt_mm(self.view.edge_length(e.line))));
                if let Some(d) = self.view.circle_diameter(e.line) {
                    parts.push(format!("Ø {}", fmt_mm(d)));
                }
                continue;
            }
            if let Some(l) = f("length_mm") {
                parts.push(tf!("Länge {}", "Length {}", fmt_mm(l)));
            }
            if let Some(d) = f("diameter_mm").or_else(|| f("diameter")) {
                parts.push(format!("Ø {}", fmt_mm(d)));
            }
            if let Some(a) = f("area_mm2") {
                parts.push(tf!("Fläche {} mm²", "Area {} mm²", decimal(a, 2)));
            }
        }
        if let Some(d) = r["distance_mm"].as_f64() {
            parts.push(tf!("Abstand {}", "Distance {}", fmt_mm(d)));
            // and along each axis
            if let Some(dl) = r["delta"].as_array().filter(|a| a.len() == 3) {
                let axis: Vec<String> = ["X", "Y", "Z"].iter().zip(dl).filter_map(|(n, v)| v.as_f64().map(|v| format!("{n} {}", fmt_mm(v.abs())))).collect();
                if !axis.is_empty() {
                    parts.push(axis.join(" "));
                }
            }
        }
        if let Some(a) = r["angle_deg"].as_f64().filter(|_| picks.len() == 2) {
            parts.push(tf!("Winkel {}°", "Angle {}°", decimal(a, 1)));
        }
        if parts.is_empty() {
            parts.push(t!("Nicht messbar", "Not measurable").into());
        }
        parts
    }

    /// Starts dimensioning a sketch curve: its present size to edit.
    pub(super) fn dimension(&mut self, hit: CurveHit) {
        self.values.dim_value = match hit.shape {
            Shape::Line { length } => fmt_mm(length),
            Shape::Circle { diameter } if self.values.dim_radius => fmt_mm(diameter / 2.0),
            Shape::Circle { diameter } => fmt_mm(diameter),
            Shape::Arc { radius } => fmt_mm(radius),
        };
        self.set_mode(Mode::Op(Op::Dimension(hit)));
    }

    /// In the view, after it is drawn: what the face pick or the operation in progress picks
    /// with a tap, what it would pick under the pointer, and what it has picked.
    pub(super) fn op_view(&mut self, ctx: &egui::Context, painter: &egui::Painter) {
        let hover = ctx.input(|i| i.pointer.hover_pos()).filter(|_| self.view.hovered);
        let tap = self.view.clicked_at;
        let view = &self.view;
        let faint = |k: f32| style::pal().accent.gamma_multiply(k);
        // a construction point near the pointer (within 10 points)
        let points = if matches!(self.mode, Mode::Op(Op::Measure { .. })) { cad_engine::view::construction_points(&self.session) } else { Vec::new() };
        let point_at = |p: egui::Pos2| {
            points.iter().filter_map(|(_, name, at)| Some((view.project(*at)?.distance(p), name, *at))).filter(|(d, ..)| *d < 10.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, name, at)| MeasurePick::Point { name: name.clone(), at })
        };
        match &mut self.mode {
            Mode::PickFace(mode) => {
                let mode = *mode;
                if let Some(face) = hover.and_then(|p| view.face_at(p)) {
                    view.draw_face(painter, &face, faint(0.35));
                }
                let Some(face) = tap.and_then(|p| view.face_at(p)) else { return };
                match mode {
                    FaceMode::Sketch => {
                        self.end_mode();
                        self.sketch_on_face(&face);
                    }
                    FaceMode::Pull => self.set_mode(Mode::Op(Op::Pull(face))),
                    FaceMode::Dxf => {
                        if self.view.face_is_planar(&face) {
                            self.end_mode();
                            self.face_dxf(&face);
                        } else {
                            self.status = (t!("Für DXF bitte eine flache Fläche antippen", "Please tap a flat face for DXF").into(), true);
                        }
                    }
                }
            }
            Mode::Op(Op::Pull(face)) => view.draw_face(painter, face, faint(0.55)),
            Mode::Op(Op::Mirror(_) | Op::Pattern(_)) => {
                if let Some(at) = tap
                    && let Some((name, c)) = self.body_at(at)
                    && let Mode::Op(Op::Mirror(bodies) | Op::Pattern(bodies)) = &mut self.mode
                {
                    // a body picked makes the tool act on bodies, not on the feature opened
                    self.selected_feature = None;
                    toggle(bodies, (name.clone(), [c.x, c.y, c.z]), |a, b| a.0 == b.0);
                    if matches!(&self.mode, Mode::Op(Op::Pattern(b)) if b.len() == 1) {
                        self.pattern_spacing_for(&name);
                    }
                }
                if let Mode::Op(Op::Mirror(bodies) | Op::Pattern(bodies)) = &self.mode {
                    for (name, c) in bodies {
                        let Some(at) = self.view.project(cad_record::Vec3::new(c[0], c[1], c[2])) else { continue };
                        painter.circle_filled(at, 4.0, style::pal().accent);
                        crate::direct::label(painter, at + egui::vec2(0.0, -18.0), &feature_name(name), true);
                    }
                }
            }
            Mode::Op(Op::Shell(faces)) => {
                if let Some(face) = hover.and_then(|p| view.face_at(p)) {
                    view.draw_face(painter, &face, faint(0.3));
                }
                if let Some(face) = tap.and_then(|p| view.face_at(p)) {
                    toggle(faces, face, |a, b| a.mesh == b.mesh && a.face == b.face);
                }
                for f in faces.iter() {
                    view.draw_face(painter, f, faint(0.55));
                }
            }
            Mode::Op(Op::Measure { picks, result }) => {
                let pick = |p: egui::Pos2| point_at(p).or_else(|| view.edge_at(p).map(|e| MeasurePick::Edge(e, None))).or_else(|| view.face_at(p).map(|f| MeasurePick::Face(f, None)));
                let ring = |at: cad_record::Vec3, k: f32| {
                    if let Some(at) = view.project(at) {
                        painter.circle_stroke(at, 7.0, egui::Stroke::new(2.0, faint(k)));
                    }
                };
                match hover.and_then(pick) {
                    Some(MeasurePick::Edge(e, _)) => view.draw_edges(painter, [e.line], faint(0.45), 5.0),
                    Some(MeasurePick::Face(f, _)) => view.draw_face(painter, &f, faint(0.3)),
                    Some(MeasurePick::Point { at, .. }) => ring(at, 0.45),
                    None => {}
                }
                for m in picks.iter() {
                    match m {
                        MeasurePick::Edge(e, _) => view.draw_edges(painter, [e.line], style::pal().accent, 4.0),
                        MeasurePick::Face(f, _) => view.draw_face(painter, f, faint(0.55)),
                        MeasurePick::Point { at, .. } => ring(*at, 1.0),
                    }
                }
                if let Some(m) = tap.and_then(pick) {
                    if picks.len() >= 2 {
                        picks.clear();
                    }
                    picks.push(m);
                    let mut picks = picks.clone();
                    result.clear();
                    // the body is the one seen now: after turning the view another may be in front
                    if let (Some(at), Some(MeasurePick::Edge(_, body) | MeasurePick::Face(_, body))) = (tap, picks.last_mut()) {
                        *body = self.body_name_at(at);
                    }
                    let measured = self.measure(&picks);
                    if let Mode::Op(Op::Measure { picks: kept, result }) = &mut self.mode {
                        (*kept, *result) = (picks, measured);
                    }
                }
            }
            Mode::Op(Op::Fillet(edges) | Op::Chamfer(edges)) => {
                if let Some(edge) = tap.and_then(|p| view.edge_at(p)) {
                    toggle(edges, edge, |a, b| a.line == b.line);
                }
                if let Some(edge) = hover.and_then(|p| view.edge_at(p)) {
                    view.draw_edges(painter, [edge.line], faint(0.45), 5.0);
                }
                // while the preview is on screen the picked edges stay faint, so the rounding shows;
                // the edges taken along with them lighter than the picked ones
                let (color, width) = if self.live.showing() { (faint(0.35), 1.5) } else { (style::pal().accent, 4.0) };
                if self.values.edge_chain && !self.live.showing() {
                    view.draw_edges(painter, chained(view, edges), faint(0.5), 3.0);
                }
                view.draw_edges(painter, edges.iter().map(|e| e.line), color, width);
            }
            _ => {}
        }
    }

    /// Bottom centre: the bar of the operation in progress (its picks, value and Apply).
    pub(super) fn op_bar(&mut self, ctx: &egui::Context) {
        let Some(op) = self.op().cloned() else { return };
        let mut finish = false;
        let mut apply = false;
        let (_, pressed) = style::tool_bar(ctx, "opbar", |ui, buttons| {
            if let Op::Measure { picks, result } = &op {
                match (picks.len(), result.is_empty()) {
                    (0, _) => {
                        ui.label(egui::RichText::new(t!("Kante oder Fläche antippen, für einen Abstand eine zweite", "Tap an edge or face, a second one for a distance")).strong());
                    }
                    (_, true) => {
                        ui.label("…");
                    }
                    _ => {
                        for (i, part) in result.iter().enumerate() {
                            if i > 0 {
                                ui.separator();
                            }
                            ui.label(egui::RichText::new(part).strong());
                        }
                    }
                }
                // pinned, the result stays on screen after the tool closes
                if !result.is_empty() && Self::icon_button(ui, Icon::Pin, false, true, t!("Messung anheften: bleibt sichtbar", "Pin the measurement: it stays visible")) {
                    self.pinned.push(result.join(" · "));
                }
                buttons.cancel(t!("Fertig", "Done"));
                finish = std::mem::take(&mut self.empty_tap);
                return;
            }
            self.op_inputs(ui, &op);
            // rounded or bevelled: one switch, the edges stay picked; and how much is picked (total length)
            if let Op::Fillet(e) | Op::Chamfer(e) = &op {
                let along = if self.values.edge_chain { chained(&self.view, e) } else { Vec::new() };
                let total: f64 = e.iter().map(|x| x.line).chain(along.iter().copied()).map(|l| self.view.edge_length(l)).sum();
                if !e.is_empty() {
                    let mut count = plural(e.len(), t!("Kante", "edge"), t!("Kanten", "edges"));
                    if !along.is_empty() {
                        count += &tf!(" (+{} angrenzende)", " (+{} running on)", along.len());
                    }
                    ui.label(egui::RichText::new(format!("{count} · {}", fmt_mm(total))).size(11.0).color(style::pal().text_dim));
                }
                ui.checkbox(&mut self.values.edge_chain, t!("Angrenzende mitnehmen", "Take edges running on"))
                    .on_hover_text(t!("Kanten, die ohne Knick weiterlaufen, mit abrunden (z. B. rund um eine Box mit runden Ecken)", "Round the edges running on without a kink as well (e.g. all round a box with rounded corners)"));
                let round = matches!(op, Op::Fillet(_));
                if ui.button(if round { t!("Als Abschrägung", "As chamfer") } else { t!("Als Abrundung", "As fillet") }).clicked() {
                    self.mode = Mode::Op(if round { Op::Chamfer(e.clone()) } else { Op::Fillet(e.clone()) });
                }
            }
            let ready = match &op {
                Op::Fillet(e) | Op::Chamfer(e) => !e.is_empty(),
                Op::Pattern(_) | Op::Mirror(_) => self.copy_command(&op).is_some(),
                _ => true,
            };
            // Enter applies (the value field gives up the keyboard to Enter)
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && ready;
            if matches!(op, Op::Fillet(_) | Op::Chamfer(_) | Op::Extrude | Op::Revolve | Op::Mirror(_) | Op::Pattern(_)) {
                self.live_preview_label(ui);
            }
            buttons.main(t!("Fertig", "Done"), ready);
            buttons.cancel(t!("Abbrechen", "Cancel"));
            apply = enter;
            // a tap on empty space: Fertig when there is something to do, else just close
            if std::mem::take(&mut self.empty_tap) {
                apply |= ready;
                finish |= !ready;
            }
        });
        apply |= pressed.main;
        finish |= pressed.cancel;
        // done when it worked; when not (or while a computation still runs), the picks stay
        let done = apply && self.apply_op(&op);
        if done {
            // where "worked" so far means a computation was started: the tool comes back with
            // its picks, should that fail
            self.job_from_tool(&op);
        }
        if done || finish {
            self.end_mode();
        }
    }

    /// Bottom left: the measurements pinned, each with ✕ to let it go.
    pub(super) fn pinned_card(&mut self, ctx: &egui::Context) {
        if self.pinned.is_empty() {
            return;
        }
        let mut drop = None;
        egui::Area::new(egui::Id::unique("pinned")).anchor(egui::Align2::LEFT_BOTTOM, [style::rails(ctx).0 + 12.0, -96.0]).show(ctx, |ui| {
            style::card().show(ui, |ui| {
                for (i, m) in self.pinned.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(m).size(12.0));
                        if ui.small_button("×").clicked() {
                            drop = Some(i);
                        }
                    });
                }
            });
        });
        if let Some(i) = drop {
            self.pinned.remove(i);
        }
    }

    /// The bar's choices and value field for `op`.
    fn op_inputs(&mut self, ui: &mut egui::Ui, op: &Op) {
        use style::dim;
        let target = match op {
            Op::Mirror(b) | Op::Pattern(b) => match self.op_target(b) {
                Some((_, names)) => names.iter().map(|n| feature_name(n)).collect::<Vec<_>>().join(", "),
                None => t!("Körper antippen", "Tap bodies").to_string(),
            },
            _ => String::new(),
        };
        let labels = |c: &[Choice]| c.iter().map(|(_, shown)| shown.clone()).collect::<Vec<_>>();
        let (axes, planes) = (labels(&self.revolve_axes()), labels(&self.mirror_planes()));
        let dirs: Vec<String> = self.pattern_dirs().into_iter().map(|((_, shown), _)| shown).collect();
        let v = &mut self.values;
        let (label, value) = match op {
            Op::Extrude => {
                combo(ui, "operation", &mut v.operation, &OPERATIONS.map(|o| o.1.get()));
                ui.checkbox(&mut v.flip, t!("Umkehren", "Flip"));
                ui.checkbox(&mut v.through_all, t!("Durch alles", "Through all"));
                ui.separator();
                (t!("Höhe", "Height"), &mut v.extrude_distance)
            }
            Op::Revolve => {
                combo(ui, "axis", &mut v.revolve_axis, &refs(&axes));
                combo(ui, "operation", &mut v.operation, &OPERATIONS.map(|o| o.1.get()));
                (t!("Winkel °", "Angle °"), &mut v.revolve_angle)
            }
            Op::Fillet(edges) | Op::Chamfer(edges) => {
                let n = edges.len();
                let text = if n == 0 { t!("Kanten antippen", "Tap edges").to_string() } else { plural(n, t!("Kante gewählt", "edge picked"), t!("Kanten gewählt", "edges picked")) };
                ui.label(egui::RichText::new(text).strong().color(if n == 0 { style::pal().text_dim } else { style::pal().accent }));
                ui.separator();
                if matches!(op, Op::Fillet(_)) { ("Radius", &mut v.fillet_radius) } else { (t!("Abstand", "Distance"), &mut v.chamfer_distance) }
            }
            Op::Shell(faces) => {
                let n = faces.len();
                let text = if n == 0 { t!("Flächen antippen (optional)", "Tap faces (optional)").to_string() } else { plural(n, t!("Fläche zum Öffnen", "face to open"), t!("Flächen zum Öffnen", "faces to open")) };
                ui.label(egui::RichText::new(text).strong().color(if n == 0 { style::pal().text_dim } else { style::pal().accent }));
                ui.separator();
                (t!("Wandstärke", "Wall thickness"), &mut v.shell_thickness)
            }
            Op::Pull(_) => (t!("Abstand (− = hineindrücken)", "Distance (− = push in)"), &mut v.pull_distance),
            Op::Dimension(hit) => {
                // a circle: as diameter or radius, the value typed so far converted
                if matches!(hit.shape, Shape::Circle { .. }) {
                    let mut k = usize::from(v.dim_radius);
                    if super::windows::pills(ui, &mut k, &["Ø", "R"]) {
                        let r = k == 1;
                        if let Some(x) = parse_mm(&v.dim_value) {
                            v.dim_value = fmt_mm(if r { x / 2.0 } else { x * 2.0 });
                        }
                        v.dim_radius = r;
                    }
                }
                (
                    match hit.shape {
                        Shape::Circle { .. } if v.dim_radius => "Radius",
                        Shape::Circle { .. } => t!("Durchmesser", "Diameter"),
                        Shape::Arc { .. } => "Radius",
                        Shape::Line { .. } => t!("Länge", "Length"),
                    },
                    &mut v.dim_value,
                )
            }
            Op::Mirror(_) => {
                ui.label(egui::RichText::new(target).strong().color(style::pal().accent));
                ui.separator();
                dim(ui, t!("Spiegelebene", "Mirror plane"));
                combo(ui, "plane", &mut v.mirror_plane, &refs(&planes));
                ui.checkbox(&mut v.mirror_join, t!("Mit Original verbinden", "Join with the original"));
                return;
            }
            Op::Pattern(_) => {
                ui.label(egui::RichText::new(target).strong().color(style::pal().accent));
                ui.separator();
                let mut kind = usize::from(v.pattern_circular);
                combo(ui, "pkind", &mut kind, &[t!("In Reihe", "In a row"), t!("Im Kreis", "In a circle")]);
                v.pattern_circular = kind == 1;
                dim(ui, if v.pattern_circular { t!("Achse", "Axis") } else { t!("Richtung", "Direction") });
                combo(ui, "pdir", &mut v.pattern_dir, &refs(&dirs));
                dim(ui, t!("Anzahl", "Count"));
                super::keypad::number(ui, egui::TextEdit::singleline(&mut v.pattern_count).desired_width(40.0));
                if v.pattern_circular { (t!("Winkel °", "Angle °"), &mut v.pattern_angle) } else { (t!("Abstand", "Distance"), &mut v.pattern_spacing) }
            }
            Op::Measure { .. } => return,
        };
        dim(ui, label);
        let edit = super::keypad::number(ui, egui::TextEdit::singleline(value).desired_width(90.0));
        // the value takes the keyboard while no other field of the bar has it
        if !edit.has_focus() && !edit.lost_focus() && ui.memory(|m| m.focused().is_none()) {
            edit.request_focus();
        }
    }

    /// Runs `op` with the values typed: whether it worked.
    fn apply_op(&mut self, op: &Op) -> bool {
        // a computation is still running: the tool and its picks stay as they are (run_heavy
        // would only turn it away, and the bar would close as if it had worked)
        if self.job.is_some() {
            self.status = (t!("Einen Moment, es wird noch gerechnet", "One moment, still computing").into(), true);
            return false;
        }
        let v = &self.values;
        match op {
            Op::Extrude => {
                let p = v.extrude_params();
                {
                    self.run_heavy("solid.extrude", p, t!("Extrudiert", "Extruded"), |_| {});
                    true
                }
            }
            Op::Revolve => {
                let p = self.revolve_params();
                self.run("solid.revolve", p, t!("Gedreht", "Revolved"))
            }
            // the preview found it does not fit (and how large it may be): said, nothing run.
            // only when the error is about the values as they are now — not one left over from
            // before the radius was just changed (the field is read after the preview is worked
            // out, so for a frame the error can still be the old one)
            Op::Fillet(_) | Op::Chamfer(_) if self.live.error.is_some() && self.error_is_current() => {
                let why = super::live_preview::short_error(self.live.error.as_deref().unwrap_or_default());
                self.status = (tf!("Nicht möglich: {}", "Not possible: {}", why), true);
                false
            }
            Op::Fillet(edges) => {
                let n = edges.len();
                let p = json!({ "edges": points(edges), "radius": v.fillet_radius.clone(), "tangent_chain": v.edge_chain });
                {
                    self.run_heavy("solid.fillet", p, &plural(n, t!("Kante abgerundet", "edge rounded"), t!("Kanten abgerundet", "edges rounded")), |_| {});
                    true
                }
            }
            Op::Chamfer(edges) => {
                let n = edges.len();
                let p = json!({ "edges": points(edges), "distance": with_unit(&v.chamfer_distance), "tangent_chain": v.edge_chain });
                {
                    self.run_heavy("solid.chamfer", p, &plural(n, t!("Kante gefast", "edge chamfered"), t!("Kanten gefast", "edges chamfered")), |_| {});
                    true
                }
            }
            Op::Shell(faces) => {
                self.run_heavy("solid.shell", shell_params(faces, &v.shell_thickness), t!("Ausgehöhlt", "Shelled"), |_| {});
                true
            }
            Op::Pull(face) => match parse_mm(&v.pull_distance.replace('−', "-")).filter(|d| d.abs() > 1e-9) {
                Some(d) => self.pull_face(face, d),
                None => {
                    self.status = (t!("Bitte einen gültigen Abstand eingeben", "Please enter a valid distance").into(), true);
                    false
                }
            },
            Op::Dimension(hit) => {
                let kind = match hit.shape {
                    Shape::Circle { .. } => "diameter",
                    Shape::Arc { .. } => "radius",
                    Shape::Line { .. } => "length",
                };
                // a radius typed for a circle is set as twice that diameter
                let value = match (&hit.shape, parse_mm(&v.dim_value)) {
                    (Shape::Circle { .. }, Some(r)) if v.dim_radius => fmt_mm(2.0 * r),
                    _ => v.dim_value.clone(),
                };
                self.set_size(&hit.id, kind, &value)
            }
            Op::Mirror(_) => {
                let Some((cmd, p)) = self.copy_command(op) else { return false };
                self.run(cmd, p, t!("Gespiegelt", "Mirrored"))
            }
            Op::Pattern(_) => {
                let Some((cmd, p)) = self.copy_command(op) else { return false };
                let count = p["count"].as_u64().or_else(|| p["count1"].as_u64()).unwrap_or(2);
                self.run(cmd, p, &tf!("Muster mit {count} Elementen", "Pattern of {count} items"))
            }
            Op::Measure { .. } => true,
        }
    }
}

impl FormPlyApp {
    /// Pulls `face` out by `d` mm (pushes it in when negative): the far end of an extrusion or
    /// a cylinder changes its height, so what was built on it later (a thread, a rounding)
    /// follows; any other face grows or loses a slab of its own outline.
    pub(super) fn pull_face(&mut self, face: &FacePick, d: f64) -> bool {
        let ok = if d < 0.0 { t!("Fläche hineingedrückt", "Face pushed in") } else { t!("Fläche herausgezogen", "Face pulled out") };
        if let Some(end) = feature_end(&mut self.session, face)
            && end.height + d > 1e-6
        {
            let p = json!({ "feature": end.feature, "set": { end.key: format!("{} mm", end.height + d) } });
            self.run_heavy("timeline.edit", p, ok, |_| {});
            return true;
        }
        let mut p = json!({ "face": face.point, "distance": format!("{} mm", d.abs()), "operation": if d < 0.0 { "cut" } else { "join" } });
        if d < 0.0 {
            p["direction"] = json!("negative");
        }
        self.run_heavy("solid.extrude", p, ok, |_| {});
        true
    }
}

/// The feature whose far end a face is, with the field holding its height.
#[derive(Debug, PartialEq)]
pub(super) struct FeatureEnd {
    pub feature: String,
    pub key: &'static str,
    pub height: f64,
}

/// When `face` is the far end of an extrusion of a plain height or of a cylinder (the kernel
/// names it "F<id>:top"): that feature, the field of its height, and the height in mm.
pub(super) fn feature_end(session: &mut Session, face: &FacePick) -> Option<FeatureEnd> {
    let n = face.normal;
    let from = [0, 1, 2].map(|i| face.point[i] + n[i] * 0.5);
    let hit = session.execute("view.pick", &json!({ "rays": [{ "origin": from, "dir": [-n[0], -n[1], -n[2]] }] })).ok()?;
    let hit = &hit["hits"][0];
    let (body, index) = (hit["body"].as_str()?.to_string(), hit["face"].as_u64()?);
    let faces = session.execute("model.faces", &json!({ "body": body })).ok()?;
    let name = faces["faces"].as_array()?.iter().find(|f| f["index"].as_u64() == Some(index))?["name"].as_str()?.to_string();
    let id: u64 = name.strip_prefix('F')?.strip_suffix(":top")?.parse().ok()?;
    let feature = session.design().features.iter().find(|f| f.id == id)?.name.clone();
    let def = session.execute("timeline.inspect", &json!({ "feature": feature })).ok()?;
    let d = &def["definition"];
    // a pocket's floor is its "top" too, but pulled out it would make the pocket deeper
    if matches!(d["operation"].as_str(), Some("cut" | "intersect")) {
        return None;
    }
    let (key, height) = match def["type"].as_str()? {
        "extrude" if d["extent"]["convention"].as_str() == Some("total_distance") => ("extent.distance", d["extent"]["distance"].as_str()?),
        "cylinder" => ("height", d["height"].as_str()?),
        _ => return None,
    };
    Some(FeatureEnd { feature, key, height: parse_mm(height)? })
}

/// `v` with `places` decimals, with the decimal comma in German.
pub(super) fn decimal(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    if crate::i18n::english() { s } else { s.replace('.', ",") }
}

/// The points the kernel finds picked edges by.
fn points(edges: &[EdgePick]) -> Vec<[f64; 3]> {
    edges.iter().map(|e| e.point).collect()
}

/// What Gehäuse runs (also for its preview): the faces left open, found by their points.
fn shell_params(faces: &[FacePick], thickness: &str) -> Value {
    json!({ "faces": faces.iter().map(|f| f.point).collect::<Vec<_>>(), "thickness": with_unit(thickness) })
}

/// The drawn edges the kernel takes along with the picked ones (their tangent chains), each once
/// and none of the picked.
fn chained(view: &crate::viewport::View, picked: &[EdgePick]) -> Vec<usize> {
    let mut along: Vec<usize> = Vec::new();
    for e in picked {
        for l in view.tangent_chain(e.line) {
            if !along.contains(&l) && !picked.iter().any(|p| p.line == l) {
                along.push(l);
            }
        }
    }
    along
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Shortening the bolt by its end face changes the cylinder's height (and the thread follows),
    /// rather than cutting a slab off through the thread's faces (slow, and it broke the shaft).
    #[test]
    fn the_bolts_end_face_shortens_its_cylinder() {
        let bolt = super::super::templates::TEMPLATES.iter().find(|t| t.name.de == "Schraube und Mutter").unwrap();
        let mut s = Session::default();
        s.run_script(&(bolt.script)()).unwrap();
        let face = FacePick { point: [0.0, 0.0, 35.5], normal: [0.0, 0.0, 1.0], mesh: 0, face: 0 };
        let end = feature_end(&mut s, &face).unwrap();
        assert_eq!(end, FeatureEnd { feature: "Cylinder1".into(), key: "height", height: 30.0 });
        let start = std::time::Instant::now();
        s.execute("timeline.edit", &json!({ "feature": end.feature, "set": { end.key: "20 mm" } })).unwrap();
        assert!(start.elapsed().as_secs() < 20, "took {:?}", start.elapsed());
        let thread = s.execute("timeline.inspect", &json!({ "feature": "Thread1" })).unwrap();
        assert!(thread["error"].is_null(), "{}", thread["error"]);
        let m = s.execute("inspect.measure", &json!({})).unwrap();
        let top = m["bodies"].as_array().unwrap().iter().filter_map(|b| b["bbox"]["max"][2].as_f64()).fold(f64::MIN, f64::max);
        assert!((top - 25.5).abs() < 0.01, "top at {top}");
    }
}

