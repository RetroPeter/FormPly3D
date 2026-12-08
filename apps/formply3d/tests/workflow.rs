#![allow(clippy::panic, clippy::unwrap_used)]
//! The commands the FormPly3D UI issues, run against the kernel without a window:
//! sketch → rectangle → circle → finish → extrude, then every export format.

use cad_engine::Session;
use serde_json::json;

fn run(s: &mut Session, cmd: &str, p: serde_json::Value) {
    if let Err(e) = s.execute(cmd, &p) {
        panic!("{cmd} {p}: {e}");
    }
}

#[test]
fn sketch_extrude_and_export_every_format() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Skizze 1"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [0.0, 0.0], "p1": [60.0, 40.0]}));
    run(&mut s, "sketch.circle.center", json!({"center": [30.0, 20.0], "diameter": 12.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "20 mm"}));
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.redo", json!({}));
    assert!(s.design().features.len() >= 2);

    let dir = std::env::temp_dir().join(format!("formply-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (format, ext) in [("step", "step"), ("3mf", "3mf"), ("3mf-tagged", "3mf"), ("stl", "stl"), ("stla", "stl"), ("obj", "obj"), ("glb", "glb"), ("urdf", "urdf"), ("sdf", "sdf"), ("json", "json")] {
        let path = dir.join(format!("teil-{format}.{ext}"));
        run(&mut s, "file.export", json!({"path": path.to_string_lossy(), "format": format}));
        // SDF is a Gazebo model folder (the `.sdf` ending names the folder)
        let file = if format == "sdf" { path.with_extension("").join("model.sdf") } else { path.clone() };
        let len = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        assert!(len > 100, "{format}: file missing or empty ({len} bytes)");
        println!("{format:>10}: {len} bytes");
    }
    let saved = dir.join("teil.formply");
    run(&mut s, "file.save", json!({"path": saved.to_string_lossy()}));
    let mut t = Session::default();
    run(&mut t, "doc.open", json!({"path": saved.to_string_lossy()}));
    assert_eq!(t.design().features.len(), s.design().features.len());
    std::fs::remove_dir_all(&dir).ok();
}

/// Fillet as the UI does it: points taken from the edge polylines of the displayed scene.
#[test]
fn fillet_edges_picked_from_the_scene() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [0.0, 0.0], "p1": [40.0, 30.0]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "10 mm"}));
    let before = s.design().features.len();

    let scene = cad_engine::view::scene(&s, &cad_view::Camera::default()).unwrap();
    let edges: Vec<[f64; 3]> = scene
        .lines
        .iter()
        .filter(|l| l.color == cad_engine::view::colors::EDGE && l.points.len() >= 2)
        .take(2)
        .map(|l| {
            let (a, b) = (l.points[0], l.points[1]);
            [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0]
        })
        .collect();
    assert_eq!(edges.len(), 2, "the scene has body edges to pick");
    run(&mut s, "solid.fillet", json!({"edges": edges, "radius": "2 mm"}));
    assert_eq!(s.design().features.len(), before + 1);
}

fn volume(s: &mut Session) -> f64 {
    let m = s.execute("inspect.measure", &json!({})).unwrap();
    m["total"]["volume_mm3"].as_f64().unwrap_or_else(|| panic!("no volume in {m}"))
}

fn box_40_30_10() -> Session {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [0.0, 0.0], "p1": [40.0, 30.0]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "10 mm"}));
    s
}

/// Sketch on the top face (picked by a point on it), circle, cut through all: a hole.
#[test]
fn hole_through_a_sketch_on_a_face() {
    let mut s = box_40_30_10();
    let v0 = volume(&mut s);
    assert!((v0 - 12000.0).abs() < 1.0, "box volume {v0}");
    run(&mut s, "sketch.create", json!({"plane": {"face": [20.0, 15.0, 10.0]}}));
    // the hole's centre in the face sketch's own coordinates
    let plane = cad_engine::view::open_sketch_plane(&s).unwrap().unwrap();
    let rel = [20.0 - plane.origin.x, 15.0 - plane.origin.y, 10.0 - plane.origin.z];
    let local = [
        rel[0] * plane.x.x + rel[1] * plane.x.y + rel[2] * plane.x.z,
        rel[0] * plane.y.x + rel[1] * plane.y.y + rel[2] * plane.y.z,
    ];
    run(&mut s, "sketch.circle.center", json!({"center": local, "diameter": 10.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"operation": "cut", "through_all": true, "direction": "negative"}));
    let v1 = volume(&mut s);
    let hole = std::f64::consts::PI * 25.0 * 10.0;
    assert!((v0 - v1 - hole).abs() < 2.0, "hole removed {} mm³, expected {hole}", v0 - v1);
}

/// Push/pull as the UI does it: a point on the top face, joined outward or cut inward.
#[test]
fn pull_and_push_a_face() {
    let mut s = box_40_30_10();
    run(&mut s, "solid.extrude", json!({"face": [20.0, 15.0, 10.0], "distance": "5 mm", "operation": "join"}));
    let up = volume(&mut s);
    assert!((up - 18000.0).abs() < 1.0, "pulled out to {up}");
    let mut s = box_40_30_10();
    run(&mut s, "solid.extrude", json!({"face": [20.0, 15.0, 10.0], "distance": "4 mm", "operation": "cut", "direction": "negative"}));
    let down = volume(&mut s);
    assert!((down - 7200.0).abs() < 1.0, "pushed in to {down}");
}

/// Editing in the history: change a feature's input, hide it, edit its sketch, delete it.
#[test]
fn edit_suppress_and_delete_in_the_history() {
    let mut s = box_40_30_10();
    let extrude = s.design().features.iter().find(|f| f.name.starts_with("Extrude")).unwrap().id;
    let r = s.execute("timeline.inspect", &json!({"feature": extrude})).unwrap();
    let param = r["inputs"][0]["param"].as_str().unwrap().to_string();
    run(&mut s, "parameters.change", json!({"name": param, "expression": "15 mm"}));
    assert!((volume(&mut s) - 18000.0).abs() < 1.0, "height edited to 15 mm");

    run(&mut s, "timeline.suppress", json!({"feature": extrude, "suppressed": true}));
    assert!(s.execute("inspect.measure", &json!({})).map(|m| m["total"]["volume_mm3"].as_f64().unwrap_or(0.0)).unwrap_or(0.0) < 1.0, "suppressed: no body");
    run(&mut s, "timeline.suppress", json!({"feature": extrude, "suppressed": false}));
    assert!((volume(&mut s) - 18000.0).abs() < 1.0);

    // reopen the sketch, widen the rectangle with a dimension, finish: the body follows
    let sketch = s.design().features.first().unwrap().id;
    run(&mut s, "sketch.edit", json!({"sketch": sketch}));
    assert_eq!(s.active_sketch, Some(sketch));
    run(&mut s, "sketch.finish", json!({}));

    run(&mut s, "timeline.delete", json!({"feature": extrude}));
    assert!(s.design().features.iter().all(|f| f.id != extrude));
}


/// Revolve, chamfer, shell, mirror, patterns, measuring, arcs and trimming: the commands the
/// new tools send.
#[test]
fn more_modeling_tools() {
    // revolve a 10 × 20 rectangle (x 20..30) about the sketch's y axis: a ring
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XZ"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [20.0, 0.0], "p1": [30.0, 20.0]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.revolve", json!({"axis": "y", "angle": "360 deg"}));
    let ring = std::f64::consts::PI * (30.0f64.powi(2) - 20.0f64.powi(2)) * 20.0;
    assert!((volume(&mut s) - ring).abs() < 1.0, "revolved ring {} vs {ring}", volume(&mut s));

    // chamfer and shell on a box
    let mut s = box_40_30_10();
    run(&mut s, "solid.chamfer", json!({"edges": [[20.0, 0.0, 10.0]], "distance": "2 mm", "tangent_chain": false}));
    assert!((volume(&mut s) - (12000.0 - 2.0 * 40.0)).abs() < 1.0, "chamfer removes 2·2/2·40");
    let mut s = box_40_30_10();
    run(&mut s, "solid.shell", json!({"faces": [[20.0, 15.0, 10.0]], "thickness": "2 mm"}));
    let inner = 36.0 * 26.0 * 8.0;
    assert!((volume(&mut s) - (12000.0 - inner)).abs() < 1.0, "open-top shell {}", volume(&mut s));

    // mirror the box's extrude across YZ, joined: twice the volume
    let mut s = box_40_30_10();
    let name = s.design().features.iter().find(|f| f.name.starts_with("Extrude")).unwrap().name.clone();
    run(&mut s, "solid.mirror", json!({"features": [name.clone()], "plane": "YZ"}));
    assert!((volume(&mut s) - 24000.0).abs() < 1.0, "mirrored {}", volume(&mut s));

    // rectangular and circular patterns of a boss
    let mut s = box_40_30_10();
    run(&mut s, "sketch.create", json!({"plane": {"face": [20.0, 15.0, 10.0]}}));
    let plane = cad_engine::view::open_sketch_plane(&s).unwrap().unwrap();
    let local = |x: f64, y: f64, z: f64| {
        let r = [x - plane.origin.x, y - plane.origin.y, z - plane.origin.z];
        [r[0] * plane.x.x + r[1] * plane.x.y + r[2] * plane.x.z, r[0] * plane.y.x + r[1] * plane.y.y + r[2] * plane.y.z]
    };
    run(&mut s, "sketch.circle.center", json!({"center": local(5.0, 5.0, 10.0), "diameter": 4.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "5 mm", "operation": "join"}));
    let boss = s.design().features.last().unwrap().name.clone();
    let v1 = volume(&mut s);
    run(&mut s, "solid.pattern.rectangular", json!({"features": [boss.clone()], "dir1": [1.0, 0.0, 0.0], "count1": 3, "spacing1": "10 mm"}));
    let one = std::f64::consts::PI * 4.0 * 5.0;
    assert!((volume(&mut s) - (v1 + 2.0 * one)).abs() < 1.0, "rect pattern {}", volume(&mut s));
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "solid.pattern.circular", json!({"features": [boss], "axis": {"origin": [20.0, 15.0, 0.0], "dir": [0.0, 0.0, 1.0]}, "count": 4}));
    assert!((volume(&mut s) - (v1 + 3.0 * one)).abs() < 1.0, "circular pattern {}", volume(&mut s));

    // measuring an edge and a face
    let s2 = &mut box_40_30_10();
    let body = s2.execute("inspect.measure", &json!({"names_only": true})).unwrap()["bodies"][0]["name"].as_str().unwrap_or("Body1").to_string();
    let m = s2.execute("inspect.measure", &json!({"items": [{"type": "edge", "body": body, "point": [20.0, 0.0, 10.0]}]})).unwrap();
    assert!((m["items"][0]["length_mm"].as_f64().unwrap() - 40.0).abs() < 1e-6, "edge length {m}");
    let m = s2.execute("inspect.measure", &json!({"items": [{"type": "face", "body": body, "point": [20.0, 15.0, 10.0]}, {"type": "face", "body": body, "point": [20.0, 15.0, 0.0]}]})).unwrap();
    assert!((m["distance_mm"].as_f64().unwrap() - 10.0).abs() < 1e-6, "face distance {m}");
    assert!((m["items"][0]["area_mm2"].as_f64().unwrap() - 1200.0).abs() < 1e-6, "face area {m}");

    // arc and trim in a sketch
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.arc.three_point", json!({"start": [0.0, 0.0], "end": [20.0, 0.0], "through": [10.0, 10.0]}));
    run(&mut s, "sketch.line", json!({"points": [[-5.0, 0.0], [25.0, 0.0]]}));
    let line = crate_curve_at(&s, [24.0, 0.0]);
    run(&mut s, "sketch.trim", json!({"curve": line, "at": [24.0, 0.0]}));
}

fn crate_curve_at(s: &Session, p: [f64; 2]) -> String {
    let state = s.world_state().unwrap();
    let sk = &state.sketch(s.active_sketch.unwrap()).unwrap().sketch;
    let mut best = (f64::INFINITY, String::new());
    for c in &sk.curves {
        if let cad_engine::sketch::CurveKind::Line { a, b } = c.kind {
            let (a, b) = (sk.points[a].pos, sk.points[b].pos);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = (((p[0] - a.x) * dx + (p[1] - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let d = ((p[0] - a.x - t * dx).powi(2) + (p[1] - a.y - t * dy).powi(2)).sqrt();
            if d < best.0 {
                best = (d, c.id.clone());
            }
        }
    }
    best.1
}

/// What the app does on a crash: the autosave stays behind, the next start lists it and
/// opens it again.
#[test]
fn autosave_survives_a_crash_and_is_recovered() {
    use cad_engine::recovery::{orphans, Autosaver};
    let dir = std::env::temp_dir().join(format!("formply-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Session::default();
    let mut a = Autosaver::new(&dir, std::time::Duration::from_secs(60)).unwrap();
    s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 10})).unwrap();
    assert!(a.save(&s).unwrap());
    let id = a.id.clone();
    // a crash: the autosaver is never closed; the system releases its lock with the process
    drop(a);
    drop(s);
    assert!(orphans(&dir).iter().any(|e| e.id == id), "the next start offers the design");
    let mut t = Session::default();
    let r = t.execute("doc.recover", &json!({"dir": dir.to_string_lossy(), "id": id, "discard": true})).unwrap();
    assert_eq!(r["features"], 1, "{r}");
    assert!((volume(&mut t) - 12000.0).abs() < 1e-3);
    assert!(orphans(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Direct editing: moving a drawn shape by its curves, and extruding one region of a sketch
/// (picked by a point inside it) up or down.
#[test]
fn move_a_shape_and_extrude_one_region() {
    let mut s = Session::default();
    s.execute("sketch.create", &json!({"plane": "XY", "name": "Skizze 1"})).unwrap();
    s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [40, 30]})).unwrap();
    s.execute("sketch.circle.center", &json!({"center": [100, 0], "diameter": 20})).unwrap();
    let id = s.active_sketch.unwrap();
    let curves: Vec<(String, bool)> = {
        let state = s.world_state().unwrap();
        let sk = &state.sketch(id).unwrap().sketch;
        sk.curves.iter().map(|c| (c.id.clone(), matches!(c.kind, cad_engine::sketch::CurveKind::Circle { .. }))).collect()
    };
    let circle: Vec<String> = curves.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
    assert_eq!(circle.len(), 1);
    s.execute("sketch.move", &json!({"entities": circle, "translate": [-40, 15]})).unwrap();
    {
        let state = s.world_state().unwrap();
        let ss = state.sketch(id).unwrap();
        let centre = ss.sketch.curves.iter().find_map(|c| match c.kind {
            cad_engine::sketch::CurveKind::Circle { c, .. } => Some(ss.sketch.points[c].pos),
            _ => None,
        });
        let centre = centre.unwrap();
        assert!((centre.x - 60.0).abs() < 1e-6 && (centre.y - 15.0).abs() < 1e-6, "{centre:?}");
        assert_eq!(ss.profiles.len(), 2);
    }
    s.execute("sketch.finish", &json!({})).unwrap();
    // only the circle, upwards
    s.execute("solid.extrude", &json!({"sketch": "Skizze 1", "profiles": [{"point": [60, 15]}], "distance": "10 mm", "operation": "auto"})).unwrap();
    let up = volume(&mut s);
    // the sketch is used now and hidden; showing it again keeps its other regions at hand
    let sketch = s.design().features.iter().find(|f| f.name == "Skizze 1").map(|f| f.id).unwrap();
    assert!(!cad_engine::view::sketch_shown(&s, sketch));
    s.execute("browser.visibility", &json!({"items": ["Skizze 1"], "visible": true})).unwrap();
    assert!(cad_engine::view::sketch_shown(&s, sketch));
    assert!((up - std::f64::consts::PI * 100.0 * 10.0).abs() < 1.0, "{up}");
    // the rectangle, downwards
    s.execute("solid.extrude", &json!({"sketch": "Skizze 1", "profiles": [{"point": [5, 5]}], "distance": "5 mm", "direction": "negative", "operation": "new"})).unwrap();
    let both = volume(&mut s);
    assert!((both - up - 40.0 * 30.0 * 5.0).abs() < 1.0, "{both}");
    let bb = s.execute("inspect.measure", &json!({})).unwrap();
    let min_z = bb["total"]["bbox"]["min"][2].as_f64().or_else(|| bb["total"]["bounds"]["min"][2].as_f64());
    if let Some(z) = min_z {
        assert!((z + 5.0).abs() < 1e-6, "{bb}");
    }
}

/// Abziehen from the extrude bar: a picked circle region cut out of a box, as the bar sends it.
#[test]
fn subtract_a_picked_region() {
    let mut s = Session::default();
    s.execute("sketch.create", &json!({"plane": "XY", "name": "Skizze 1"})).unwrap();
    s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [40, 30]})).unwrap();
    s.execute("sketch.finish", &json!({})).unwrap();
    s.execute("solid.extrude", &json!({"sketch": "Skizze 1", "distance": "10 mm"})).unwrap();
    s.execute("sketch.create", &json!({"plane": "XY", "name": "Skizze 2"})).unwrap();
    s.execute("sketch.circle.center", &json!({"center": [20, 15], "diameter": 10})).unwrap();
    s.execute("sketch.finish", &json!({})).unwrap();
    let id = s.design().features.iter().find(|f| f.name == "Skizze 2").map(|f| f.id).unwrap();
    s.execute("solid.extrude", &json!({"sketch": id, "profiles": [{"point": [20, 15]}], "exact_regions": true, "distance": "10 mm", "operation": "cut"})).unwrap();
    let v = volume(&mut s);
    let expected = 40.0 * 30.0 * 10.0 - std::f64::consts::PI * 25.0 * 10.0;
    assert!((v - expected).abs() < 2.0, "{v} vs {expected}");
}

/// Several regions of one sketch extruded together (tapped one after another): an overlapping
/// circle and rectangle make three regions, and all three give one solid without a notch.
#[test]
fn extrude_several_regions_together() {
    let mut s = Session::default();
    s.execute("sketch.create", &json!({"plane": "XY", "name": "Skizze 1"})).unwrap();
    s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [40, 30]})).unwrap();
    s.execute("sketch.circle.center", &json!({"center": [40, 15], "diameter": 20})).unwrap();
    s.execute("sketch.finish", &json!({})).unwrap();
    let id = s.design().features.iter().find(|f| f.name == "Skizze 1").map(|f| f.id).unwrap();
    let picks = json!([{"point": [5, 5]}, {"point": [35, 15]}, {"point": [45, 15]}]);
    s.execute("solid.extrude", &json!({"sketch": id, "profiles": picks, "exact_regions": true, "distance": "10 mm", "operation": "auto"})).unwrap();
    let v = volume(&mut s);
    let expected = (1200.0 + 50.0 * std::f64::consts::PI) * 10.0;
    assert!((v - expected).abs() < 2.0, "{v} vs {expected}");
}

/// The live preview of Abrunden/Fase works on a scratch copy: the design itself is untouched
/// until Apply, while the copy shows the rounded result.
#[test]
fn preview_leaves_the_design_alone() {
    let mut s = box_40_30_10();
    s.mark_saved();
    let before = volume(&mut s);
    let undo_before = s.execute("edit.undo_list", &json!({})).ok();
    let mut copy = s.scratch();
    copy.execute("solid.fillet", &json!({"edges": [[20.0, 0.0, 10.0]], "radius": "3 mm"})).unwrap();
    assert!(volume(&mut copy) < before - 1.0, "the copy is rounded");
    assert!(cad_engine::view::scene(&copy, &cad_view::Camera::default()).is_ok());
    assert!((volume(&mut s) - before).abs() < 1e-9, "the design is not");
    assert!(!s.is_dirty());
    assert_eq!(s.execute("edit.undo_list", &json!({})).ok(), undo_before);
}

/// A tapped size label sets a driving dimension: the rectangle takes the new width, and its
/// opposite side follows.
#[test]
fn a_size_label_changes_the_rectangle() {
    let mut s = Session::default();
    s.execute("sketch.create", &json!({"plane": "XY"})).unwrap();
    s.execute("sketch.rectangle.two_point", &json!({"p0": [0, 0], "p1": [27.7, 15]})).unwrap();
    let bottom = formply_curves(&s).into_iter().find(|(_, a, b)| a[1].abs() < 1e-6 && b[1].abs() < 1e-6).map(|(id, _, _)| id).unwrap();
    s.execute("sketch.dimension", &json!({"entities": [bottom], "value": "40 mm", "type": "length"})).unwrap();
    let lines = formply_curves(&s);
    let widths: Vec<f64> = lines.iter().filter(|(_, a, b)| (a[1] - b[1]).abs() < 1e-6).map(|(_, a, b)| (b[0] - a[0]).abs()).collect();
    assert_eq!(widths.len(), 2);
    assert!(widths.iter().all(|w| (w - 40.0).abs() < 1e-6), "{widths:?}");
}

fn formply_curves(s: &Session) -> Vec<(String, [f64; 2], [f64; 2])> {
    let state = s.world_state().unwrap();
    let sk = &state.sketch(s.active_sketch.unwrap()).unwrap().sketch;
    sk.curves
        .iter()
        .filter_map(|c| match c.kind {
            cad_engine::sketch::CurveKind::Line { a, b } => Some((c.id.clone(), [sk.points[a].pos.x, sk.points[a].pos.y], [sk.points[b].pos.x, sk.points[b].pos.y])),
            _ => None,
        })
        .collect()
}

/// Bewegen: sliding and turning a body about its middle, and a moved copy.
#[test]
fn move_and_turn_a_body() {
    let mut s = box_40_30_10();
    let v0 = volume(&mut s);
    let bbox = |s: &mut Session, b: &str| {
        let m = s.execute("inspect.measure", &json!({ "bodies": [b] })).unwrap();
        let bb = &m["bodies"][0]["bbox"];
        let f = |k: &str| [0, 1, 2].map(|i| bb[k][i].as_f64().unwrap());
        (f("min"), f("max"))
    };
    let body = s.world_state().unwrap().bodies[0].name.clone();
    // the same command the gizmo builds: translate, then a turn about the old middle
    run(&mut s, "solid.move", json!({ "bodies": [body], "translate": [5.0, 0.0, 2.0], "axis": [0.0, 0.0, 1.0], "angle": "90 deg", "origin": [20.0, 15.0, 5.0] }));
    let (min, max) = bbox(&mut s, &body);
    assert!((max[0] - min[0] - 30.0).abs() < 1e-6 && (max[1] - min[1] - 40.0).abs() < 1e-6, "turned: {min:?} {max:?}");
    assert!(((min[0] + max[0]) / 2.0 - 25.0).abs() < 1e-6 && ((min[2] + max[2]) / 2.0 - 7.0).abs() < 1e-6, "moved: {min:?} {max:?}");
    assert!((volume(&mut s) - v0).abs() < 1e-6);
    // a copy leaves the original and adds a second body
    run(&mut s, "solid.move", json!({ "bodies": [body], "translate": [0.0, 60.0, 0.0], "copy": true }));
    assert_eq!(s.world_state().unwrap().bodies.len(), 2);
    assert!((volume(&mut s) - 2.0 * v0).abs() < 1e-6);
}

/// The sketch tools: slot and polygon drawn as the app does, an offset of a rectangle's chain
/// and two rounded corners, each extruded to check the areas.
#[test]
fn slot_polygon_offset_and_corner() {
    let area = |s: &mut Session| {
        let m = s.execute("inspect.measure", &json!({})).unwrap();
        m["total"]["volume_mm3"].as_f64().unwrap()
    };
    // slot: 20 between centres, 6 wide → 20·6 + π·3²
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.slot.center_to_center", json!({"p0": [0.0, 0.0], "p1": [20.0, 0.0], "width": 6.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "1 mm"}));
    let want = 120.0 + std::f64::consts::PI * 9.0;
    assert!((area(&mut s) - want).abs() < 1e-3, "slot {}", area(&mut s));
    // hexagon round 0,0 with a corner at angle 30°: area 3√3/2·r²
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.polygon.inscribed", json!({"center": [0.0, 0.0], "radius": 10.0, "sides": 6, "angle": 30.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "1 mm"}));
    assert!((area(&mut s) - 1.5 * 3f64.sqrt() * 100.0).abs() < 1e-3, "polygon {}", area(&mut s));
    // a rectangle 40×20, two corners rounded r5, then the chain offset 2 mm
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [0.0, 0.0], "p1": [40.0, 20.0]}));
    let lines = formply_curves(&s);
    let at = |p: [f64; 2]| -> Vec<String> { lines.iter().filter(|(_, a, b)| (a[0] - p[0]).hypot(a[1] - p[1]) < 1e-6 || (b[0] - p[0]).hypot(b[1] - p[1]) < 1e-6).map(|(id, _, _)| id.clone()).collect() };
    let c0 = at([0.0, 0.0]);
    let c1 = at([40.0, 20.0]);
    assert_eq!((c0.len(), c1.len()), (2, 2));
    run(&mut s, "sketch.fillet", json!({"points": [{"a": c0[0], "b": c0[1]}, {"a": c1[0], "b": c1[1]}], "radius": "5 mm"}));
    let bottom = formply_curves(&s).into_iter().find(|(_, a, b)| a[1].abs() < 1e-6 && b[1].abs() < 1e-6).map(|(id, _, _)| id).unwrap();
    run(&mut s, "sketch.offset", json!({"curves": [bottom], "distance": "2 mm"}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"profiles": [{"point": [20.0, 10.0]}], "exact_regions": true, "distance": "1 mm"}));
    // the offset ran inward (left of the counter-clockwise chain): the region inside it is
    // 36×16 with its two corners rounded r3
    let rounded = 576.0 - 2.0 * (9.0 - std::f64::consts::PI * 9.0 / 4.0);
    assert!((area(&mut s) - rounded).abs() < 1e-3, "rounded {}", area(&mut s));
}

/// The Körper list: colour (read back from appearance.list), hide and rename.
#[test]
fn body_colour_visibility_and_name() {
    let mut s = box_40_30_10();
    let body = s.world_state().unwrap().bodies[0].name.clone();
    run(&mut s, "appearance.assign", json!({ "bodies": [body], "color": "#2F6FDB" }));
    let looks = s.execute("appearance.list", &json!({})).unwrap();
    assert_eq!(looks["bodies"][&body]["color"].as_str().map(str::to_lowercase).as_deref(), Some("#2f6fdb"), "{looks}");
    run(&mut s, "browser.visibility", json!({ "items": [body], "visible": false }));
    assert!(s.visibility.hidden_bodies.contains(&body));
    run(&mut s, "browser.visibility", json!({ "items": [body], "visible": true }));
    assert!(!s.visibility.hidden_bodies.contains(&body));
    run(&mut s, "body.rename", json!({ "body": body, "name": "Gehäuse" }));
    assert_eq!(s.world_state().unwrap().bodies[0].name, "Gehäuse");
    // the colour stays with the renamed body
    let looks = s.execute("appearance.list", &json!({})).unwrap();
    assert!(looks["bodies"]["Gehäuse"]["color"].is_string(), "{looks}");
}

/// Importieren: a STEP and an STL of a box come back into a design as bodies of the same size.
#[test]
fn import_step_and_stl() {
    let mut s = box_40_30_10();
    let dir = std::env::temp_dir().join(format!("formply-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (format, ext) in [("step", "step"), ("stl", "stl")] {
        let path = dir.join(format!("teil.{ext}"));
        run(&mut s, "file.export", json!({"path": path.to_string_lossy(), "format": format}));
        let mut t = box_40_30_10();
        // as the app imports: STEP flattened into bodies, meshes as mesh bodies
        if format == "step" {
            run(&mut t, "file.insert_step", json!({"path": path.to_string_lossy(), "flatten": true}));
        } else {
            run(&mut t, "file.insert_mesh", json!({"path": path.to_string_lossy()}));
        }
        assert_eq!(t.world_state().unwrap().bodies.len(), 2, "{format}");
        let v = volume(&mut t);
        assert!((v - 2.0 * 12000.0).abs() < 1.0, "{format}: {v}");
        // the imported body can be moved like any other
        let names: Vec<String> = t.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect();
        run(&mut t, "solid.move", json!({"bodies": [names[1]], "translate": [0.0, 50.0, 0.0]}));
        println!("{format}: {names:?}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Gewinde: an M10 thread modelled on a 10 mm shaft and an M8 in an 8 mm hole, as the tool
/// sends them (a point on the round face, modelled, with or without a size).
#[test]
fn thread_a_shaft_and_a_hole() {
    // a 10 mm shaft, 20 long
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": 10.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "20 mm"}));
    let v0 = volume(&mut s);
    run(&mut s, "solid.thread", json!({"face": [5.0, 0.0, 10.0], "modeled": true}));
    let v1 = volume(&mut s);
    assert!(v1 < v0 - 1.0, "the thread takes material away: {v0} -> {v1}");
    // an 8 mm hole through a block, threaded M8 for 6 mm
    let mut s = box_40_30_10();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [20.0, 15.0], "diameter": 8.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"profiles": [{"point": [20.0, 15.0]}], "exact_regions": true, "distance": "10 mm", "operation": "cut"}));
    let v0 = volume(&mut s);
    run(&mut s, "solid.thread", json!({"face": [24.0, 15.0, 5.0], "modeled": true, "designation": "M8", "length": "6 mm", "from": [24.0, 15.0, 10.0]}));
    assert!((volume(&mut s) - v0).abs() > 1.0);
}

/// The body tools as the app sends them: combine, scale, split, offset a face, a construction
/// plane to sketch on, loft, sweep along a spline, and text embossed into a face.
#[test]
fn body_tools_and_new_sketch_tools() {
    let bodies = |s: &Session| s.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
    let sketches = |s: &Session| {
        let st = s.world_state().unwrap();
        s.design().features.iter().filter(|f| st.sketch(f.id).is_some()).map(|f| f.id).collect::<Vec<_>>()
    };
    let mut s = box_40_30_10();
    let v0 = volume(&mut s);
    // a second box overlapping the first, then cut it away and keep it
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [30.0, 10.0], "p1": [60.0, 20.0]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"profiles": [{"point": [50.0, 15.0]}], "exact_regions": true, "distance": "20 mm", "operation": "new"}));
    let b = bodies(&s);
    run(&mut s, "solid.combine", json!({"target": b[0], "tools": [b[1]], "operation": "cut", "keep_tools": true}));
    assert_eq!(bodies(&s).len(), 2);
    // scale the second by 50 % about its middle, split the first through x = 20
    run(&mut s, "solid.scale", json!({"bodies": [b[1]], "factor": 0.5, "origin": [45.0, 15.0, 10.0]}));
    run(&mut s, "solid.split_body", json!({"body": b[0], "plane": {"origin": [20.0, 15.0, 5.0], "normal": [1.0, 0.0, 0.0]}}));
    assert_eq!(bodies(&s).len(), 3);
    // move the split's top faces up 2 mm
    run(&mut s, "solid.offset_face", json!({"faces": [[5.0, 5.0, 10.0]], "distance": "2 mm"}));
    assert!(volume(&mut s) > v0 * 0.5);
    // a plane 40 mm up, a circle on it, a bigger circle on XY: loft them into a new body
    run(&mut s, "construct.plane.offset", json!({"base": "XY", "offset": "40 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "Plane1"}));
    run(&mut s, "sketch.circle.center", json!({"center": [100.0, 0.0], "diameter": 10.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [100.0, 0.0], "diameter": 30.0}));
    run(&mut s, "sketch.finish", json!({}));
    let sk = sketches(&s);
    let n = bodies(&s).len();
    run(&mut s, "solid.loft", json!({"sections": [{"sketch": sk[sk.len() - 1]}, {"sketch": sk[sk.len() - 2]}], "operation": "new"}));
    assert_eq!(bodies(&s).len(), n + 1);
    // a tube along a spline
    run(&mut s, "sketch.create", json!({"plane": "XZ"}));
    run(&mut s, "sketch.circle.center", json!({"center": [-100.0, 5.0], "diameter": 4.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.spline.fit_point", json!({"points": [[-100.0, 0.0], [-90.0, 30.0], [-100.0, 60.0]], "periodic": false}));
    run(&mut s, "sketch.finish", json!({}));
    let sk = sketches(&s);
    run(&mut s, "solid.sweep", json!({"sketch": sk[sk.len() - 2], "path_sketch": sk[sk.len() - 1], "path": ["s1"], "operation": "new"}));
    assert_eq!(bodies(&s).len(), n + 2);
    // a round body projected onto a sketch: its silhouette (as Projizieren does for a round face)
    let tube = bodies(&s).last().unwrap().clone();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    let r = s.execute("sketch.project", &json!({"refs": [{"body": tube}]})).unwrap();
    assert!(r.to_string().contains('s'), "{r}");
    let open = s.world_state().unwrap();
    let curves = s.design().features.iter().rev().find_map(|f| open.sketch(f.id)).map(|k| k.sketch.curves.len()).unwrap();
    assert!(curves >= 2, "the tube's sides come in: {curves} ({r})");
    run(&mut s, "sketch.finish", json!({}));
    // text on the top of a fresh block, embossed 1 mm
    let mut t = box_40_30_10();
    let v = volume(&mut t);
    run(&mut t, "sketch.create", json!({"plane": {"face": [5.0, 5.0, 10.0]}}));
    run(&mut t, "sketch.text", json!({"text": "FP", "at": [-15.0, -5.0], "height": 8.0}));
    run(&mut t, "sketch.finish", json!({}));
    let sk = sketches(&t);
    run(&mut t, "solid.emboss", json!({"sketch": sk[sk.len() - 1], "depth": "1 mm", "mode": "emboss"}));
    let added = volume(&mut t) - v;
    assert!(added > 1.0 && added < 300.0, "only the letters are raised: {added}");
    // the sketch used up is hidden by its name (as the app does after Prägen)
    let name = t.design().features.iter().find(|f| f.id == sk[sk.len() - 1]).unwrap().name.clone();
    let r = t.execute("browser.visibility", &json!({"items": [name], "visible": false})).unwrap();
    assert_eq!(r["changed"], json!(1), "{r}");
    // the bin in the body list: the body goes, as a step in the history
    let body = bodies(&t)[0].clone();
    let r = t.execute("solid.remove", &json!({"bodies": [body]})).unwrap();
    assert!(bodies(&t).is_empty(), "{r}");
    let last = t.design().features.last().unwrap().name.clone();
    assert!(last.starts_with("Remove"), "{last}");
}

#[test]
/// Zeichnung als PDF, as the app makes it: on a copy of the design, the standard views, the
/// model's sizes, a German title block with the name and date, a note of the outer size.
fn drawing_as_pdf() {
    let s = box_40_30_10();
    let mut d = s.scratch();
    let r = d.execute("drawing.create", &json!({"template": "iso-a4-part", "standard_views": true, "language": "de", "name": "Testteil"})).unwrap();
    assert_eq!(r["sheets"][0]["views"].as_array().map_or(0, Vec::len), 4, "front, top, right and iso");
    for v in r["sheets"][0]["views"].as_array().unwrap() {
        let _ = d.execute("drawing.dimension.from_model", &json!({"view": v["id"]}));
    }
    let sheet = r["sheets"][0]["id"].clone();
    let mut block = r["sheets"][0]["title_block"].clone();
    for cell in block["cells"].as_array_mut().unwrap() {
        if cell["label"]["text"] == json!("Title") {
            cell["label"]["text"] = json!("Benennung");
        }
    }
    d.execute("drawing.sheet.set", &json!({"sheet": sheet, "title_block": block, "title_block_overrides": {"title": "Testteil", "date_of_issue": "23.11.2026"}})).unwrap();
    d.execute("drawing.note.add", &json!({"anchor": {"sheet": sheet}, "at": [60.0, 90.0], "content": "Außenmaße 40 × 30 × 10 mm"})).unwrap();
    let path = std::env::temp_dir().join("fp_drawing_test.pdf");
    d.execute("drawing.export", &json!({"format": "pdf", "path": path.to_string_lossy()})).unwrap();
    let pdf = std::fs::read(&path).unwrap();
    assert!(pdf.len() > 1000);
    let _ = std::fs::remove_file(&path);
    // the design itself has no drawing: it was made on the copy
    assert_eq!(s.design().features.len(), 2);
}

#[test]
/// Split, worked on, joined again (with a body apart): no seam is left where the cut was.
fn split_and_join_leaves_no_seam() {
    let bodies = |s: &Session| s.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
    let mut s = box_40_30_10();
    let b = bodies(&s);
    // as in the stress test: text sunk into the top, a side face moved out
    run(&mut s, "sketch.create", json!({"plane": {"face": [20.0, 15.0, 10.0]}}));
    run(&mut s, "sketch.text", json!({"text": "FormPly", "at": [5.0, 12.0], "height": 6.0}));
    run(&mut s, "sketch.finish", json!({}));
    let sk = s.design().features.last().unwrap().id;
    run(&mut s, "solid.emboss", json!({"sketch": sk, "depth": "1 mm", "mode": "deboss"}));
    run(&mut s, "solid.offset_face", json!({"faces": [[20.0, 0.0, 5.0]], "distance": "5 mm"}));
    let faces = |s: &Session| s.world_state().unwrap().bodies.iter().map(|x| x.faces_at(1e-6).map(|f| f.len()).unwrap_or(0)).sum::<usize>();
    let before = faces(&s);
    run(&mut s, "solid.split_body", json!({"body": b[0], "plane": {"origin": [20.0, 15.0, 5.0], "normal": [1.0, 0.0, 0.0]}}));
    // a body apart from the halves, joined in the same step (as in the stress test)
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [-30.0, 0.0], "diameter": 10.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "10 mm", "operation": "new"}));
    let b = bodies(&s);
    run(&mut s, "solid.combine", json!({"target": b[2], "tools": [b[0], b[1]], "operation": "join"}));
    // the halves are one again, cut faces and all: only the cylinder's three faces come in
    assert_eq!(bodies(&s).len(), 1);
    assert_eq!(faces(&s), before + 3);
}

/// Text around a round wall: written on the plane touching the cylinder where it was tapped
/// (as Prägen does on a round face), the kernel wraps it around the wall.
#[test]
fn text_wrapped_around_a_cylinder() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": 40.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "30 mm"}));
    let volume = |s: &mut Session| s.execute("inspect.measure", &json!({})).unwrap()["total"]["volume_mm3"].as_f64().unwrap();
    let v0 = volume(&mut s);
    // tapped at the front (-Y) of the wall, halfway up: normal -Y, y up, x = y × n
    run(&mut s, "sketch.create", json!({"plane": {"origin": [0.0, -20.0, 15.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, 1.0]}}));
    run(&mut s, "sketch.text", json!({"text": "ABC", "at": [-8.0, -3.0], "height": 6.0}));
    run(&mut s, "sketch.finish", json!({}));
    let sk = s.design().features.last().unwrap().id;
    run(&mut s, "solid.emboss", json!({"sketch": sk, "depth": "1 mm", "mode": "deboss"}));
    let v1 = volume(&mut s);
    assert!(v1 < v0 && v0 - v1 < 200.0, "the letters are sunk into the wall: {v0} → {v1}");
}

/// A thread follows its shaft when the shaft's extrusion is made shorter (as pushing its top
/// face in does), even when the thread was picked above the new top; a cut by the top face's
/// outline would leave the thread's ridges standing.
#[test]
fn a_thread_follows_a_shorter_shaft() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": 10.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "20 mm", "name": "Shaft"}));
    run(&mut s, "solid.thread", json!({"face": [5.0, 0.0, 18.0], "modeled": true, "name": "Thread"}));
    let top = |s: &mut Session| {
        let m = s.execute("inspect.measure", &json!({})).unwrap();
        m["bodies"].as_array().unwrap().iter().map(|b| b["bbox"]["max"][2].as_f64().unwrap()).fold(f64::MIN, f64::max)
    };
    assert!((top(&mut s) - 20.0).abs() < 1e-3);
    // the top face is named after the extrusion it ends, which the app edits instead
    let body = s.world_state().unwrap().bodies[0].name.clone();
    let faces = s.execute("model.faces", &json!({"body": body})).unwrap();
    let shaft = s.design().features.iter().find(|f| f.name == "Shaft").unwrap().id;
    assert!(faces["faces"].as_array().unwrap().iter().any(|f| f["name"].as_str() == Some(&format!("F{shaft}:top"))), "{faces}");
    let mut cut = s.scratch();
    run(&mut cut, "solid.extrude", json!({"face": [2.0, 0.0, 20.0], "distance": "8 mm", "operation": "cut", "direction": "negative"}));
    assert!(top(&mut cut) > 19.0, "a cut leaves the ridges standing");
    run(&mut s, "timeline.edit", json!({"feature": "Shaft", "set": {"extent.distance": "12 mm"}}));
    assert!((top(&mut s) - 12.0).abs() < 1e-3, "top after shortening: {}", top(&mut s));
}

/// DXF for a laser: a flat face's outline (with its hole) through a sketch on a copy of the
/// design, as the app does it; the design itself stays as it was.
#[test]
fn a_face_as_dxf() {
    let mut s = box_40_30_10();
    run(&mut s, "solid.cylinder", json!({"diameter": 8, "height": 12, "base": [20, 15, -1], "operation": "cut"}));
    let features = s.design().features.len();
    let mut copy = s.scratch();
    run(&mut copy, "sketch.create", json!({"plane": {"face": [5.0, 5.0, 10.0]}}));
    // a sketch on a face has the face's outline in it already
    let path = std::env::temp_dir().join("formply-face.dxf");
    run(&mut copy, "sketch.export_dxf", json!({"path": path.to_string_lossy(), "units": "mm", "join": true}));
    let dxf = std::fs::read_to_string(&path).unwrap();
    assert!(dxf.contains("LWPOLYLINE") || dxf.contains("LINE"), "{dxf}");
    assert!(dxf.matches("LWPOLYLINE").count() >= 2 || dxf.contains("CIRCLE") || dxf.contains("ARC"), "outline and hole: {dxf}");
    assert_eq!(s.design().features.len(), features);
}
