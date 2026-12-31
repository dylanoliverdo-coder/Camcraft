//! #3638: `validate_text` judges the optional `kinematics.default.urdf`
//! block by the same named refusals as the tree reader of `camcraft-post`.
//!
//! Fixture law (clean-room): the shipped grblHAL mill plus our own
//! values in the `.mch` layout of `assets/machines/AGENTS.md`.
//! Provenance: our own tests, specced from the issue's "Done means".

use camcraft_app::machine::validate::validate_text;
use camcraft_app::machine::{parse_mch_tree, urdf_refusals};
use serde_json::{json, Value};

/// The shipped 3-axis grblHAL mill with this `urdf` block.
fn mill(urdf: Value) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grblhal-3axis.mch");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(p).expect("machine text")).expect("json");
    v["kinematics"]["default"]["urdf"] = urdf;
    v
}

fn refusals(v: &Value) -> Vec<String> {
    validate_text(&v.to_string()).iter().map(ToString::to_string).collect()
}

#[test]
fn a_good_urdf_block_validates_and_reads() {
    let v = mill(json!({
        "file": "grblhal/mill.urdf",
        "joints": { "X": "slide_x", "y": { "joint": "slide_y", "sign": -1 }, "Z": "quill" },
        "root_frame": { "offset": [0, 0, 100], "rpy": [0, 0, 90] },
        "tool_link": "spindle_nose",
        "table_link": "table_top"
    }));
    assert_eq!(refusals(&v), [] as [&str; 0]);
    let spec = parse_mch_tree(&v.to_string()).expect("tree").urdf.expect("urdf");
    assert_eq!(spec.joints.len(), 3);
    assert_eq!(spec.joints[1].sign, -1.0);
}

#[test]
fn the_validator_states_each_refusal_of_the_shared_helper() {
    let blocks = [
        (json!("mill.urdf"), "kinematics.default.urdf: \"mill.urdf\" must be an object"),
        (json!({ "file": "/mill.urdf", "joints": { "X": "x", "Y": "y", "Z": "z" } }), "urdf.file: \"/mill.urdf\" must be a relative path, not an absolute path"),
        (json!({ "file": "package://cell/mill.urdf", "joints": { "X": "x", "Y": "y", "Z": "z" } }), "urdf.file: \"package://cell/mill.urdf\" must be a relative file path, not a URL"),
        (json!({ "file": "mill.urdf", "joints": { "X": "x", "Y": "y" } }), "urdf.joints: axis Z of kinematics.default.parts has no joint"),
        (json!({ "file": "mill.urdf", "joints": { "X": "x", "Y": "y", "Z": "z", "A": "a" } }), "urdf.joints A: is not a driven axis of kinematics.default.parts"),
        (json!({ "file": "mill.urdf", "joints": { "X": "x", "Y": "x", "Z": "z" } }), "urdf.joints Y: joint \"x\" is also the joint of axis X"),
        (json!({ "file": "mill.urdf", "joints": { "X": "x", "Y": "y", "Z": "z" }, "root_frame": { "rpy": [0, 0] } }), "urdf.root_frame.rpy: [0,0] must be three finite numbers"),
    ];
    for (urdf, want) in blocks {
        let v = mill(urdf);
        assert_eq!(refusals(&v), [want]);
        // The same list as the helper, and the tree reader refuses on it.
        let shared: Vec<String> = urdf_refusals(&v).iter().map(|(key, rule)| format!("{key}: {rule}")).collect();
        assert_eq!(shared, [want]);
        assert_eq!(parse_mch_tree(&v.to_string()).expect_err("refuses"), format!("machine file: {want}"));
    }
}

#[test]
fn the_validator_states_all_urdf_refusals_of_one_file() {
    let v = mill(json!({ "file": "", "joints": { "X": "x", "Y": "y", "Z": 4 }, "mesh": "m.stl" }));
    assert_eq!(
        refusals(&v),
        [
            "kinematics.default.urdf: unknown key \"mesh\" (the keys are file, joints, root_frame, tool_link, table_link)",
            "urdf.file: required - the relative path of the URDF file",
            "urdf.joints Z: 4 must be a joint name or { joint, sign, zero }",
        ]
    );
}

#[test]
fn the_validator_refuses_literal_duplicate_joint_letters() {
    for second in [
        r#""X": "other_slide""#,
        r#""X": "safe_slide""#,
        r#""\u0058": { "joint": "other_slide" }"#,
    ] {
        let v = mill(json!({ "file": "mill.urdf", "joints": "RAW_JOINT_MAP" }));
        let text = v.to_string().replace(
            r#""RAW_JOINT_MAP""#,
            &format!(r#"{{ "X": "safe_slide", {second}, "Y": "slide_y", "Z": "quill" }}"#),
        );
        let want = "urdf.joints X: is stated twice (a letter is read without its case)";
        let out: Vec<String> = validate_text(&text)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(out, [want]);
        assert_eq!(
            parse_mch_tree(&text).expect_err("duplicate letter"),
            format!("machine file: {want}")
        );
    }
}
