//! #5370: a Slot (straight and round floor) honors "Do not touch". Its
//! line is authored, so it is judged as a Trace is: the whole tool
//! (flutes, shank, holder) stays clear of every protected item by the
//! clearance on every cut, entry, link and plunge, or the slot is refused
//! naming the item and the post is blocked. A Slot with no protected item
//! keeps its toolpath bit for bit.
//! Provenance: original synthetic plate, tower and tool dimensions; our
//! own hand arithmetic below; no vendor material consulted.

use crate::do_not_touch_support::{Client, setup_plate_and_tower};
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{ChangeOperationKind, History};
use camcraft_app::operation::{AreaControls, OpType};
use camcraft_app::{model, operation, posting, project, world::new_world};
use serde_json::{Value, json};
use std::path::Path;

/// The SteppedMill's holder radius (28 mm holder) and the tower's half width.
const HOLDER_R: f64 = 14.0;
const TOWER_HALF: f64 = 6.0;
const TOWER_TOP: f64 = 24.0;
const CLEARANCE: f64 = 1.0;

/// A ball tool with the SteppedMill's shank and holder, for the round floor.
fn add_ball(c: &mut Client) {
    c.ok("add_tool", json!({ "catalog": "BN-0600", "name": "SteppedBall" }));
    c.ok("edit_tool", json!({ "name": "SteppedBall", "patch": {
        "diameter": 6.0, "flute_len": 15.0, "shank_d": 12.0, "shank_len": 12.0,
        "holder_d": 28.0, "holder_len": 20.0, "center_cutting": true
    } }));
}

/// A 2 mm deep slot along y = `y` from x = -30 to 30 on the plate top (Z10),
/// straight (8 wide) or with an R3 round floor (6 wide, the ball).
fn add_slot(c: &mut Client, y: f64, round: bool) -> String {
    let (tool, width, radius) = if round { ("SteppedBall", 6.0, 3.0) } else { ("SteppedMill", 8.0, 0.0) };
    c.ok("add_operation", json!({
        "kind": "Slot", "tool": tool,
        "params": {
            "a": [-30.0, y], "b": [30.0, y], "width": width, "floor_radius": radius,
            "stepdown": 1.0,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 8.0 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 }
        }
    }))["operation"].as_str().expect("Slot name").to_owned()
}

fn setup(tag: &str) -> (std::path::PathBuf, Client, Value) {
    let (dir, mut c, _, face, edge, _) = setup_plate_and_tower(tag);
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
    add_ball(&mut c);
    let picks = json!([{ "model": "tower", "id": face }, { "model": "tower", "id": edge }]);
    (dir, c, picks)
}

fn saved_path(c: &mut Client, dir: &Path, name: &str) -> Toolpath {
    let file = dir.join("slot.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the Slot with its cache");
    let entity = model::find_by_name(&w, name).expect("saved operation");
    model::toolpath_of(&w, &entity).expect("cached Slot").path
}

/// XY distance from `(x, y)` to the tower footprint at the origin.
fn tower_xy(x: f64, y: f64) -> f64 {
    let dx = (x.abs() - TOWER_HALF).max(0.0);
    let dy = (y.abs() - TOWER_HALF).max(0.0);
    dx.hypot(dy)
}

/// By hand, whole tool: wherever the tip is lower than the tower top plus
/// the clearance, the widest band (the holder) is at least the clearance
/// clear of the tower's footprint. Moves sampled every 0.1 mm.
fn assert_whole_tool_clear(path: &Toolpath) {
    for (i, m) in path.moves.iter().enumerate() {
        let d = m.to - m.from;
        let n = (d.dot(d).sqrt() / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let (x, y, z) = (m.from.x + d.x * t, m.from.y + d.y * t, m.from.z + d.z * t);
            if z < TOWER_TOP + CLEARANCE {
                let d = tower_xy(x, y);
                assert!(d >= HOLDER_R + CLEARANCE, "move {i} {m:?}: the holder is {d:.3} mm from the tower");
            }
        }
    }
}

#[test]
fn slot_beside_a_protected_tower_keeps_the_whole_tool_clear() {
    let (dir, mut c, picks) = setup("slot-clear");
    for round in [false, true] {
        // y = -25: the path stands 18 mm from the tower side, past the
        // 14 mm holder plus the 1 mm clearance.
        let name = add_slot(&mut c, -25.0, round);
        let gen_plain = c.ok("generate", json!({ "name": name }));
        // The plate is the finished part here and the Slot cuts 2 mm into it, so its own
        // findings hold the post (#6123): the row reads the word of verify, never "ok".
        let plain_ver = c.ok("verify", json!({ "name": name }));
        crate::common::status_word::assert_word(&gen_plain["generated"][0], &plain_ver);
        let original = saved_path(&mut c, &dir, &name);
        assert!(!original.moves.is_empty());
        c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": CLEARANCE, "picks": picks }));
        let got = c.ok("get_operation_do_not_touch", json!({ "operation": name }));
        assert_eq!(got["picks"].as_array().map(Vec::len), Some(2), "{got}");
        let gen_protected = c.ok("generate", json!({ "name": name }));
        let protected_ver = c.ok("verify", json!({ "name": name }));
        crate::common::status_word::assert_word(&gen_protected["generated"][0], &protected_ver);
        let clear = saved_path(&mut c, &dir, &name);
        assert_eq!(clear.moves, original.moves, "a clear Slot keeps its authored line (round {round})");
        assert_whole_tool_clear(&clear);
        let ver = c.ok("verify", json!({ "name": name }));
        assert!(
            !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
            "a clear Slot has no avoid_hit: {ver}"
        );
        c.ok("delete_operation", json!({ "name": name }));
    }
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn slot_that_cannot_keep_clear_is_refused_naming_the_item_and_the_post_is_blocked() {
    let (dir, mut c, picks) = setup("slot-refused");
    for round in [false, true] {
        // y = -13: the flutes pass 3 mm or more from the tower side, but
        // on the last pass the 12 mm shank starts at Z23, below the
        // tower top (Z24), and reaches y = -6 at most - the tower side.
        let name = add_slot(&mut c, -13.0, round);
        c.ok("generate", json!({ "name": name }));
        c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": CLEARANCE, "picks": picks }));
        let problem = c.refused("generate", json!({ "name": name }));
        assert!(problem.contains("Do not touch") && problem.contains("tower face"), "round {round}: {problem}");
        assert!(problem.contains("Slot"), "the refusal names the operation kind: {problem}");
        let file = dir.join("unsafe.nc");
        c.refused("post", json!({ "output": file, "post": "Fanuc" }));
        assert!(!file.exists(), "a refused Slot must never post");
        c.ok("delete_operation", json!({ "name": name }));
    }
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn live_post_check_catches_a_hand_edited_slot_hit() {
    let (dir, mut c, picks) = setup("slot-live");
    let name = add_slot(&mut c, -25.0, false);
    c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": CLEARANCE, "picks": picks }));
    c.ok("generate", json!({ "name": name }));
    let file = dir.join("slot.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the protected Slot");
    assert!(operation::avoid::live_avoid_problems(&w).is_empty(), "the clean Slot passes the live check");
    // Hand edit: the cached line moved 12 mm toward the tower (y = -13).
    let e = model::find_by_name(&w, &name).expect("Slot entity");
    let mut cache = model::toolpath_of(&w, &e).expect("cached Slot");
    for m in &mut cache.path.moves {
        m.from.y += 12.0;
        m.to.y += 12.0;
    }
    e.entity_view(&w).set(cache);
    let live = operation::avoid::live_avoid_problems(&w);
    assert!(live.iter().any(|why| why.contains(&name) && why.contains("tower face")), "{live:?}");
    let nc = dir.join("hand-edited.nc");
    let err = posting::post_setup(&w, &nc).expect_err("the hand-edited hit must block the post");
    assert!(err.contains("Do not touch"), "{err}");
    assert!(!nc.exists(), "a blocked post writes nothing");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

/// FNV-1a over each move's kind, endpoints, feed and arc.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for m in &path.moves {
        let s = format!("{:?}|{:?}|{:?}|{:?}|{:?};", m.kind, m.from, m.to, m.feed, m.arc);
        for b in s.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

#[test]
fn slot_without_protection_keeps_its_toolpath() {
    let (dir, mut c, _) = setup("slot-golden");
    // Pinned on main before #5370: the same moves, bit for bit.
    for (round, want) in [(false, 1_040_787_905_393_690_857_u64), (true, 15_511_877_547_116_585_306_u64)] {
        let name = add_slot(&mut c, -13.0, round);
        c.ok("generate", json!({ "name": name }));
        let path = saved_path(&mut c, &dir, &name);
        assert_eq!(digest(&path), want, "round {round}: {} moves", path.moves.len());
        c.ok("delete_operation", json!({ "name": name }));
    }
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn retyping_to_a_slot_keeps_the_protected_items() {
    let (dir, mut c, picks) = setup("slot-retype");
    let name = c.ok("add_operation", json!({ "kind": "2D Offset", "tool": "SteppedMill" }))["operation"]
        .as_str().expect("2D Offset name").to_owned();
    c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": CLEARANCE, "picks": picks }));
    let file = dir.join("retype.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the protected 2D Offset");
    let op = |w: &flecs_ecs::prelude::World| model::operation_of(w, &model::find_by_name(w, &name).expect("op")).expect("op");
    let before = op(&w).area.do_not_touch;
    assert!(!before.is_default());
    let mut h = History::default();
    h.execute(&w, ChangeOperationKind::new(&w, &name, OpType::Slot.ordinal()).expect("a protected op retypes to a Slot"));
    let slot = op(&w);
    assert_eq!(slot.params.kind(), OpType::Slot);
    assert_eq!(slot.area, AreaControls { do_not_touch: before.clone(), ..AreaControls::default() }, "only the protection rides");
    let why = ChangeOperationKind::new(&w, &name, OpType::TrochoidalSlot.ordinal()).err().expect("a Trochoidal slot takes no protection");
    assert!(why.to_string().contains("clear it on"), "{why}");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn slot_do_not_touch_with_turned_wcs_keeps_clear_and_refuses_hits() {
    for (tag, deg, origin) in [
        ("slot-yaw-pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("slot-yaw-neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, picks) = setup(tag);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));

        let clear = add_slot(&mut c, -25.0, false);
        c.ok("set_operation_do_not_touch", json!({ "operation": clear, "clearance": CLEARANCE, "picks": picks }));
        let generated = c.ok("generate", json!({ "name": clear }));
        // #6123: the row reads the word of verify (the Slot cuts into the finished plate).
        let gen_ver = c.ok("verify", json!({ "name": clear }));
        crate::common::status_word::assert_word(&generated["generated"][0], &gen_ver);
        assert_whole_tool_clear(&saved_path(&mut c, &dir, &clear));
        let ver = c.ok("verify", json!({ "name": clear }));
        assert!(
            !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
            "{tag}: clear Slot under turned WCS must have zero avoid_hit: {ver}"
        );

        let hit = add_slot(&mut c, -13.0, false);
        c.ok("set_operation_do_not_touch", json!({ "operation": hit, "clearance": CLEARANCE, "picks": picks }));
        let problem = c.refused("generate", json!({ "name": hit }));
        assert!(problem.contains("Do not touch") && problem.contains("tower face"), "{tag}: {problem}");
        let bad_nc = dir.join("unsafe_yaw.nc");
        c.refused("post", json!({ "output": bad_nc, "post": "Fanuc" }));
        assert!(!bad_nc.exists(), "{tag}: refused Slot must never post");

        std::fs::remove_dir_all(dir).expect("remove test files");
    }
}
