//! #6869: "Do not touch" under a Z-rotated WCS for 2D Pocket, 2D Offset, and 3D Pocket.
//! Provenance: original synthetic plate, tower, and stepped tool fixtures; no vendor material consulted.

use super::do_not_touch_support::setup_plate_and_tower;
use super::nc_waypoints;
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use serde_json::json;

fn assert_nc_clears_tower_box(nc_path: &std::path::Path, origin: [f64; 3], req: f64, bounds: ([f64; 3], [f64; 3])) {
    let txt = std::fs::read_to_string(nc_path).expect("read nc");
    let pts = nc_waypoints(&txt);
    assert!(!pts.is_empty(), "expected NC waypoints in {}", nc_path.display());
    let ([x0, y0, z0], [x1, y1, z1]) = bounds;
    let bands = [("flute", 3.0, 0.0, 15.0), ("shank", 6.0, 15.0, 27.0), ("holder", 14.0, 27.0, 47.0)];
    for raw in pts {
        let p = [raw[0] + origin[0], raw[1] + origin[1], raw[2] + origin[2]];
        let dx = if p[0] < x0 { x0 - p[0] } else if p[0] > x1 { p[0] - x1 } else { 0.0 };
        let dy = if p[1] < y0 { y0 - p[1] } else if p[1] > y1 { p[1] - y1 } else { 0.0 };
        let xy = dx.hypot(dy);
        for (name, r, lo, hi) in bands {
            let dz = (z0 - (p[2] + hi)).max(p[2] + lo - z1).max(0.0);
            let gap = (xy - r).max(0.0).hypot(dz);
            assert!(gap >= req - 0.02, "{name} came within {gap:.3} mm of tower at setup {p:?}");
        }
    }
}

#[test]
fn pocket2d_do_not_touch_with_turned_wcs_keeps_full_tool_clear() {
    for (tag, deg, origin) in [
        ("pocket2d_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("pocket2d_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower(tag);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));
        let op_name = c.ok("add_operation", json!({
            "kind": "2D Pocket",
            "tool": "SteppedMill",
            "params": {
                "stepover": 2.5,
                "stepdown": 7.0,
                "stock_to_leave": 0.5,
                "strategy": "waterline",
                "entry": "helix",
                "helix_radius": 1.5,
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 10.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("op name").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": op_name,
            "picks": [{ "model": "plate", "id": plate_top }]
        }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": op_name,
            "clearance": 1.5,
            "picks": [
                { "model": "tower", "id": tower_top_face },
                { "model": "tower", "id": tower_edge }
            ]
        }));

        let generated = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{tag}: {generated}");
        let ver = c.ok("verify", json!({}));
        assert_eq!(ver["ok"], json!(true), "{tag}: {ver}");
        assert!(
            !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| matches!(f["kind"].as_str(), Some("avoid_hit" | "gouge")))),
            "{tag}: Pocket under turned WCS must have zero avoid_hit or gouge findings: {ver}"
        );

        let proj = dir.join("pocket_yaw.camproj");
        c.ok("save_project", json!({ "path": proj.display().to_string() }));
        let w = new_world();
        project::load(&w, &proj).expect("reload saved pocket project");
        let live = operation::avoid::live_avoid_problems(&w);
        assert!(live.is_empty(), "{tag}: clean saved pocket has no live avoid problems: {live:?}");
        let op_ent = model::find_by_name(&w, &op_name).expect("op entity");
        let cache = model::toolpath_of(&w, &op_ent).expect("cached pocket toolpath");
        assert!(
            !cache.path.notes.iter().any(|n| n.contains("violated")),
            "{tag}: unexpected violation note: {:?}",
            cache.path.notes
        );

        let nc = dir.join("pocket_yaw.nc");
        let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        // Zigzag + ramp under the same turned WCS also clears the tower and posts cleanly.
        c.ok("edit_operation", json!({
            "name": op_name,
            "params": { "strategy": "zigzag", "entry": "ramp" }
        }));
        let zg = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(zg["generated"][0]["status"], json!("ok"), "{tag} zigzag: {zg}");
        let zv = c.ok("verify", json!({}));
        assert_eq!(zv["ok"], json!(true), "{tag} zigzag: {zv}");
        let nc_zz = dir.join("pocket_yaw_zz.nc");
        let zp = c.ok("post", json!({ "output": nc_zz.display().to_string(), "post": "Fanuc" }));
        assert!(zp["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_zz, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn offset2d_and_pocket3d_do_not_touch_with_turned_wcs_keep_full_tool_clear() {
    for (tag, deg, origin) in [
        ("other_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("other_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower(tag);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));

        let offset_op = c.ok("add_operation", json!({
            "kind": "2D Offset",
            "tool": "SteppedMill",
            "params": {
                "stepover": 2.5,
                "stepdown": 7.0,
                "stock_to_leave": 0.5,
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 10.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("offset op").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": offset_op,
            "picks": [{ "model": "plate", "id": plate_top }]
        }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": offset_op,
            "clearance": 1.5,
            "picks": [
                { "model": "tower", "id": tower_top_face },
                { "model": "tower", "id": tower_edge }
            ]
        }));
        let og = c.ok("generate", json!({ "name": offset_op }));
        assert_eq!(og["generated"][0]["status"], json!("ok"), "{tag} offset2d: {og}");
        let ov = c.ok("verify", json!({ "name": offset_op }));
        assert_eq!(ov["ok"], json!(true), "{tag} offset2d: {ov}");
        let nc_off = dir.join("offset_yaw.nc");
        let op_post = c.ok("post", json!({ "output": nc_off.display().to_string(), "post": "Fanuc" }));
        assert!(op_post["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_off, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        c.ok("delete_operation", json!({ "name": offset_op }));

        let p3_op = c.ok("add_operation", json!({
            "kind": "3D Pocket",
            "tool": "SteppedMill",
            "source": "plate",
            "params": {
                "stepover": 2.8,
                "stepdown": 6.0,
                "stock_to_leave": 0.5,
                "strategy": "waterline",
                "entry": "helix",
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 12.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("pocket3d op").to_owned();
        c.ok("set_operation_do_not_touch", json!({
            "operation": p3_op,
            "clearance": 1.0,
            "picks": [{ "model": "tower", "id": tower_top_face }]
        }));
        let p3g = c.ok("generate", json!({ "name": p3_op }));
        assert_eq!(p3g["generated"][0]["status"], json!("ok"), "{tag} pocket3d: {p3g}");
        let p3v = c.ok("verify", json!({ "name": p3_op }));
        assert_eq!(p3v["ok"], json!(true), "{tag} pocket3d: {p3v}");
        let nc_p3 = dir.join("pocket3d_yaw.nc");
        let p3_post = c.ok("post", json!({ "output": nc_p3.display().to_string(), "post": "Fanuc" }));
        assert!(p3_post["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_p3, origin, 1.5, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        // Trochoidal slot does not support 'Do not touch' under a turned WCS either.
        let tslot = c.ok("add_operation", json!({ "kind": "Trochoidal slot", "tool": "SteppedMill" }))["operation"]
            .as_str()
            .expect("trochoidal slot")
            .to_owned();
        let unsup = c.refused("set_operation_do_not_touch", json!({
            "operation": tslot,
            "picks": [{ "model": "tower", "id": tower_top_face }]
        }));
        assert!(unsup.contains("Trochoidal"), "{tag}: {unsup}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
