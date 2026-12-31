//! The machine editor's trunnion fields (#1970): each rotary's `pivot`,
//! child `offset`, `zero_offset` and `rollover`, and `controller.rtcp`,
//! as editable fields and as read-only rows of the property sheet.
//!
//! Fixture law (clean-room): the shipped grblHAL mill plus our own
//! invented values in the `.mch` layout of `assets/machines/AGENTS.md`.
//! Provenance: our own tests, specced from the issue's requirements.

use camcraft_app::machine::fields::{self, Field, FieldGroup};
use camcraft_app::machine::library::MachineEntry;

use super::axis_support::*;

fn field<'a>(groups: &'a [FieldGroup], label: &str) -> &'a Field {
    groups.iter().flat_map(|g| &g.fields).find(|f| f.label == label).unwrap_or_else(|| panic!("no field {label}"))
}

fn has_field(m: &MachineDraft, label: &str) -> bool {
    m.groups().iter().flat_map(|g| &g.fields).any(|f| f.label == label)
}

fn edit(m: &mut MachineDraft, label: &str, text: &str) {
    let f = field(&m.groups(), label).clone();
    m.set(&f.pointer, f.kind, text).expect("the edit applies");
}

/// The refusals shown under one field, as text.
fn on(m: &MachineDraft, label: &str) -> Vec<String> {
    let all = m.refusals();
    field(&m.groups(), label).refusals(&all).iter().map(|r| r.to_string()).collect()
}

/// The property sheet rows of the file, by group title.
fn sheet_row(m: &MachineDraft, group: &str, label: &str) -> String {
    let e = MachineEntry::from_text("t", MachineSource::File(PathBuf::from("t.mch")), &m.text());
    let g = e.groups.iter().find(|g| g.title == group).unwrap_or_else(|| panic!("no group {group}: {:?}", e.groups));
    g.rows.iter().find(|(l, _)| l == label).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no row {label}: {:?}", g.rows))
}

#[test]
fn each_rotary_shows_its_trunnion_fields_with_the_stated_values() {
    let m = tilting_head();
    let g = m.groups();
    assert_eq!(field(&g, "B pivot").value, "0, 0, 150");
    assert_eq!(field(&g, "B offset").value, "0, 0, -40");
    assert_eq!(field(&g, "B zero offset").value, "0.5");
    assert_eq!(field(&g, "B rollover").value, "true");
    assert_eq!(field(&g, "B rollover").choices, ["true", "false"]);
    // A states none of them: empty is unstated. A has no parent rotary,
    // so it has no offset field.
    assert_eq!(field(&g, "A pivot").value, "");
    assert_eq!(field(&g, "A zero offset").value, "");
    assert!(!has_field(&m, "A offset"), "A has no parent rotary");
    // The fields sit in the rotary group, and a linear axis has none.
    let rot = g.iter().find(|g| g.title == "Rotaries and limits").expect("rotary group");
    assert!(rot.fields.iter().any(|f| f.label == "B pivot"));
    assert!(!has_field(&m, "X pivot") && !has_field(&m, "X rollover"));
}

#[test]
fn trunnion_edits_write_typed_values_and_an_empty_field_removes_its_key() {
    let mut m = tilting_head();
    let a = pointer_of(&m, "A");
    edit(&mut m, "A pivot", "10, 0, 75.5");
    edit(&mut m, "A zero offset", "-1.25");
    edit(&mut m, "A rollover", "false");
    edit(&mut m, "B offset", "0 0 -42.5");
    let v = m.value();
    assert_eq!(v.pointer(&format!("{a}/pivot")), Some(&json!([10, 0, 75.5])));
    assert_eq!(v.pointer(&format!("{a}/zero_offset")), Some(&json!(-1.25)));
    assert_eq!(v.pointer(&format!("{a}/rollover")), Some(&json!(false)));
    assert_eq!(validate_text(&m.text()), [], "{}", m.text());
    let parsed = axis(&m, "A");
    assert_eq!((parsed.pivot, parsed.zero_offset, parsed.rollover), (Some([10.0, 0.0, 75.5]), Some(-1.25), Some(false)));
    assert_eq!(axis(&m, "B").offset, Some([0.0, 0.0, -42.5]));

    // Empty = unstated: the key goes, the other keys of the part stay.
    edit(&mut m, "B pivot", "");
    edit(&mut m, "B rollover", "");
    let b = trunnion_keys(&m, "B");
    assert_eq!(b.get("pivot"), None);
    assert_eq!(b.get("rollover"), None);
    assert_eq!(b.get("offset"), Some(&json!([0, 0, -42.5])));
    assert_eq!(b.get("sign_convention"), Some(&json!("tool_rh")));
    assert_eq!(b.get("note"), Some(&json!("trunnion B, serial 42")));
    unknown_keys_kept(m.value());
}

#[test]
fn a_bad_trunnion_value_is_refused_on_its_own_field() {
    let mut m = tilting_head();
    edit(&mut m, "A pivot", "10, 0");
    edit(&mut m, "A zero offset", "level");
    edit(&mut m, "B rollover", "maybe");
    assert_eq!(on(&m, "A pivot").len(), 1, "{:?}", on(&m, "A pivot"));
    assert!(on(&m, "A pivot")[0].starts_with("A pivot:"), "{:?}", on(&m, "A pivot"));
    assert!(on(&m, "A zero offset")[0].starts_with("A zero_offset:"), "{:?}", on(&m, "A zero offset"));
    assert!(on(&m, "B rollover")[0].starts_with("B rollover:"), "{:?}", on(&m, "B rollover"));
    // Each refusal has its field, and no other field carries it.
    assert!(on(&m, "B pivot").is_empty() && on(&m, "A rollover").is_empty());
    let all = m.refusals();
    assert!(fields::unplaced(&m.groups(), &all).is_empty(), "{all:?}");
}

#[test]
fn the_rtcp_field_is_on_a_machine_with_a_rotary_and_writes_a_boolean() {
    // A 3-axis mill that states no rtcp has no such field.
    assert!(!has_field(&grblhal(), "Tool-tip control (RTCP)"));
    let mut m = tilting_head();
    assert_eq!(field(&m.groups(), "Tool-tip control (RTCP)").value, "");
    assert_eq!(field(&m.groups(), "Tool-tip control (RTCP)").choices, ["true", "false"]);
    edit(&mut m, "Tool-tip control (RTCP)", "true");
    assert_eq!(m.value().pointer("/controller/rtcp"), Some(&json!(true)));
    assert_eq!(parse_mch(&m.text()).expect("parses").controller_rtcp, Some(true));
    edit(&mut m, "Tool-tip control (RTCP)", "yes");
    assert!(on(&m, "Tool-tip control (RTCP)")[0].starts_with("controller.rtcp:"), "{:?}", on(&m, "Tool-tip control (RTCP)"));
    edit(&mut m, "Tool-tip control (RTCP)", "");
    assert_eq!(m.value().pointer("/controller/rtcp"), None);
    assert_eq!(validate_text(&m.text()), [], "{}", m.text());
}

#[test]
fn the_property_sheet_states_the_trunnion_values() {
    let mut m = tilting_head();
    let b = sheet_row(&m, "Axes", "B");
    for want in ["pivot [0, 0, 150] mm", "offset [0, 0, -40] mm", "zero offset 0.5 deg", "rollover yes"] {
        assert!(b.contains(want), "{want} in {b}");
    }
    let a = sheet_row(&m, "Axes", "A");
    assert!(!a.contains("pivot") && !a.contains("rollover"), "A states none: {a}");
    assert_eq!(sheet_row(&m, "General", "Tool-tip control (RTCP)"), "not stated");
    edit(&mut m, "Tool-tip control (RTCP)", "false");
    assert_eq!(sheet_row(&m, "General", "Tool-tip control (RTCP)"), "no");
}

/// The shipped example trunnion (#1970), as the Machines pane opens it.
fn example() -> MachineDraft {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/ac-trunnion-mach4.mch");
    MachineDraft::open(&MachineSource::File(p)).expect("opens")
}

#[test]
fn the_example_trunnion_is_an_ac_table_table_for_mach4_with_its_keys_in_the_editor() {
    let m = example();
    assert_eq!(validate_text(&m.text()), [], "the example validates clean");
    let parsed = parse_mch(&m.text()).expect("parses");
    assert_eq!(parsed.controller_rtcp, Some(false), "no tool-tip control: the pivot matters");
    let names: Vec<&str> = parsed.rotary_axes().iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["A", "C"], "A carries C");
    let (a, c) = (axis(&m, "A"), axis(&m, "C"));
    assert_eq!(c.parent.as_deref(), Some("A"));
    assert!(a.pivot.is_some() && c.offset.is_some(), "the pivot and the offset are stated");
    assert_eq!(m.value().pointer("/controller/post"), Some(&json!("Mach4")));
    let says = m.value().pointer("/general/description").and_then(Value::as_str).unwrap_or("");
    assert!(says.starts_with("EXAMPLE") && says.contains("invented"), "marked as an example: {says}");
    // The editor shows each stated key, ready to replace.
    let g = m.groups();
    assert_eq!(field(&g, "A pivot").value, "0, 0, -80");
    assert_eq!(field(&g, "C offset").value, "0, 0, 20");
    assert_eq!(field(&g, "C rollover").value, "true");
    assert_eq!(field(&g, "Tool-tip control (RTCP)").value, "false");
    // The library offers it by name.
    let shipped = camcraft_app::posting::shipped_machines().expect("the shipped machines read");
    assert!(shipped.iter().any(|(n, _)| *n == "AC trunnion 5-axis (Mach4, example)"));
}

#[test]
fn a_c_platter_on_a_tilting_a_is_part_of_the_trunnion_not_a_turning_axis() {
    use camcraft_app::machine::{kind, Kind};
    // With no kind word, the axes decide: A leans, and the C it carries
    // leans with it, so the machine is a mill - not a mill-turn.
    let mut m = example();
    m.value_mut()["general"].as_object_mut().expect("general").remove("kind");
    assert_eq!(kind(Some(&parse_mch(&m.text()).expect("parses"))), Kind::Mill);
    // A C about Z that no tilting rotary carries still reads as turning
    // (the law for files that state no kind is unchanged).
    let mut c_only = grblhal();
    c_only.add_rotary_axis(Place::OnTable, "C", [0.0, 0.0, 1.0]).expect("adds C");
    if let Some(g) = c_only.value_mut()["general"].as_object_mut() {
        g.remove("kind");
    }
    assert_eq!(kind(Some(&parse_mch(&c_only.text()).expect("parses"))), Kind::MillTurn);
}
