//! #3344: "Do not touch" protection for picked open and DXF sketch 2D Contour modes.
//! Provenance: our own integration pins extending #2055 (`do_not_touch.rs`) to 2D Contour;
//! no vendor material consulted.

use super::{finding_kinds, pick_each_chain, reach_the_plate};
use crate::do_not_touch_support::setup_plate_and_tower;
use serde_json::json;

#[test]
fn contour_modes_picked_open_and_dxf_sketch_stay_clear() {
    let (dir, mut c, plate_top, tower_top_face, _tower_edge, _vert) = setup_plate_and_tower("contour_modes");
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

    // 1) Picked open edge run on part + Do not touch.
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

    // 2) Contour riding an open boundary + Do not touch.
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

    // 3) DXF sketch Contour + Do not touch (sketch sits on stock top at Z=24; protected tower at [44, 0, 0]).
    let dxf_path = dir.join("profile.dxf");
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
    // The plain sketch path already has crossing and gouge findings on main
    // (the open line crosses the closed square). Protection must add none.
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
