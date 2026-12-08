//! The kernel commands behind the tools, with the parameters the app sends.

#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use cad_engine::Session;

fn run(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// A sketch with two crossing lines, a circle and an arc; returns the curve ids by creation.
fn sketch() -> (Session, Vec<String>) {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({ "plane": "XY" }));
    run(&mut s, "sketch.line", json!({ "points": [[0.0, 0.0], [40.0, 0.0]], "closed": false }));
    run(&mut s, "sketch.line", json!({ "points": [[20.0, -10.0], [20.0, 10.0]], "closed": false }));
    run(&mut s, "sketch.line", json!({ "points": [[0.0, 30.0], [10.0, 30.0]], "closed": false }));
    run(&mut s, "sketch.circle.center", json!({ "center": [60.0, 0.0], "diameter": 10.0 }));
    run(&mut s, "sketch.circle.center", json!({ "center": [62.0, 1.0], "diameter": 20.0 }));
    let id = s.active_sketch.unwrap();
    let ids = s.world_state().unwrap().sketch(id).unwrap().sketch.curves.iter().map(|c| c.id.clone()).collect();
    (s, ids)
}

#[test]
fn sketch_curve_tools_take_the_apps_parameters() {
    let (mut s, c) = sketch();
    run(&mut s, "sketch.break", json!({ "curve": c[0], "at": [5.0, 0.0] }));
    run(&mut s, "sketch.construction", json!({ "curves": [c[2]] }));
    run(&mut s, "sketch.constraint.fix", json!({ "entity": c[2] }));
    run(&mut s, "sketch.constraint.concentric", json!({ "a": c[3], "b": c[4] }));
    let (mut s, c) = sketch();
    run(&mut s, "sketch.extend", json!({ "curve": c[2], "at": [9.0, 30.0] }));
    run(&mut s, "sketch.constraint.midpoint", json!({ "a": c[0], "b": c[1] }));
    run(&mut s, "sketch.constraint.coincident", json!({ "a": c[3], "b": c[4] }));
    let (mut s, c) = sketch();
    run(&mut s, "sketch.constraint.tangent", json!({ "a": c[2], "b": c[3] }));
}

#[test]
fn a_shape_turns_mirrors_and_repeats_in_the_sketch() {
    let (mut s, c) = sketch();
    let shape = json!([c[3]]);
    run(&mut s, "sketch.transform", json!({ "entities": shape, "angle": 90.0, "center": [60.0, 0.0] }));
    run(&mut s, "sketch.mirror", json!({ "entities": shape, "line": "y" }));
    run(&mut s, "sketch.mirror", json!({ "entities": shape, "line": "x" }));
    run(&mut s, "sketch.pattern.rectangular", json!({ "entities": shape, "count": 3, "spacing": 20.0 }));
    let (mut s, c) = sketch();
    run(&mut s, "sketch.pattern.circular", json!({ "entities": [c[3]], "center": [0.0, 0.0], "count": 4 }));
}

#[test]
fn a_splines_handle_bends_it() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({ "plane": "XY" }));
    let r = run(&mut s, "sketch.spline.fit_point", json!({ "points": [[0.0, 0.0], [10.0, 10.0], [20.0, 0.0]] }));
    let curve = r["curves"][0].as_str().unwrap_or_else(|| panic!("{r}")).to_string();
    let h = run(&mut s, "sketch.spline.handles", json!({ "curve": curve }));
    let handle = h["handles"][1].as_str().unwrap_or_else(|| panic!("{h}")).to_string();
    run(&mut s, "sketch.move_point", json!({ "point": handle, "to": [14.0, 14.0] }));
}

#[test]
fn a_body_is_aligned_face_corner_and_middle() {
    for how in 0..3 {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({ "length": 10, "width": 10, "height": 10, "corner": [0, 0, 0] }));
        run(&mut s, "solid.box", json!({ "length": 10, "width": 10, "height": 10, "corner": [30, 0, 0], "operation": "new" }));
        let names: Vec<String> = s.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect();
        // the second box's left face onto the first box's right face
        let (from, to) = ([30.0, 5.0, 5.0], [10.0, 5.0, 5.0]);
        let mut p = json!({ "bodies": [names[1]] });
        if how == 0 {
            p["from_face"] = json!(from);
            p["to_face"] = json!(to);
        } else {
            let snap = if how == 1 { "vertex" } else { "face_center" };
            p["from"] = json!({ "snap": snap, "at": from });
            p["to"] = json!({ "snap": snap, "at": to });
        }
        run(&mut s, "solid.align", p);
    }
}

#[test]
fn construction_axes_and_points_are_saved_and_used() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 10, "width": 10, "height": 10, "corner": [0, 0, 0] }));
    run(&mut s, "solid.cylinder", json!({ "diameter": 4, "height": 5, "base": [30, 0, 0], "operation": "new" }));
    // as Achse and Punkt send them: an edge, a corner, a straight edge's middle, a round edge's centre
    run(&mut s, "construct.axis.through_cylinder", json!({ "face": { "edge": [10.0, 5.0, 10.0] } }));
    run(&mut s, "construct.point.vertex", json!({ "point": { "vertex": [10.0, 10.0, 10.0] } }));
    run(&mut s, "construct.point.along_path", json!({ "path": { "edge": [10.0, 3.0, 10.0] } }));
    run(&mut s, "construct.point.center", json!({ "of": { "edge": [32.0, 0.0, 5.0] } }));
    let axes = cad_engine::view::construction_axes(&s);
    let points: Vec<[f64; 3]> = cad_engine::view::construction_points(&s).into_iter().map(|(.., p)| [p.x, p.y, p.z]).collect();
    assert_eq!(axes.len(), 1);
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    for want in [[10.0, 10.0, 10.0], [10.0, 5.0, 10.0], [30.0, 0.0, 5.0]] {
        assert!(points.iter().any(|p| near(*p, want)), "{want:?} in {points:?}");
    }
    // a pattern turns about the axis by its name
    let bodies: Vec<String> = s.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect();
    run(&mut s, "solid.pattern.circular", json!({ "bodies": [bodies[1]], "axis": axes[0].1, "count": 2, "angle": "180 deg" }));
    // saved and opened again, all of it is still there
    let path = std::env::temp_dir().join(format!("formply-construct-{}.fp3d", std::process::id()));
    run(&mut s, "file.save", json!({ "path": path }));
    let mut t = Session::default();
    run(&mut t, "doc.open", json!({ "path": path }));
    let _ = std::fs::remove_file(&path);
    assert_eq!(cad_engine::view::construction_axes(&t).len(), 1);
    assert_eq!(cad_engine::view::construction_points(&t).len(), 3);
}

/// A body names the step that made it, also after it was moved (the history marks that step
/// while the body is picked to move).
#[test]
fn a_moved_body_still_names_the_step_that_made_it() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 20.0, "center": [0.0, 0.0, 10.0], "operation": "new" }));
    let made = s.design().features.last().unwrap().id;
    let body = s.world_state().unwrap().bodies[0].name.clone();
    run(&mut s, "solid.move", json!({ "bodies": [body], "translate": [30.0, 0.0, 0.0] }));
    let st = s.world_state().unwrap();
    assert_eq!(st.bodies.iter().find(|b| b.name == body).unwrap().feature, made);
}

/// A body removal shows in the history by the body it removed, in the window's language.
#[test]
fn a_body_removal_names_its_body_in_the_history() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 20.0, "center": [0.0, 0.0, 10.0], "operation": "new" }));
    let body = s.world_state().unwrap().bodies[0].name.clone();
    run(&mut s, "solid.remove", json!({ "bodies": [body] }));
    let step = s.design().features.last().unwrap().clone();
    assert_eq!(super::format::step_label(&step), format!("{} gelöscht", super::format::feature_name(&body)));
}

/// Measuring takes a picked face's body when named, and finds it from the point when not.
#[test]
fn a_measured_face_is_found_with_or_without_its_body() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 20.0, "center": [10.0, 10.0, 10.0], "operation": "new" }));
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 10.0, "center": [30.0, 10.0, 5.0], "operation": "new" }));
    let bodies: Vec<String> = s.world_state().unwrap().bodies.iter().map(|b| b.name.clone()).collect();
    let top = [10.0, 10.0, 20.0];
    let area = |r: &Value| r["items"][0]["area_mm2"].as_f64().or_else(|| r["items"][0]["area"].as_f64()).unwrap_or_default();
    let found = run(&mut s, "inspect.measure", json!({ "items": [{ "type": "face", "point": top }] }));
    assert!((area(&found) - 400.0).abs() < 1e-6, "{found}");
    let named = run(&mut s, "inspect.measure", json!({ "items": [{ "type": "face", "body": bodies[0], "point": top }] }));
    assert_eq!(area(&named), area(&found));
    assert!(s.execute("inspect.measure", &json!({ "items": [{ "type": "face", "body": bodies[1], "point": top }] })).is_err());
}

/// Druckprüfung: a block on the bed is printable, wherever the bed is; a thin plate has thin
/// walls, and a block above the bed overhangs with its underside.
#[test]
fn the_print_check_finds_thin_walls_and_overhangs() {
    let check = |s: &mut Session| run(s, "inspect.print", json!({ "overhang": 45.0, "wall": 0.8 }));
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 20.0, "center": [0.0, 0.0, 10.0], "operation": "new" }));
    let r = check(&mut s);
    assert_eq!((r["overhang_mm2"].as_f64(), r["thin_mm2"].as_f64()), (Some(0.0), Some(0.0)), "{r}");
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 0.5, "center": [0.0, 0.0, 0.25], "operation": "new" }));
    assert!(check(&mut s)["thin_mm2"].as_f64().unwrap() > 0.0);
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({ "length": 20.0, "width": 20.0, "height": 20.0, "center": [0.0, 0.0, 15.0], "operation": "new" }));
    assert_eq!(check(&mut s)["overhang_mm2"].as_f64(), Some(0.0), "lifted alone, it stands on the bed");
    run(&mut s, "solid.box", json!({ "length": 4.0, "width": 4.0, "height": 4.0, "center": [40.0, 0.0, 2.0], "operation": "new" }));
    let r = check(&mut s);
    assert!((r["overhang_mm2"].as_f64().unwrap() - 400.0).abs() < 1e-6, "{r}");
    assert!(r["overhang_at"].is_array());
    assert!(s.execute("inspect.print", &json!({ "overhang": 95.0 })).is_err());
}
