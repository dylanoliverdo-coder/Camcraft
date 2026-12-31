//! #6869: "Do not touch" protection for 2D Contour under a Z-rotated WCS.
//! Provenance: our own integration pins extending #3344 (`contour.rs`) to turned setups;
//! no vendor material consulted.

use super::{assert_contour_nc_clears_box, finding_kinds, pick_each_chain, reach_the_plate};
use crate::do_not_touch_support::setup_plate_and_tower;
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use serde_json::json;

#[test]
fn contour_do_not_touch_with_turned_wcs_keeps_full_tool_clear() {
    for (tag, deg, origin) in [
        ("contour_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("contour_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, _plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower(tag);
        reach_the_plate(&mut c);
        c.ok("move_model", json!({ "name": "tower", "position": [44.0, 0.0, 0.0] }));
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));

        let op_name = c.ok("add_operation", json!({
            "kind": "2D Contour",
            "tool": "SteppedMill",
            "source": "plate",
            "params": {
                "stock_to_leave": 0.5,
                "stepdown": 5.0,
                "top_z": { "reference": "fixed", "offset": 10.0 },
                "bottom_z": { "reference": "fixed", "offset": 5.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 },
                "lead": { "linear": null, "arc": { "radius": 4.0 } }
            }
        }))["operation"].as_str().expect("op name").to_owned();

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
            "{tag}: Contour under turned WCS must have zero avoid_hit or gouge findings: {ver}"
        );

        let proj = dir.join("contour_yaw.camproj");
        c.ok("save_project", json!({ "path": proj.display().to_string() }));
        let w = new_world();
        project::load(&w, &proj).expect("reload saved contour project");
        let live = operation::avoid::live_avoid_problems(&w);
        assert!(live.is_empty(), "{tag}: clean saved contour has no live avoid problems: {live:?}");
        let op_ent = model::find_by_name(&w, &op_name).expect("op entity");
        let cache = model::toolpath_of(&w, &op_ent).expect("cached contour toolpath");
        assert!(
            cache.path.notes.iter().any(|n| n.contains("remaining path stays clear")),
            "{tag}: expected trimmed Contour note: {:?}",
            cache.path.notes
        );
        assert!(
            !cache.path.notes.iter().any(|n| n.contains("violated")),
            "{tag}: 'remaining path stays clear' must never coexist with 'violated': {:?}",
            cache.path.notes
        );

        let nc = dir.join("contour_yaw.nc");
        let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
        assert_contour_nc_clears_box(
            &nc,
            2.0,
            (
                [38.0 - origin[0], -6.0 - origin[1], 0.0 - origin[2]],
                [50.0 - origin[0], 6.0 - origin[1], 24.0 - origin[2]],
            ),
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn contour_modes_picked_open_and_dxf_sketch_with_turned_wcs_stay_clear() {
    let (dir, mut c, plate_top, tower_top_face, _tower_edge, _vert) = setup_plate_and_tower("contour_modes_yaw");
    reach_the_plate(&mut c);
    let plate_chains = c.ok("list_features", json!({ "model": "plate", "kinds": ["chains"] }));
    let east_edge = plate_chains["chains"]
        .as_array()
        .expect("plate chains")
        .iter()
        .find(|ch| {
            ch["bounds"]["min"][0].as_f64().is_some_and(|x| (x - 40.0).abs() < 1e-3)
                && ch["bounds"]["max"][0].as_f64().is_some_and(|x| (x - 40.0).abs() < 1e-3)
                && ch["bounds"]["min"][2].as_f64().is_some_and(|z| (z - 10.0).abs() < 1e-3)
        })
        .expect("east top edge on plate")["id"]
        .as_str()
        .expect("chain id")
        .to_owned();

    c.ok("move_model", json!({ "name": "tower", "position": [44.0, 0.0, 0.0] }));
    let origin = [25.0, -15.0, 0.0];
    let half = 15.0_f64.to_radians();
    c.ok("set_wcs", json!({
        "origin": origin,
        "rotation": [0.0, 0.0, half.sin(), half.cos()]
    }));

    // 1) Picked open edge run on part + Do not touch under turned WCS.
    let run_op = c.ok("add_operation", json!({
        "kind": "2D Contour",
        "tool": "SteppedMill",
        "params": {
            "stepdown": 5.0,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 5.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("run_op").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": run_op,
        "picks": [{ "model": "plate", "id": east_edge }]
    }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": run_op,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let rgen = c.ok("generate", json!({ "name": run_op }));
    assert_eq!(rgen["generated"][0]["status"], json!("ok"), "{rgen}");
    let rver = c.ok("verify", json!({ "name": run_op }));
    assert_eq!(rver["ok"], json!(true), "{rver}");

    // 2) Contour riding an open boundary + Do not touch under turned WCS.
    let open_op = c.ok("add_operation", json!({
        "kind": "2D Contour",
        "tool": "SteppedMill",
        "params": {
            "stepdown": 5.0,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 5.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("open_op").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": open_op,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    c.ok("set_operation_area", json!({
        "operation": open_op,
        "area": { "open": { "picks": [{ "model": "plate", "id": east_edge }], "side": "outside" } }
    }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": open_op,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let ogen = c.ok("generate", json!({ "name": open_op }));
    assert_eq!(ogen["generated"][0]["status"], json!("ok"), "{ogen}");
    let over = c.ok("verify", json!({ "name": open_op }));
    assert_eq!(over["ok"], json!(true), "{over}");

    // 3) DXF sketch Contour + Do not touch under turned WCS.
    let dxf_path = dir.join("profile_yaw.dxf");
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-30\n20\n-30\n10\n30\n20\n-30\n10\n30\n20\n30\n10\n-30\n20\n30\n\
               0\nLINE\n8\nopen\n10\n-20\n20\n0\n11\n45\n21\n0\n\
               0\nENDSEC\n0\nEOF\n";
    std::fs::write(&dxf_path, dxf).expect("write dxf");
    c.ok("import_dxf", json!({ "path": dxf_path.display().to_string(), "name": "sk" }));
    let sk_op = c.ok("add_operation", json!({
        "kind": "2D Contour",
        "tool": "SteppedMill",
        "source": "sk",
        "params": {
            "stepdown": 2.0,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 20.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 28.0 }
        }
    }))["operation"].as_str().expect("sk_op").to_owned();
    pick_each_chain(&mut c, &sk_op);
    c.ok("generate", json!({ "name": sk_op }));
    let plain = finding_kinds(&c.ok("verify", json!({ "name": sk_op })));
    c.ok("set_operation_do_not_touch", json!({
        "operation": sk_op,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let sgen = c.ok("generate", json!({ "name": sk_op }));
    let sver = c.ok("verify", json!({ "name": sk_op }));
    crate::common::status_word::assert_word(&sgen["generated"][0], &sver);
    assert!(finding_kinds(&sver).is_subset(&plain), "protection added a finding: {sver}");
    assert!(!finding_kinds(&sver).contains("avoid_hit"), "sketch Contour must have zero avoid_hit findings: {sver}");

    let _ = std::fs::remove_dir_all(&dir);
}
