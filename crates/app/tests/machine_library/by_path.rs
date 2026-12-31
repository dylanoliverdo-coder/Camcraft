//! #9770, in the `machine_library` suite directory (#3187): a machine file
//! that the validator refuses is refused when it is loaded by its path too,
//! with the file and the field in the message.
//! Provenance: our own tests, from the validator's list of rules.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use camcraft_app::commands::{CommandError, CreateSetup, History, LoadMachine, SetSetupMachine};
use camcraft_app::machine::library::MachineEntry;
use camcraft_app::machine::validate::validate_text;
use serde_json::{json, Value};

use super::{at, mill, COOLANTS, SPINDLE, X_TRAVEL};

const HEAD: &str = "/kinematics/default/parts/0/parts/1";
const STATION: &str = "/kinematics/default/parts/0/parts/1/tool_station";
const X_AXIS: &str = "/kinematics/default/parts/0/parts/0/parts/0/parts/0";
const SPEEDS: &str = "/controller/synced_configuration/parts";

/// The good mill with one key of the object at `ptr` set to `x`.
fn with(ptr: &str, key: &str, x: Value) -> String {
    mill(|v| at(v, ptr)[key] = x)
}

/// One bad file for each rule: the key that the refusal names, and the text.
fn refused_files() -> Vec<(&'static str, String)> {
    vec![
        ("file", "{ not json".to_owned()),
        ("file", "[]".to_owned()),
        // The limits that the reader drops with no word (#9770).
        ("spindle max_speed", with(SPINDLE, "max_speed", json!("4500"))),
        ("spindle min_speed", with(SPINDLE, "min_speed", json!("100"))),
        ("spindle power", with(SPINDLE, "power", json!("3 kW"))),
        ("spindle range 1", with(SPINDLE, "ranges", json!([{ "min_speed": 10.0, "max_speed": "500" }]))),
        ("X feed (max_normal_speed)", mill(|v| at(v, SPEEDS)["X"]["max_normal_speed"] = json!("2000"))),
        ("Z rapid (max_rapid_speed)", mill(|v| at(v, SPEEDS)["Z"]["max_rapid_speed"] = json!("3000"))),
        ("tooling.number_of_tools", with("/tooling", "number_of_tools", json!("8"))),
        ("coolant Flood", mill(|v| *at(v, COOLANTS) = json!([{ "name": "Flood", "mCode": true }]))),
        ("coolants", mill(|v| *at(v, COOLANTS) = json!("Flood"))),
        ("live_tool", with(STATION, "live_tool", json!({ "c_axis_on": "M19" }))),
        ("X resolution", with(X_AXIS, "resolution", json!("0.01"))),
        ("general.model", with("/general", "model", json!(770))),
        // Limits that the reader refuses itself.
        ("X travel", mill(|v| *at(v, X_TRAVEL) = json!({ "min": "-150", "max": 150.0 }))),
        ("X travel", mill(|v| *at(v, X_TRAVEL) = json!({ "min": 10.0, "max": 5.0 }))),
        ("X stroke", with(X_AXIS, "stroke", json!("300"))),
        ("spindle.rigid_tapping", with(SPINDLE, "rigid_tapping", json!("yes"))),
        ("spindle", with(SPINDLE, "min_speed", json!(9000.0))),
        // The rules on what a machine must state.
        ("general.kind", with("/general", "kind", json!("drill press"))),
        ("units.length", with("/kinematics/default/units", "length", json!("cm"))),
        ("controller.path_tolerance", with("/controller", "path_tolerance", json!("0.01"))),
        ("controller.post", with("/controller", "post", json!("Fanuc 0i"))),
        ("kinematics.default.parts", mill(|v| v["kinematics"] = json!({}))),
        ("Y", with(X_AXIS, "name", json!("Y"))),
    ]
    .into_iter()
    .chain(limits_at_the_wrong_level().into_iter().map(|(key, _, text)| (key, text)))
    .collect()
}

/// #9818: a limit that stands one level too high, or beside its block: the
/// key and the value that the refusal names, and the text.
fn limits_at_the_wrong_level() -> Vec<(&'static str, &'static str, String)> {
    let x_entry = "controller.synced_configuration.parts.X";
    vec![
        ("spindle", "\"4500 rpm\"", mill(|v| *at(v, SPINDLE) = json!("4500 rpm"))),
        ("spindle", "4500", mill(|v| *at(v, SPINDLE) = json!(4500))),
        ("spindle", "[{\"max_speed\":4500}]", mill(|v| *at(v, SPINDLE) = json!([{ "max_speed": 4500 }]))),
        ("spindle max_speed", "4500", with(HEAD, "max_speed", json!(4500))),
        (x_entry, "2000", with(SPEEDS, "X", json!(2000))),
        (x_entry, "\"2000 mm/min\"", with(SPEEDS, "X", json!("2000 mm/min"))),
        ("controller", "\"Fanuc\"", mill(|v| v["controller"] = json!("Fanuc"))),
        ("controller.synced_configuration", "2000", with("/controller", "synced_configuration", json!(2000))),
        (
            "controller.synced_configuration.X",
            "{\"max_normal_speed\":2000}",
            with("/controller", "synced_configuration", json!({ "X": { "max_normal_speed": 2000 } })),
        ),
        ("controller.synced_configuration.X", "2000", with("/controller/synced_configuration", "X", json!(2000))),
        ("controller.X", "2000", with("/controller", "X", json!(2000))),
        (
            "controller.synced_configuration.max_normal_speed",
            "2000",
            with("/controller/synced_configuration", "max_normal_speed", json!(2000)),
        ),
        ("tool_station", "120", with(HEAD, "tool_station", json!(120))),
        ("tooling", "8", mill(|v| v["tooling"] = json!(8))),
        // The reader takes such a file as mm.
        ("kinematics.default.units", "\"inch\"", with("/kinematics/default", "units", json!("inch"))),
    ]
}

#[test]
fn a_file_that_the_validator_refuses_is_refused_by_its_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let world = camcraft_app::world::new_world();
    History::default().execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    let mut wrong = Vec::new();
    for (i, (key, text)) in refused_files().into_iter().enumerate() {
        let file = format!("bad-{i}.mch");
        let path = dir.path().join(&file);
        std::fs::write(&path, &text).expect("write");
        let refusals = validate_text(&text);
        assert!(refusals.iter().any(|r| r.key == key), "{key}: {refusals:?}");
        let first = refusals[0].to_string();
        let listed = MachineEntry::from_file(&path);
        if listed.is_valid() || listed.refusals != refusals {
            wrong.push(format!("list, {key}: {:?}", listed.refusals));
        }
        for (door, made) in [
            ("document", LoadMachine::from_file(&world, &path).map(|_| ())),
            ("setup", SetSetupMachine::from_file(&world, "Setup1", &path).map(|_| ())),
        ] {
            match made {
                Err(CommandError::Invalid(why)) if why.contains(&file) && why.contains(&first) => {}
                other => wrong.push(format!("{door}, {key}: {other:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "each refusal names the file and the field:\n{}", wrong.join("\n"));
}

#[test]
fn a_limit_at_the_wrong_level_is_refused_with_its_value() {
    for (key, value, text) in limits_at_the_wrong_level() {
        let refusals = validate_text(&text);
        assert!(refusals.iter().any(|r| r.key == key && r.rule.starts_with(value)), "{key} {value}: {refusals:?}");
    }
}

#[test]
fn a_block_that_is_null_states_nothing_and_loads() {
    for text in [
        mill(|v| *at(v, SPINDLE) = Value::Null),
        with(SPEEDS, "X", Value::Null),
        with("/controller", "synced_configuration", Value::Null),
        mill(|v| v["controller"] = Value::Null),
        mill(|v| v["tooling"] = Value::Null),
        with(HEAD, "tool_station", Value::Null),
    ] {
        assert_eq!(validate_text(&text), vec![], "{text}");
    }
}

/// The one shipped file that has the form of the post and not the `.mch` form.
const POST_FORM: &str = "3axis-vmc.mch";

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

#[test]
fn each_shipped_machine_file_loads_by_its_path() {
    let world = camcraft_app::world::new_world();
    let mut loaded = 0;
    for entry in std::fs::read_dir(repo("assets/machines")).expect("the shipped machines") {
        let path = entry.expect("entry").path();
        if path.extension().is_none_or(|e| e != "mch") || path.ends_with(POST_FORM) {
            continue;
        }
        if let Err(e) = LoadMachine::from_file(&world, &path) {
            panic!("{}: {e:?}", path.display());
        }
        loaded += 1;
    }
    assert!(loaded > 60, "only {loaded} files were read");
}

/// Each `.mch` name in the Markdown files below `dir`.
fn guide_machines(dir: &Path, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).expect("guide folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            guide_machines(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            let text = std::fs::read_to_string(&path).expect("guide page");
            let words = text.split(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c)));
            out.extend(words.filter(|w| w.len() > 4 && w.ends_with(".mch")).map(str::to_owned));
        }
    }
}

#[test]
fn each_machine_file_that_the_guide_names_loads_by_its_path() {
    let mut names = BTreeSet::new();
    guide_machines(&repo("site/content/guide"), &mut names);
    // Placeholders for a file of the reader.
    for placeholder in ["machine.mch", "file.mch"] {
        names.remove(placeholder);
    }
    assert!(names.contains("vmc.mch") && names.len() > 50, "{names:?}");
    let world = camcraft_app::world::new_world();
    let bad: Vec<String> = names
        .iter()
        .filter_map(|n| LoadMachine::from_file(&world, &repo("assets/machines").join(n)).err().map(|e| format!("{n}: {e:?}")))
        .collect();
    assert!(bad.is_empty(), "the guide names a file that does not load:\n{}", bad.join("\n"));
}

#[test]
fn a_good_file_loads_by_its_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("good.mch");
    std::fs::write(&path, mill(|_| {})).expect("write");
    let world = camcraft_app::world::new_world();
    History::default().execute(&world, LoadMachine::from_file(&world, &path).expect("mounts"));
    let (at, m) = camcraft_app::machine::of(&world);
    assert_eq!(at, path.display().to_string());
    assert_eq!(m.and_then(|m| m.spindle_max), Some(8000.0));
}
