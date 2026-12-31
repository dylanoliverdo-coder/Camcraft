//! #6869: "Do not touch" protection for Engrave operations under a Z-rotated WCS.
//! Provenance: original synthetic box/tower fixtures extending #3349 (`do_not_touch_engrave.rs`);
//! no vendor material consulted.

use super::{box_facets, top_face_id};
use super::do_not_touch_support::{Client, tmp_dir, write_box_stl};
use camcraft_app::verify::{AVOID_VERIFY_TOL, AvoidItem, AvoidSpec, Cutter};
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use serde_json::json;

#[test]
fn engrave_do_not_touch_with_turned_wcs_keeps_full_tool_clear() {
    for (tag, deg, origin) in [
        ("engrave_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("engrave_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let dir = tmp_dir(tag);
        let left_stl = dir.join("left.stl");
        let right_stl = dir.join("right.stl");
        let tower_stl = dir.join("tower.stl");
        let ledge_stl = dir.join("ledge.stl");
        write_box_stl(&left_stl, -28.0, -12.0, 0.0, -12.0, 12.0, 24.0);
        write_box_stl(&right_stl, 12.0, -12.0, 0.0, 28.0, 12.0, 24.0);
        write_box_stl(&tower_stl, -6.0, -8.0, 0.0, 14.0, 8.0, 24.0);
        write_box_stl(&ledge_stl, 34.0, -5.0, 0.0, 42.0, 5.0, 24.0);

        let mut c = Client::new();
        c.ok("import_model", json!({ "path": left_stl.display().to_string(), "name": "left" }));
        c.ok("import_model", json!({ "path": right_stl.display().to_string(), "name": "right" }));
        c.ok("import_model", json!({ "path": tower_stl.display().to_string(), "name": "tower" }));
        c.ok("import_model", json!({ "path": ledge_stl.display().to_string(), "name": "ledge" }));
        c.ok("set_stock", json!({ "box": { "dx": 90.0, "dy": 40.0, "dz": 24.0 } }));
        c.ok("add_tool", json!({ "catalog": "EM-0400-2FL", "name": "SteppedMill" }));
        c.ok("edit_tool", json!({
            "name": "SteppedMill",
            "patch": {
                "diameter": 6.0,
                "flute_len": 15.0,
                "shank_d": 12.0,
                "shank_len": 12.0,
                "holder_d": 28.0,
                "holder_len": 20.0,
                "center_cutting": true
            }
        }));
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));

        let left_top = top_face_id(&mut c, "left", 24.0);
        let right_top = top_face_id(&mut c, "right", 24.0);
        let tower_top = top_face_id(&mut c, "tower", 24.0);
        let tower_edge = c.ok("list_features", json!({ "model": "tower", "kinds": ["chains"] }))["chains"][0]["id"]
            .as_str()
            .expect("chain")
            .to_owned();
        let ledge_top = top_face_id(&mut c, "ledge", 24.0);

        let op_name = c.ok("add_operation", json!({
            "kind": "Engrave",
            "tool": "SteppedMill",
            "params": {
                "stepdown": 5.0,
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 23.7 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 25.0 }
            }
        }))["operation"].as_str().expect("op").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": op_name,
            "picks": [
                { "model": "left", "id": left_top },
                { "model": "right", "id": right_top }
            ]
        }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": op_name,
            "clearance": 2.0,
            "picks": [
                { "model": "tower", "id": tower_top },
                { "model": "tower", "id": tower_edge },
                { "model": "ledge", "id": ledge_top }
            ]
        }));

        let generated = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{tag}: {generated}");
        let ver = c.ok("verify", json!({ "name": op_name }));
        assert_eq!(ver["ok"], json!(true), "{tag}: {ver}");
        let nc = dir.join("engrave_yaw.nc");
        let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));

        let proj = dir.join("engrave_yaw.camproj");
        c.ok("save_project", json!({ "path": proj.display().to_string() }));
        let world = new_world();
        project::load(&world, &proj).expect("reload");
        assert!(operation::avoid::live_avoid_problems(&world).is_empty(), "{tag}: live problems");
        let op_ent = model::find_by_name(&world, &op_name).expect("op");
        let cached = model::toolpath_of(&world, &op_ent).expect("cached");
        let tool_ent = model::find_by_name(&world, "SteppedMill").expect("tool");
        let tool = model::tool_of(&world, &tool_ent).expect("tool def");
        let spec = AvoidSpec {
            items: vec![
                AvoidItem { label: "tower".into(), tris: box_facets([-6.0, -8.0, 0.0], [14.0, 8.0, 24.0]), edges: vec![] },
                AvoidItem { label: "ledge".into(), tris: box_facets([34.0, -5.0, 0.0], [42.0, 5.0, 24.0]), edges: vec![] },
            ],
            cutter: Cutter::of(&tool),
            clearance: 2.0,
        };
        let hits = spec.hits_named(&cached.path, AVOID_VERIFY_TOL).expect("hits_named");
        assert!(hits.is_empty(), "{tag}: world-space avoid hits: {hits:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
