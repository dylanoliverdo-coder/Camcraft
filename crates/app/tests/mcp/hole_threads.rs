//! #6374 (S4): `detect_holes` names the modeled threads of the model. The
//! interface plate holds two M8x1.25 threads, each cut by a counterbore
//! (class B2). The hole on each thread axis carries the name and the state,
//! the answer has a `threads` list, and nothing is dropped: the holes, the
//! groups and the suggestions are those of a model with no record, and a
//! thread mill can still be made on the hole group (the owner's rule for S4).
//! The tests that generate use the small thread plate (#9506): one clean
//! M6x1 and one clean M8x1.25 in a 5 mm plate, in seconds and not in minutes.
//! Provenance: our own pins; the two plates are the repo's own fixtures.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use crate::Client;
use serde_json::{Value, json};

const PLATE: &str = "plate/interface_plate_y.step";
/// M6x1 at x 10, M8x1.25 at x 26 and a plain 6.8 mm hole at x 42, all at y 12.
const SMALL: &str = "plate/thread_plate.step";
const M8_X: [f64; 2] = [6.05701265953979, 38.0570126595398];

fn fixture(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel);
    p.display().to_string()
}

fn holes_of(d: &Value) -> Vec<(usize, usize, Value)> {
    let mut out = Vec::new();
    for (gi, g) in d["groups"].as_array().expect("groups").iter().enumerate() {
        for (hi, h) in g["holes"].as_array().expect("holes").iter().enumerate() {
            out.push((gi, hi, h.clone()));
        }
    }
    out
}

#[test]
fn the_plate_names_its_two_threads_on_the_holes_that_hold_them() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(PLATE), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("complete"), "{d}");
    assert_eq!(d["hole_count"], json!(14), "nothing is dropped: {d}");
    let threads = d["threads"].as_array().expect("threads");
    assert_eq!(threads.len(), 2, "{d}");
    for (t, x) in threads.iter().zip(M8_X) {
        assert_eq!(t["label"], json!("M8x1.25"), "{t}");
        assert_eq!(t["state"], json!("not_replaceable"), "{t}");
        assert_eq!(t["cause"], json!("cut by another feature"), "{t}");
        assert_eq!(t["replaced"], json!(false), "{t}");
        assert!((t["xy"][0].as_f64().expect("x") - x).abs() < 0.01, "{t}");
        assert_eq!(t["holes"].as_array().map(Vec::len), Some(1), "one hole sits on the axis: {t}");
    }
    let tagged: Vec<_> = holes_of(&d).into_iter().filter(|(_, _, h)| h.get("modeled_thread").is_some()).collect();
    assert_eq!(tagged.len(), 2, "exactly the two holes on the thread axes carry a name: {d}");
    for (_, _, h) in &tagged {
        let m = &h["modeled_thread"];
        assert_eq!((m["label"].as_str(), m["replaced"].as_bool()), (Some("M8x1.25"), Some(false)), "{h}");
        assert!(m["note"].as_str().is_some_and(|n| n.contains("not replaced")), "{h}");
        assert!(M8_X.iter().any(|x| (h["xy"][0].as_f64().expect("x") - x).abs() < 0.01), "{h}");
    }
    // Today the thread hole reads as a through hole (its counterbore and bore);
    // S4 changes no group, so a change of this word is a change of detection.
    let gi = tagged[0].0;
    assert_eq!(d["groups"][gi]["hole_type"], json!("through"), "the hole stays in the group it was in: {d}");
    let dia = d["groups"][gi]["diameter"].as_f64().expect("diameter");
    assert!((dia - 6.7795).abs() < 0.01, "the thread hole is read at the thread minor, 6.7795 mm within 0.01: {dia}");
}

#[test]
fn a_thread_mill_can_still_be_made_on_the_hole_group_of_a_modeled_thread() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(SMALL), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    let gi = m8_group(&d);
    // The group of the hole on the interface plate is pinned in the first test.
    assert_eq!(d["groups"][gi]["hole_type"], json!("counterbored"), "the hole stays in the group it was in: {d}");
    let dia = d["groups"][gi]["diameter"].as_f64().expect("diameter");
    assert!((dia - 6.647).abs() < 0.01, "the thread hole is read at the thread minor, 6.647 mm within 0.01: {dia}");
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "DR-0680" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    // The usual order: a drill opens the hole, then the thread mill cuts it.
    let drill = c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    assert_eq!(drill["created"][0]["kind"], json!("Drill"), "{drill}");
    let made = c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    let created = &made["created"][0];
    assert_eq!(created["kind"], json!("Thread"), "{made}");
    assert_eq!(created["hole_type"], json!("counterbored"), "{made}");
    assert_eq!(created["holes"], d["groups"][gi]["count"], "{made}");
    // What the generator and the check say. No check is changed by S4: the
    // modeled crests make the thread mill read unsafe until the replace slice.
    let (err, generated) = c.call("generate", json!({}));
    assert!(!err, "{generated}");
    let rows = generated["generated"].as_array().expect("generated");
    let status = |name: &str| rows.iter().find(|r| r["name"] == json!(name)).map(|r| r["status"].clone());
    assert_eq!(status("Open"), Some(json!("ok")), "{generated}");
    assert_eq!(status("Mill"), Some(json!("unsafe")), "the thread mill is named unsafe, not dropped: {generated}");
    let (err, verified) = c.call("verify", json!({}));
    assert!(!err, "{verified}");
    let gouge = verified["findings"].as_array().expect("findings").iter().any(|f| f["op"] == json!("Mill") && f["kind"] == json!("gouge"));
    assert!(gouge, "the check still flags the modeled crests (S4 loosens nothing): {verified}");
}

#[test]
fn a_model_with_no_step_text_says_not_applicable() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture("cube.stl"), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("not_applicable"), "{d}");
    assert_eq!(d["threads"], json!([]), "{d}");
    assert!(d["threads_reason"].as_str().is_some_and(|r| r.contains("no STEP text")), "{d}");
}

/// The group that holds the hole of an M8x1.25.
fn m8_group(d: &Value) -> usize {
    holes_of(d).into_iter().find(|(_, _, h)| h["modeled_thread"]["label"] == json!("M8x1.25")).expect("a tagged M8 hole").0
}

/// `plate` with a Drill "Open" and a Thread "Mill" on the group of an M8 hole.
fn plate_with_thread_ops(plate: &str) -> Client {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(plate), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    let gi = m8_group(&d);
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "DR-0680" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    c
}

fn row<'a>(rows: &'a Value, name: &str) -> &'a Value {
    rows.as_array().expect("rows").iter().find(|r| r["name"] == json!(name)).unwrap_or_else(|| panic!("no row {name}: {rows}"))
}

fn notes(r: &Value) -> Vec<Value> {
    r.get("modeled_thread_notes").and_then(Value::as_array).cloned().unwrap_or_default()
}

#[test]
fn generate_and_verify_name_the_modeled_thread_and_change_no_verdict() {
    let mut c = plate_with_thread_ops(SMALL);
    // The M6 hole and then a plain hole join the drill's list (a thread mill refuses a hole
    // its size): each note must name its own thread, and the plain hole gets none.
    for (x, r, count) in [(10.0, 2.4587, 2), (42.0, 3.4, 3)] {
        let added = c.ok("add_picked_hole", json!({ "name": "Open", "at": [x + r, 12.0, 2.5] }));
        assert_eq!(added["holes"], json!(count), "the hole at x {x} joined the list: {added}");
    }
    let generated = c.ok("generate", json!({}));
    let mill = row(&generated["generated"], "Mill");
    assert_eq!(mill["status"], json!("unsafe"), "the verdict stays: {generated}");
    assert!(mill["blocking"].as_u64().is_some_and(|b| b > 0), "the blocking count stays: {generated}");
    let held = notes(mill);
    assert!(!held.is_empty(), "the operation names its threaded hole: {generated}");
    for n in &held {
        assert_eq!(n["hole"], json!(1), "the mill has the one hole: {n}");
        assert_eq!((n["thread"].as_str(), n["replaced"].as_bool()), (Some("M8x1.25"), Some(false)), "{n}");
        let text = n["note"].as_str().expect("note");
        assert_eq!(text, "this hole holds modeled thread M8x1.25, not replaced yet", "the note states the fact and gives no cause: {n}");
    }
    let open = notes(row(&generated["generated"], "Open"));
    let named: Vec<_> = open.iter().map(|n| (n["hole"].as_u64(), n["thread"].as_str())).collect();
    assert_eq!(named, [(Some(1), Some("M8x1.25")), (Some(2), Some("M6x1"))], "the drill names its two threaded holes and not the plain third one: {generated}");
    let verified = c.ok("verify", json!({}));
    let vmill = row(&verified["operations"], "Mill");
    assert_eq!(notes(vmill), held, "verify says what generate says: {verified}");
    assert_eq!(vmill["status"], json!("unsafe"), "{verified}");
    assert!(vmill["blocking"].as_u64().is_some_and(|b| b > 0), "{verified}");
    let gouge = verified["findings"].as_array().expect("findings").iter().find(|f| f["op"] == json!("Mill") && f["kind"] == json!("gouge")).expect("the gouge finding stays");
    assert_eq!(gouge["blocks_post"], json!(true), "the finding still blocks the post: {gouge}");
    assert_eq!(verified["ok"], json!(false), "{verified}");
    // The post reaches the real gate and refuses the unsafe program; nothing is written.
    let out = std::env::temp_dir().join(format!("camcraft-7238-{}.nc", std::process::id()));
    let (refused, why) = c.call("post", json!({ "output": out.display().to_string() }));
    assert!(refused, "the post is refused: {why}");
    assert!(why.as_str().is_some_and(|t| t.contains("gouge")), "the refusal names the gouge: {why}");
    assert!(!out.exists(), "nothing was written");
}

#[test]
fn the_findings_of_the_thread_mill_are_still_there() {
    let mut c = plate_with_thread_ops(SMALL);
    // A flute of 2.5 mm: in the 5 mm plate the shank of the mill goes along the crests too.
    c.ok("edit_tool", json!({ "name": "TM-0600-P125", "patch": { "flute_len": 2.5 } }));
    c.ok("generate", json!({}));
    let verified = c.ok("verify", json!({}));
    let kinds: Vec<String> = verified["findings"].as_array().expect("findings").iter().filter(|f| f["op"] == json!("Mill")).filter_map(|f| f["kind"].as_str().map(str::to_owned)).collect();
    assert!(kinds.iter().any(|k| k == "gouge"), "{kinds:?}");
    assert!(kinds.iter().any(|k| k == "shank_hit"), "{kinds:?}");
    // #4812: the program gate's gouge names its one op, so its post_gate finding is Mill's too.
    assert!(kinds.iter().all(|k| k == "gouge" || k == "shank_hit" || k == "post_gate"), "no other kind: {kinds:?}");
    let text = verified["findings"].as_array().expect("findings").iter().filter_map(|f| f["message"].as_str()).any(|m| m.contains("cuts past the finish surface"));
    assert!(text, "the gouge text of the body: {verified}");
}

/// #8412: the stored hole follows a move and a turn of the model, so the
/// thread stays named. A hole that is put back at its old place is not over it.
#[test]
fn a_moved_or_turned_model_keeps_its_thread_and_an_old_place_names_none() {
    let mut c = plate_with_thread_ops(SMALL);
    let names = |c: &mut Client| notes(row(&c.ok("verify", json!({}))["operations"], "Mill")).len();
    let list = |c: &mut Client| {
        let job = c.ok("get_job", json!({}));
        row(&job["operations"], "Mill")["params"]["thread"]["holes"].clone()
    };
    let (named, old) = (names(&mut c), list(&mut c));
    assert!(named > 0 && old[0]["xy"].is_array(), "{old}");
    c.ok("move_model", json!({ "name": "part", "position": [40.0, 0.0, 0.0] }));
    assert_eq!(names(&mut c), named, "the hole follows the move");
    c.ok("edit_operation", json!({ "name": "Mill", "params": { "holes": old } }));
    assert_eq!(names(&mut c), 0, "the thread is not under the old place");
    c.ok("undo", json!({}));
    c.ok("move_model", json!({ "name": "part", "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2] }));
    assert_eq!(names(&mut c), named, "the hole follows a quarter turn");
    c.ok("move_model", json!({ "name": "part", "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0] }));
    assert_eq!(names(&mut c), named, "put back, the name is still there");
}

/// On the interface plate: a thread that another feature cuts (class B2) is named on an operation too.
#[test]
fn an_operation_of_a_second_setup_is_named_and_a_model_goes_when_its_last_reference_goes() {
    let mut c = plate_with_thread_ops(PLATE);
    c.ok("add_setup", json!({ "name": "Back" }));
    c.ok("set_operation_setup", json!({ "operation": "Mill", "setup": "Back" }));
    let verified = c.ok("verify", json!({}));
    assert!(!notes(row(&verified["operations"], "Mill")).is_empty(), "{verified}");
    let (err, why) = c.call("delete_model", json!({ "name": "part" }));
    assert!(err, "{why}");
    let verified = c.ok("verify", json!({}));
    assert!(!notes(row(&verified["operations"], "Mill")).is_empty(), "the refusal changed nothing: {verified}");
    // With both references gone (the operations and the from-model stock) the delete goes through.
    c.ok("delete_operation", json!({ "name": "Mill" }));
    c.ok("delete_operation", json!({ "name": "Open" }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 160.0, "dz": 20.0 } }));
    c.ok("delete_model", json!({ "name": "part" }));
    let verified = c.ok("verify", json!({}));
    assert!(verified["operations"].as_array().is_some_and(Vec::is_empty), "no operation is left to name a thread: {verified}");
}
