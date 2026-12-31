//! Trace follows its selected line. A protected feature midway along the line
//! can meet the holder or shank while the cutter and both endpoints are clear.
//! Provenance: original synthetic stock, tool and tower dimensions.

use super::do_not_touch_support::{Client, setup_plate_and_tower, write_box_stl};
use camcraft_app::commands::{History, MoveModel};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::{model, operation, project, world::new_world};
use serde_json::json;
use std::path::Path;

// #5370: a Slot's authored line is judged as a Trace's is.
#[path = "slot.rs"]
mod slot;

// #5371: a 2D Chamfer's cone ride is judged the same way.
#[path = "chamfer.rs"]
mod chamfer;

fn top_face_id(c: &mut Client, model: &str) -> String {
    let feats = c.ok("list_features", json!({ "model": model, "kinds": ["faces"] }));
    feats["faces"]
        .as_array()
        .expect("model faces")
        .iter()
        .find(|f| f["bounds"]["min"][2].as_f64().is_some_and(|z| (z - 24.0).abs() < 1e-3))
        .expect("top face")["id"]
        .as_str()
        .expect("face id")
        .to_owned()
}

fn saved_path(c: &mut Client, dir: &Path, name: &str) -> camcraft_app::cl::Toolpath {
    let file = dir.join("trace.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the Trace with its cache");
    assert!(operation::avoid::live_avoid_problems(&w).is_empty());
    let entity = model::find_by_name(&w, name).expect("saved operation");
    model::toolpath_of(&w, &entity).expect("cached Trace").path
}

#[test]
fn trace_protects_the_full_sweep_between_clear_endpoints() {
    let (dir, mut c, plate_top, guard_face, _, _) = setup_plate_and_tower("trace-sweep");
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
    let name = c.ok("add_operation", json!({
        "kind": "Trace", "tool": "SteppedMill",
        "params": {
            "stepdown": 1.0,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 9.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 }
        }
    }))["operation"].as_str().expect("Trace name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": name, "picks": [{ "model": "plate", "id": plate_top }]
    }));
    // Trace follows x=40 from one end of the plate to the other. At the
    // height of the top of this tower the holder radius is 14 mm.
    c.ok("move_model", json!({ "name": "tower", "position": [61.1, 0.0, 14.0] }));
    c.ok("generate", json!({ "name": name }));
    let original = saved_path(&mut c, &dir, &name);
    assert!(original.moves.iter().any(|m| {
        (m.from.x - 40.0).abs() < 1e-6 && (m.to.x - 40.0).abs() < 1e-6
            && m.from.y * m.to.y < -100.0 && (m.to.z - 9.8).abs() < 1e-6
    }), "fixture must sweep past the tower between two clear endpoints");
    let picks = json!([{ "model": "tower", "id": guard_face }]);
    c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": 1.0, "picks": picks }));
    c.ok("generate", json!({ "name": name }));
    let clear = saved_path(&mut c, &dir, &name);
    assert_eq!(clear.moves, original.moves, "a clear Trace keeps its selected line");

    // The tower is 12 mm wide. At x=60.9 its near side is 14.9 mm
    // from the line: a holder plus the required clearance needs 15 mm.
    // At z=25.0 and x=52.9 the corresponding reach is the 6 mm shank
    // plus 1 mm clearance. Neither the flute nor the endpoints touch.
    let loaded = new_world();
    project::load(&loaded, &dir.join("trace.camproj")).expect("load the cached protected Trace");
    let mut history = History::default();
    for (position, band) in [([60.9, 0.0, 14.0], "Holder"), ([52.9, 0.0, 1.0], "Shank")] {
        c.ok("move_model", json!({ "name": "tower", "position": position }));
        let report = c.ok("verify", json!({}));
        assert_eq!(report["ok"], json!(false), "{report}");
        // MCP stops at the stale stamp. Independently exercise the live
        // full-tool check on the cached path with the guard in its new place.
        let [x, y, z] = position;
        let loc = Location { pos: Point3::new(x, y, z), ..Location::default() };
        history.execute(&loaded, MoveModel::new(&loaded, "tower", loc).expect("move guard"));
        let hits = operation::avoid::live_avoid_problems(&loaded);
        assert!(hits.iter().any(|why| why.contains("tower face") && why.contains(band)), "{hits:?}");
        let problem = c.refused("generate", json!({ "name": name }));
        assert!(problem.contains("tower face") && problem.contains(band), "{problem}");
        let file = dir.join("unsafe.nc");
        c.refused("post", json!({ "output": file, "post": "Fanuc" }));
        assert!(!file.exists());
    }
    c.ok("set_operation_do_not_touch", json!({ "operation": name }));
    c.ok("generate", json!({ "name": name }));
    assert_eq!(saved_path(&mut c, &dir, &name).moves, original.moves, "removing protection restores the original moves");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn tilted_trace_refuses_a_protected_face_in_its_work_plane() {
    let (dir, mut c, _, guard_face, _, _) = setup_plate_and_tower("trace-tilt");
    let name = c.ok("add_operation", json!({
        "kind": "Trace", "tool": "SteppedMill", "source": "plate",
        "params": {
            "stepdown": 1.0,
            "top_z": { "reference": "fixed", "offset": 7.0 },
            "bottom_z": { "reference": "fixed", "offset": 6.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 },
            "tilt": { "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }
        }
    }))["operation"].as_str().expect("tilted Trace").to_owned();
    c.ok("generate", json!({ "name": name }));
    c.ok("move_model", json!({ "name": "tower", "position": [40.0, 0.0, 0.0] }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": name, "clearance": 1.0, "picks": [{ "model": "tower", "id": guard_face }]
    }));
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("tower face") && problem.contains("Do not touch"), "{problem}");
    std::fs::remove_dir_all(dir).expect("remove tilted test files");
}

#[test]
fn trace_refusal_names_every_protected_item_hit() {
    let (dir, mut c, plate_top, guard_face, guard_edge, _) = setup_plate_and_tower("trace-multi");
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
    let mut extra_faces = Vec::new();
    for (extra, pos) in [("clamp", [0.0, 54.0, 14.0]), ("distant", [150.0, 150.0, 0.0])] {
        let stl = dir.join(format!("{extra}.stl"));
        write_box_stl(&stl, -6.0, -6.0, 0.0, 6.0, 6.0, 24.0);
        c.ok("import_model", json!({ "path": stl.display().to_string(), "name": extra }));
        extra_faces.push(top_face_id(&mut c, extra));
        c.ok("move_model", json!({ "name": extra, "position": pos }));
    }
    let clamp_face = extra_faces[0].clone();
    let distant_face = extra_faces[1].clone();

    let name = c.ok("add_operation", json!({
        "kind": "Trace", "tool": "SteppedMill",
        "params": {
            "stepdown": 1.0,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 9.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 }
        }
    }))["operation"].as_str().expect("Trace name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": name, "picks": [{ "model": "plate", "id": plate_top }]
    }));
    // Place tower along +X edge (hitting both guard_face and guard_edge on the same move),
    // clamp along +Y edge (hitting a different move), and distant well out of reach.
    c.ok("move_model", json!({ "name": "tower", "position": [54.0, 0.0, 14.0] }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": name, "clearance": 1.0,
        "picks": [
            { "model": "tower", "id": guard_face },
            { "model": "tower", "id": guard_edge },
            { "model": "clamp", "id": clamp_face },
            { "model": "distant", "id": distant_face }
        ]
    }));

    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("tower face"), "{problem}");
    assert!(problem.contains("tower edge chain"), "{problem}");
    assert!(problem.contains("clamp face"), "{problem}");
    assert!(!problem.contains("distant"), "clear protected item must not be named: {problem}");
    assert_eq!(problem.matches("tower face").count(), 1, "each hit item must be listed once: {problem}");
    assert_eq!(problem.matches("clamp face").count(), 1, "each hit item must be listed once: {problem}");
    let file = dir.join("unsafe-multi.nc");
    c.refused("post", json!({ "output": file, "post": "Fanuc" }));
    assert!(!file.exists());
    std::fs::remove_dir_all(dir).expect("remove multi-item test files");
}

#[test]
fn tilted_trace_clears_a_protected_face_and_generates() {
    let (dir, mut c, _, guard_face, _, _) = setup_plate_and_tower("trace-tilt-clear");
    // Tilt a_deg = +5.0 leans the tool axis toward -Y (`[0, -sin 5°, cos 5°]`),
    // shifting guard_face (near edge y = 53.5, z = 38.0) to local y ≈ 56.61
    // against plate +Y local ≈ 40.72 (~15.9 mm > 14 mm holder + 1 mm clearance).
    // Without the tilt (or with a_deg = -5.0), y = 53.5 is only 13.5 mm from y = 40
    // and hits the holder.
    c.ok("move_model", json!({ "name": "tower", "position": [0.0, 59.5, 14.0] }));
    let name = c.ok("add_operation", json!({
        "kind": "Trace", "tool": "SteppedMill", "source": "plate",
        "params": {
            "stepdown": 1.0,
            "top_z": { "reference": "fixed", "offset": 7.0 },
            "bottom_z": { "reference": "fixed", "offset": 6.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 },
            "tilt": { "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }
        }
    }))["operation"].as_str().expect("tilted clear Trace").to_owned();
    let gen_plain = c.ok("generate", json!({ "name": name }));
    let plain_ver = c.ok("verify", json!({ "name": name }));
    crate::common::status_word::assert_word(&gen_plain["generated"][0], &plain_ver);
    let original = saved_path(&mut c, &dir, &name);

    c.ok("set_operation_do_not_touch", json!({
        "operation": name, "clearance": 1.0, "picks": [{ "model": "tower", "id": guard_face }]
    }));
    let gen_protected = c.ok("generate", json!({ "name": name }));
    let clear = saved_path(&mut c, &dir, &name);
    assert_eq!(clear.moves, original.moves, "clear tilted Trace must keep its path");
    let ver = c.ok("verify", json!({ "name": name }));
    crate::common::status_word::assert_word(&gen_protected["generated"][0], &ver);
    assert!(
        !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
        "clear tilted Trace must have zero avoid_hit findings: {ver}"
    );

    // Pin that the same tower placement refuses if the tilt is removed or negated.
    for a_deg in [0.0, -5.0] {
        c.ok("edit_operation", json!({
            "name": name,
            "params": { "tilt": { "a_deg": a_deg, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } }
        }));
        let problem = c.refused("generate", json!({ "name": name }));
        assert!(
            problem.contains("tower face") && problem.contains("Do not touch"),
            "a_deg={a_deg} must refuse at [0.0, 59.5, 14.0]: {problem}"
        );
    }
    std::fs::remove_dir_all(dir).expect("remove tilted clear test files");
}

#[test]
fn trace_do_not_touch_with_turned_wcs_protects_and_passes_when_clear() {
    for (tag, deg, origin) in [
        ("trace_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("trace_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, plate_top, guard_face, _, _) = setup_plate_and_tower(tag);
        c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));
        let name = c.ok("add_operation", json!({
            "kind": "Trace", "tool": "SteppedMill",
            "params": {
                "stepdown": 1.0,
                "top_z": { "reference": "fixed", "offset": 10.0 },
                "bottom_z": { "reference": "fixed", "offset": 9.8 },
                "clearance_z": { "reference": "fixed", "offset": 50.0 },
                "retract_z": { "reference": "fixed", "offset": 45.0 }
            }
        }))["operation"].as_str().expect("Trace name").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": name, "picks": [{ "model": "plate", "id": plate_top }]
        }));
        c.ok("move_model", json!({ "name": "tower", "position": [61.1, 0.0, 14.0] }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": name, "clearance": 1.0, "picks": [{ "model": "tower", "id": guard_face }]
        }));
        let generated = c.ok("generate", json!({ "name": name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{tag}: {generated}");
        let ver = c.ok("verify", json!({ "name": name }));
        assert_eq!(ver["ok"], json!(true), "{tag}: {ver}");
        let nc = dir.join("trace_yaw.nc");
        let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));

        for (position, band) in [([60.9, 0.0, 14.0], "Holder"), ([52.9, 0.0, 1.0], "Shank")] {
            c.ok("move_model", json!({ "name": "tower", "position": position }));
            let problem = c.refused("generate", json!({ "name": name }));
            assert!(problem.contains("tower face") && problem.contains(band), "{tag}: {problem}");
            let bad_nc = dir.join("unsafe_yaw.nc");
            c.refused("post", json!({ "output": bad_nc, "post": "Fanuc" }));
            assert!(!bad_nc.exists());
        }
        std::fs::remove_dir_all(dir).expect("remove trace yaw test files");
    }
}
