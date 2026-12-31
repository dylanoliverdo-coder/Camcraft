//! #9870: a tilted operation on a control with no tool tip control. A post
//! that writes no G43.4 there must turn the positions with the part, or
//! refuse by name. The Doosan DNM post did neither: it turned the table to
//! A90 and kept the positions of the part that is not turned.
//! Provenance: our own tests over our own MCP contract; the job is the
//! issue's (a bar of diameter 22 on X, faced at A90), the expected
//! positions are plain rigid body geometry.
//!
//! Gate map: covers assets/posts/doosan-dnm.cps (tilt), app::posting.

use super::pivot_off_line::{calibrate, job, machine, posted, A_POSTS};
use super::{tmp_dir, Client};
use serde_json::{json, Value};
use std::path::Path;

/// The words of the Doosan DNM refusal.
const REFUSED: &str = "no tool tip control";

/// The other shipped mill posts, and why each writes no tilt on a lone A
/// without RTCP. Heidenhain Klartext takes no machine with a rotary, and
/// Mach4 turns the positions of an A and C trunnion only.
const REFUSALS: [(&str, &str); 13] = [
    ("Fanuc", "tilted move"),
    ("Doosan DNM", REFUSED),
    ("Mach4", "requires both A and C rotaries"),
    ("Siemens 840D", "tilted move"),
    ("Siemens 810M", "tilted move"),
    ("Heidenhain", "tilted move"),
    ("Heidenhain Klartext", "Heidenhain Klartext: unsupported or missing controller profile"),
    ("Mazak", "tilted move"),
    ("TinyG", "tilted move"),
    ("Makera Carvera", "tilted move"),
    ("RichAuto DSP A11", "rotary or tilted axis move"),
    ("Mach3", "tilted move"),
    ("Centroid CNC12 Mill", "rotary, tilted"),
];

/// The shipped Doosan DNM file with a stated nose distance and `rtcp` as
/// given (`null`: not stated).
fn dnm(dir: &Path, rtcp: Value) -> Value {
    machine(dir, "doosan-dnm", |m| {
        calibrate(&mut m["kinematics"]["default"]);
        if !rtcp.is_null() {
            m["controller"]["rtcp"] = rtcp.clone();
        }
    })
}

/// The job at A`a_deg` with the rotary brake codes that the post needs.
fn dnm_job(dir: &Path, rtcp: Value, a_deg: f64) -> Client {
    let mut c = job(dnm(dir, rtcp), a_deg);
    c.ok("select_post", json!({ "post": "Doosan DNM" }));
    c.ok("set_post_options", json!({ "script_options": { "rotaryClamp": "M10", "rotaryUnclamp": "M11" } }));
    c
}

#[test]
fn doosan_dnm_refuses_a_tilt_on_a_control_without_rtcp() {
    let dir = tmp_dir("tilt_without_rtcp_dnm");
    let nc = dir.join("out.nc");
    for a_deg in [90.0, -90.0] {
        let mut c = dnm_job(&dir, json!(false), a_deg);
        let why = posted(&mut c, &nc, "Doosan DNM", [0.0; 3]).expect_err("no G43.4 and no turned positions: refused");
        for text in [REFUSED, "Flat"] {
            assert!(why.contains(text), "A{a_deg}, {text}: {why}");
        }
    }
    // The half turn is the axis A0 B180 of the operation: the same words.
    let mut c = dnm_job(&dir, json!(false), 90.0);
    c.ok("edit_operation", json!({ "name": "Flat", "params": { "tilt": { "a_deg": 0.0, "b_deg": 180.0, "origin": [15.0, 0.0, -11.0] } } }));
    c.ok("generate", json!({}));
    let why = posted(&mut c, &nc, "Doosan DNM", [0.0; 3]).expect_err("half turn: refused");
    assert!(why.contains(REFUSED) && why.contains("operation Flat to B180."), "{why}");
    // Upright on the same machine: nothing turns, so it posts.
    let mut c = dnm_job(&dir, json!(false), 0.0);
    let up = posted(&mut c, &nc, "Doosan DNM", [0.0; 3]).expect("upright posts");
    assert!(!up.contains("G43.4"), "{up}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn doosan_dnm_posts_the_tilt_under_g43_4_on_a_control_with_rtcp() {
    let dir = tmp_dir("tilt_without_rtcp_dnm_tcp");
    let nc = dir.join("out.nc");
    let mut c = dnm_job(&dir, json!(true), 90.0);
    let stated = posted(&mut c, &nc, "Doosan DNM", [0.0; 3]).expect("rtcp true posts");
    let arm = stated.find("G43.4 H01").expect("G43.4 is armed");
    let a90 = stated.find("A90.").expect("A90 is written");
    assert!(arm < a90, "G43.4 comes before the first turn:\n{stated}");
    // A tilting machine that states nothing counts as one with RTCP.
    let mut c = dnm_job(&dir, Value::Null, 90.0);
    assert_eq!(posted(&mut c, &nc, "Doosan DNM", [0.0; 3]), Ok(stated));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_post_without_tool_tip_control_turns_the_positions_or_refuses() {
    let dir = tmp_dir("tilt_without_rtcp_posts");
    let nc = dir.join("out.nc");
    let mut wrong = Vec::new();
    // These turn the positions: the flat at Y-11 of the part is at Z11
    // after the turn to A90.
    for (stem, post) in A_POSTS {
        let without_rtcp = machine(&dir, stem, |m| {
            calibrate(&mut m["kinematics"]["default"]);
            m["controller"]["rtcp"] = json!(false);
        });
        let mut c = job(without_rtcp, 90.0);
        match posted(&mut c, &nc, post, [0.0; 3]) {
            Ok(g) if cuts_at_z11(&g) => {}
            got => wrong.push(format!("{post}: no cut at Z11: {got:?}")),
        }
    }
    // These write no tilt on a control without RTCP, and say why.
    for (post, reason) in REFUSALS {
        let mut c = job(machine(&dir, "linuxcnc-4axis", |m| m["controller"]["rtcp"] = json!(false)), 90.0);
        match posted(&mut c, &nc, post, [0.0; 3]) {
            Err(why) if why.contains(reason) => {}
            got => wrong.push(format!("{post}: {got:?}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// True when the program states Z11 and never the Y-11 of the part that is
/// not turned.
fn cuts_at_z11(program: &str) -> bool {
    let word = |l: &str, k: char| l.split_whitespace().find_map(|w| w.strip_prefix(k).and_then(|v| v.parse::<f64>().ok()));
    program.lines().any(|l| word(l, 'Z') == Some(11.0)) && !program.lines().any(|l| word(l, 'Y') == Some(-11.0))
}
