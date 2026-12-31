//! #3218 item 2: `edit_operation` takes an empty `skims` list on a Wire
//! Contour. The project file does not write an empty list, so the patch
//! check must not read the missing key as an unknown field. A key that
//! the kind does not have is still refused by name, also with `[]`, and
//! an unknown key inside a known object that was not set (`picks.zzz`) is
//! named with its full path.

use super::*;

fn skims(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"]["wire_contour"]["skims"].clone()
}

#[test]
fn edit_operation_takes_an_empty_skims_list_and_still_names_an_unknown_one() {
    let mut c = wire_job("empty-skims");
    c.ok("add_operation", wire_args("C110"));
    c.ok("edit_operation", json!({ "name": "W", "params": { "skims": [{ "condition": "C110" }] } }));
    assert_eq!(skims(&mut c), json!([{ "condition": "C110" }]));

    // The advertised default (`list_operation_types`: skims, array, []) lands.
    c.ok("edit_operation", json!({ "name": "W", "params": { "skims": [] } }));
    let after = skims(&mut c);
    assert!(after.is_null(), "the skims are gone (not written): {after}");

    // A misspelled list key is refused by name, with an empty list too.
    let why = c.refused("edit_operation", json!({ "name": "W", "params": { "skimz": [] } }));
    assert!(why.contains("unknown field skimz"), "{why}");

    // An empty condition text is not written either. It is a known field,
    // so the wire door refuses it in its own words.
    let why = c.refused("edit_operation", json!({ "name": "W", "params": { "condition": "" } }));
    assert!(!why.contains("unknown field") && why.to_lowercase().contains("condition"), "{why}");

    // An empty tab list makes an empty `tabs` object, as `tabs: {}` does.
    c.ok("edit_operation", json!({ "name": "W", "params": { "tabs": { "at": [] } } }));
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["params"]["wire_contour"]["tabs"], json!({}));

    // With no picks set, an unknown key inside `picks` is named, not `picks`.
    c.ok("edit_operation", json!({ "name": "W", "params": { "picks": null } }));
    let why = c.refused("edit_operation", json!({ "name": "W", "params": { "picks": { "zzz": [] } } }));
    assert!(why.contains("unknown field picks.zzz"), "{why}");
}
