//! #6123: the replies of `set_operation_do_not_touch` state the status word
//! of `get_job`: a current path the post refuses never reads "ok", a call
//! that changes nothing answers with the live word, and a call that changes
//! the protection reads "stale".
//! Provenance: our own status rules; no HSMWorks material involved.
//! Gate map: app::mcp (do_not_touch), app::operation (post_hold).

#[allow(dead_code)]
#[path = "../do_not_touch_support/mod.rs"]
mod support;

use support::{Client, setup_plate_and_tower};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use serde_json::{Value, json};

/// A generated Face "F1" on the plate, protecting the tower's top face, optionally with a
/// gouge finding (`Some(true)`) or a review note (`Some(false)`) on its current path.
/// Returns the client and the arguments of the protection that the path was made with.
fn face_job(tag: &str, held: Option<bool>) -> (Client, Value) {
    let (dir, mut c, _top, tower_face, _edge, _vert) = setup_plate_and_tower(tag);
    c.ok("add_operation", json!({
        "kind": "Face", "tool": "SteppedMill", "source": "plate", "name": "F1",
        "params": { "stepover": 4.0,
            "cut_z": { "reference": "fixed", "offset": 20.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 } }
    }));
    let protect = json!({ "operation": "F1", "clearance": 1.5, "picks": [{ "model": "tower", "id": tower_face }] });
    c.ok("set_operation_do_not_touch", protect.clone());
    c.ok("generate", json!({ "name": "F1" }));
    if let Some(gouge) = held {
        let path = dir.join("held.camproj");
        let args = json!({ "path": path.display().to_string() });
        c.ok("save_project", args.clone());
        let w = new_world();
        project::load(&w, &path).expect("load the generated job");
        let e = model::find_by_name(&w, "F1").expect("the operation");
        if gouge {
            let mut cache = model::toolpath_of(&w, &e).expect("stored path");
            cache.warnings.push(Warning::Gouge { at: 0 });
            e.entity_view(&w).set(cache);
        } else {
            let mut meta = model::operation_meta_of(&w, &e);
            meta.needs_review.push("Confirm the face".into());
            e.entity_view(&w).set(meta);
        }
        project::save(&w, &path).expect("save the held job");
        c.ok("open_project", args);
    }
    (c, protect)
}

fn row(job: &Value) -> &Value {
    job["operations"].as_array().and_then(|o| o.iter().find(|r| r["key"] == "F1" || r["name"] == "F1")).expect("F1 row")
}

#[test]
fn an_unchanged_call_answers_the_live_word_and_never_ok_for_a_held_path() {
    for (tag, held, word) in [("dnt-word-gouge", Some(true), "unsafe"), ("dnt-word-review", Some(false), "needs_review"), ("dnt-word-clean", None, "ok")] {
        let (mut c, protect) = face_job(tag, held);
        let job = c.ok("get_job", json!({}));
        assert_eq!(row(&job)["status"], word, "get_job: {job}");
        let reply = c.ok("set_operation_do_not_touch", protect);
        assert_eq!(reply["status"], word, "the unchanged call: {reply}");
    }
}

#[test]
fn a_call_that_changes_the_protection_reads_stale_not_the_old_word() {
    let (mut c, mut protect) = face_job("dnt-word-changed", Some(true));
    protect["clearance"] = json!(2.5);
    let reply = c.ok("set_operation_do_not_touch", protect);
    assert_eq!(reply["status"], "stale", "{reply}");
    assert!(reply.get("skipped").is_none(), "{reply}");
    let job = c.ok("get_job", json!({}));
    assert_eq!(row(&job)["status"], "stale", "{job}");
}
