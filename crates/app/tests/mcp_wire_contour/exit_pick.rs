//! #3332: the wire's exit pick over MCP beside its start; a pick the
//! wire cannot hold is refused by name and the refusal is recorded as
//! one undo step (#6876).

use super::*;

/// #3332: `edit_operation` sets the wire's exit pick beside its start,
/// `list_operation_types` says that the kind takes both, the pick the
/// wire cannot hold is refused by name, and undo takes the pick away.
#[test]
fn edit_operation_sets_the_wire_exit_pick_and_refuses_one_it_cannot_hold() {
    let mut c = wire_job("exit");
    c.ok("add_operation", wire_args("C110"));
    let types = c.ok("list_operation_types", json!({}));
    let kinds = types["kinds"].as_array().cloned().unwrap_or_default();
    let wire = kinds.iter().find(|k| k["label"] == json!("Wire Contour")).expect("kind listed");
    assert_eq!(wire["start_exit"]["start"], json!(true), "{wire}");
    assert_eq!(wire["start_exit"]["exit"], json!(true), "{wire}");

    let picks = |c: &mut Client| c.ok("get_job", json!({}))["operations"][0]["params"]["wire_contour"]["picks"].clone();
    let before = picks(&mut c);
    assert!(before.get("exit").is_none_or(|e| e == &json!([])), "a new wire cut has no exit pick: {before}");
    let patch = json!({ "name": "W", "params": { "picks": { "start": [[0.0, 0.0]], "exit": [[5.0, 1.0]] } } });
    c.ok("edit_operation", patch);
    assert_eq!(picks(&mut c)["exit"], json!([[5.0, 1.0]]));
    assert_eq!(picks(&mut c)["start"], json!([[0.0, 0.0]]));
    let g = c.ok("generate", json!({ "name": "W" }));
    assert!(g["generated"].is_array(), "{g}");

    // An exit beside a taper is refused at the door, and nothing changes.
    let why = c.refused("edit_operation", json!({ "name": "W", "params": { "taper_deg": 2.0 } }));
    assert!(why.contains("Wire Contour") && why.contains("exit point") && why.contains("taper"), "{why}");
    assert_eq!(picks(&mut c)["exit"], json!([[5.0, 1.0]]));
    // An exit outside a die's profile is refused by name at generation.
    c.ok("edit_operation", json!({ "name": "W", "params": { "picks": { "start": [[0.0, 0.0]], "exit": [[50.0, 0.0]] } } }));
    let (err, body) = c.call("generate", json!({ "name": "W" }));
    let text = body.to_string();
    assert!(text.contains("exit point at X50.000 Y0.000") && text.contains("outside the profile"), "{err}: {text}");

    // Undo: the record of the refusal (#6876), the bad pick, then the good pick.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert_eq!(picks(&mut c)["exit"], json!([[5.0, 1.0]]));
    let mut undone = 0;
    while picks(&mut c).get("exit").is_some_and(|e| e != &json!([])) {
        c.ok("undo", json!({}));
        undone += 1;
        assert!(undone < 6, "undo never took the exit pick away");
    }
    assert_eq!(picks(&mut c)["start"], json!([[0.0, 0.0]]));
}
