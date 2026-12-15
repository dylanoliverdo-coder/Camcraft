//! #3372: the tool comment of a tip-formed tool says its tip - a chamfer
//! mill's tip form, flat tip diameter and tip radius, a form mill's
//! preset - in every mill dialect, and a tool without tip data posts
//! the same comment as before.
//! Provenance: our own fixtures; comment forms from RS-274 / ISO 6983
//! `( )`, DIN 66025 / Sinumerik `;` and the TNC ISO manual's `; ..*`.
//!
//! Gate map (#3372): covers post::post (post::dump's ToolTipForm,
//! ToolTipDiameter and ToolFormPreset PARAMs; the assets/posts/*.cps
//! toolNote helpers that voice them).
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, cnc, dump, engine};
use std::path::Path;

/// The mill dialects that post on the stock VMC with no warning.
const DIALECTS: &[&str] = &[
    "fanuc", "haas", "mazak", "doosan-dnm", "tormach", "sinumerik", "heidenhain", "linuxcnc", "mach3", "mach4",
    "grbl", "grblhal", "tinyg",
];

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn path() -> Toolpath {
    let p = |x, y, z| Point3 { x, y, z };
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(5.0, 5.0, 10.0), None),
        Move::new(MoveKind::Plunge, p(5.0, 5.0, 10.0), p(5.0, 5.0, -1.0), Some(200.0)),
        Move::new(MoveKind::Feed, p(5.0, 5.0, -1.0), p(25.0, 5.0, -1.0), Some(800.0)),
        Move::new(MoveKind::Rapid, p(25.0, 5.0, -1.0), p(25.0, 5.0, 10.0), None),
    ])
}

fn post(stem: &str, tool: &Dump) -> String {
    let d = Dump {
        op_name: "Chamfer1",
        op_kind: "2D Chamfer",
        tool_number: 3,
        tool_name: "VB-12",
        tool_diameter: 12.0,
        rpm: 8000.0,
        clearance_z: 10.0,
        retract_z: 5.0,
        ..tool.clone()
    };
    let mill: serde_json::Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill, &cnc::serialize(&dump(&path(), &d)))
        .unwrap_or_else(|e| panic!("{stem}: must post: {e}"));
    assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
    out.program
}

/// The tool comment line: the one that names the tool and its size.
fn tool_line(stem: &str, nc: &str) -> String {
    nc.lines()
        .find(|l| l.contains("VB-12") && l.contains(" D12"))
        .unwrap_or_else(|| panic!("{stem}: no tool comment in\n{nc}"))
        .to_owned()
}

#[test]
fn a_tip_formed_tool_comment_says_its_tip_in_every_mill_dialect() {
    let flat = Dump {
        tool_kind: "chamfer mill",
        tool_corner_r: 0.5,
        tool_tip_form: "flat",
        tool_tip_diameter: 2.0,
        ..Default::default()
    };
    let ball = Dump { tool_kind: "chamfer mill", tool_corner_r: 1.0, tool_tip_form: "ball", ..Default::default() };
    let form = Dump { tool_kind: "form mill", tool_form_preset: "Roundover", ..Default::default() };
    for stem in DIALECTS {
        let l = tool_line(stem, &post(stem, &flat));
        assert!(l.contains("CHAMFER MILL D12 FLAT TIP D2 R0.5"), "{stem}: {l}");
        let l = tool_line(stem, &post(stem, &ball));
        assert!(l.contains("CHAMFER MILL D12 BALL TIP R1"), "{stem}: {l}");
        let l = tool_line(stem, &post(stem, &form));
        assert!(l.contains("FORM MILL D12 FORM ROUNDOVER"), "{stem}: {l}");
    }
}

#[test]
fn a_tool_without_tip_data_posts_the_comment_and_program_as_before() {
    // The same stream with and without the new PARAMs differs only in
    // the tool comment: every other line is byte-identical.
    let plain = Dump { tool_kind: "chamfer mill", tool_corner_r: 1.0, ..Default::default() };
    let tipped = Dump { tool_tip_form: "ball", ..plain.clone() };
    for stem in DIALECTS {
        let (a, b) = (post(stem, &plain), post(stem, &tipped));
        let l = tool_line(stem, &a);
        assert!(l.contains("CHAMFER MILL D12 R1") && !l.contains("TIP"), "{stem}: {l}");
        let differ: Vec<_> = a.lines().zip(b.lines()).filter(|(x, y)| x != y).collect();
        assert!(!differ.is_empty() && differ.iter().all(|(x, _)| x.contains("VB-12")), "{stem}: {differ:?}");
        assert_eq!(a.lines().count(), b.lines().count(), "{stem}");
    }
}
