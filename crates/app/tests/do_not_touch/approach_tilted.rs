//! #5747 review (PR #5824): the opening traverse of a 3+2 (`Tilt`) path
//! against 'Do not touch'.
//! - A work-turning rotary whose post writes its words only after the X/Y
//!   traverse (no `rotariesBeforeTraverse`) can leave the work at any
//!   pose, so the protected item is read through every pose, as the posed
//!   first-traverse law (#3084) reads the work, not along the
//!   operation's own axis alone.
//! - A tilt origin off the WCS origin shifts the raw heights along the
//!   axis, so the refusal names the shortfall, not a Z height.
//!
//! Provenance: original synthetic plate, tower, tool and machine
//! dimensions; the machine is the posed suite's table A rig.

use super::do_not_touch_support::{Client, setup_plate_and_tower_on};
use camcraft_app::{operation, posting, project, world::new_world};
use serde_json::json;
use std::path::Path;

/// A on the table turns the work about X through the WCS origin; B rides
/// the head (`first_traverse_posed.rs`, `Rig::TableA`).
const TABLE_A: &str = r#"{
  "general": { "model": "TEST DNT POSED", "vendor": "Camcraft", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "crl", "name": "X", "type": "linear", "travel": { "min": -200.0, "max": 200.0 }, "parts": [
          { "id": "sld", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } } ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 300.0 }, "safe_retract": 0.0, "parts": [
          { "id": "rb", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": -120.0, "max": 120.0 }, "parts": [
            { "id": "hed", "name": "head", "type": "head", "spindle": { "min_speed": 50.0, "max_speed": 15000.0 } } ] } ] },
        { "id": "ra", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -120.0, "max": 120.0 } }
      ] }
    ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 },
    "A": { "coordinate": 3 }, "B": { "coordinate": 4 }
  } } },
  "tooling": { "number_of_tools": 24 }
}"#;

/// A tilted Face of the plate at `plate` with the tower's top protected
/// at `dnt` mm. Generation succeeds; returns the live 'Do not touch'
/// problems of the saved project.
fn tilted_face_problems(c: &mut Client, dir: &Path, tower_top: &str, clearance_z: f64, dnt: f64, tilt: serde_json::Value) -> Vec<String> {
    tilted_face_read(c, dir, tower_top, clearance_z, dnt, tilt, operation::avoid::live_avoid_problems)
}

/// [`tilted_face_problems`] read by `read` on the loaded project.
fn tilted_face_read(
    c: &mut Client,
    dir: &Path,
    tower_top: &str,
    clearance_z: f64,
    dnt: f64,
    tilt: serde_json::Value,
    read: impl Fn(&flecs_ecs::prelude::World) -> Vec<String>,
) -> Vec<String> {
    let added = c.ok("add_operation", json!({
        "kind": "Face",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 4.0,
            "cut_z": { "reference": "fixed", "offset": 20.0 },
            "clearance_z": { "reference": "fixed", "offset": clearance_z },
            "tilt": tilt
        }
    }));
    let op = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_do_not_touch", json!({ "operation": op, "clearance": dnt, "picks": [{ "model": "tower", "id": tower_top }] }));
    let generated = c.ok("generate", json!({ "name": op }));
    // #6123: the exact word ("unsafe" while its own warnings hold the post).
    let ver = c.ok("verify", json!({ "name": op }));
    crate::common::status_word::assert_word(&generated["generated"][0], &ver);
    let file = dir.join(format!("{op}.camproj"));
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("load the saved project");
    let problems = read(&w);
    c.ok("delete_operation", json!({ "name": op }));
    problems
}

#[test]
fn a_work_turning_table_reads_the_protected_item_through_every_pose() {
    // Stock y +-60, z 0..24: its top through every turn of A (about X)
    // is sqrt(60^2 + 24^2) = 64.62, under the 65 mm plane, so the posed
    // work law (#3084) lets the path generate. The tower moved to Y 50
    // reaches sqrt(56^2 + 24^2) = 60.93 there; with its 5 mm standoff it
    // needs 65.93. Along the A 5 axis alone it stands only about 28.8.
    let (dir, mut c, _plate, tower_top, _edge, _vert) = setup_plate_and_tower_on("approach_posed", [30.0, 20.0, 70.0, 60.0]);
    c.ok("move_model", json!({ "name": "tower", "position": [0.0, 50.0, 0.0] }));
    let mch = dir.join("table-a.mch");
    std::fs::write(&mch, TABLE_A).expect("write machine");
    c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    let tilt = json!({ "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] });
    let problems = tilted_face_problems(&mut c, &dir, &tower_top, 65.0, 5.0, tilt.clone());
    assert!(
        problems.iter().any(|p| p.contains("opening traverse") && p.contains("tower") && p.contains("every pose")),
        "the turned tower top must refuse the post by name: {problems:?}"
    );
    // A plane over the turned top and its standoff posts.
    let problems = tilted_face_problems(&mut c, &dir, &tower_top, 66.5, 5.0, tilt);
    assert!(!problems.iter().any(|p| p.contains("opening traverse")), "{problems:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_explicit_script_that_does_not_turn_the_rotaries_first_reads_every_pose() {
    // The posed rig of the test above, mounted with the Haas post, which
    // declares rotariesBeforeTraverse: the live read judges the A 5 axis
    // alone. Posted through an explicit Fanuc script, which does not
    // declare it, the work can stand at any pose again (#760, #1174).
    let (dir, mut c, _plate, tower_top, _edge, _vert) = setup_plate_and_tower_on("approach_explicit", [30.0, 20.0, 70.0, 60.0]);
    c.ok("move_model", json!({ "name": "tower", "position": [0.0, 50.0, 0.0] }));
    let mch = dir.join("table-a.mch");
    std::fs::write(&mch, TABLE_A).expect("write machine");
    c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    c.ok("select_post", json!({ "post": "Haas" }));
    let tilt = json!({ "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] });
    let mounted = tilted_face_problems(&mut c, &dir, &tower_top, 65.0, 5.0, tilt.clone());
    assert!(!mounted.iter().any(|p| p.contains("opening traverse")), "the Haas order reads the own pose: {mounted:?}");
    let by = |post: &'static str| {
        let text = posting::builtin_post_text(post).expect("shipped post").to_owned();
        move |w: &flecs_ecs::prelude::World| operation::avoid::script_avoid_problems(w, &|_| Some(text.clone()))
    };
    let fanuc = tilted_face_read(&mut c, &dir, &tower_top, 65.0, 5.0, tilt.clone(), by("Fanuc"));
    assert!(
        fanuc.iter().any(|p| p.contains("opening traverse") && p.contains("tower") && p.contains("every pose")),
        "an explicit script that turns the rotaries after the traverse must refuse by name: {fanuc:?}"
    );
    let haas = tilted_face_read(&mut c, &dir, &tower_top, 65.0, 5.0, tilt, by("Haas"));
    assert!(haas.is_empty(), "the mounted script's own order adds nothing: {haas:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shortfall that a refusal names (`by at least <mm> mm`).
fn shortfall(problems: &[String]) -> Option<f64> {
    let p = problems.iter().find(|p| p.contains("opening traverse"))?;
    let rest = p.split("raise the clearance height by at least ").nth(1)?;
    rest.split(' ').next()?.parse().ok()
}

#[test]
fn a_tilt_origin_off_the_wcs_names_the_shortfall_not_a_shifted_z() {
    // A 10 about origin (0, 40, 20): the raw height along the axis is the
    // user's clearance - 20 + (0, 40, 20) . axis = clearance - 7.25, so a
    // Z printed from it is 7.25 under the user's own value.
    let (dir, mut c, _plate, tower_top, _edge, _vert) = setup_plate_and_tower_on("approach_origin", [50.0, 20.0, 90.0, 60.0]);
    let tilt = json!({ "a_deg": 10.0, "b_deg": 0.0, "origin": [0.0, 40.0, 20.0] });
    let problems = tilted_face_problems(&mut c, &dir, &tower_top, 48.0, 20.0, tilt.clone());
    assert!(problems.iter().all(|p| !p.contains("at least Z")), "a tilted refusal names no shifted Z: {problems:?}");
    let short = shortfall(&problems).unwrap_or_else(|| panic!("the refusal must name the shortfall: {problems:?}"));
    // Tower corner (-6, 24) along (0, -sin 10, cos 10) is 24.68; + 20 = 44.68
    // against 48 - 7.25 = 40.75: 3.93 short.
    assert!((short - 3.93).abs() < 0.01, "{short} {problems:?}");
    // The named shortfall is the user's own fix: just over it posts, just under refuses.
    let over = tilted_face_problems(&mut c, &dir, &tower_top, 48.0 + short + 0.01, 20.0, tilt.clone());
    assert!(!over.iter().any(|p| p.contains("opening traverse")), "{over:?}");
    let under = tilted_face_problems(&mut c, &dir, &tower_top, 48.0 + short - 0.1, 20.0, tilt);
    assert!(under.iter().any(|p| p.contains("opening traverse")), "{under:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
