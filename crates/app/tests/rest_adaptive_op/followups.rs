//! Follow-up pins for #3696: suppressed earlier operation refusal text,
//! staleness when an earlier operation changes, ignored Helix/Ramp/Arc entry
//! notes, and held-back rest material surfaced as an advisory warning.

use camcraft_app::commands::{ChangeTool, CreateOperation, EditOperationParams, ReorderOperation};
use camcraft_app::machining2d::REST_HELD_BACK_NOTE_PREFIX;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::mcp::Server;
use camcraft_app::operation::rest_op::{
    REST_ADAPTIVE_ARC_ENTRY_NOTE, REST_ADAPTIVE_HELIX_ENTRY_NOTE, REST_ADAPTIVE_RAMP_ENTRY_NOTE,
    adaptive_rest_entry_note, rest_material_left_warning,
};
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting, project};
use serde_json::json;

use super::refusals_and_roundtrip::call;
use super::*;

#[test]
fn a_suppressed_earlier_operation_refuses_without_entered_tool_advice() {
    let (world, mut h, src) = job(FLOOR);
    generate(&world, &mut h, "R1");
    generate(&world, &mut h, "A2");
    // Pocket with previous-operations rest keeps the entered-tool advice.
    let mut pocket_prev = rough(FLOOR);
    if let OpParams::Pocket { rest, stepover, .. } = &mut pocket_prev {
        *rest = Some(from_ops());
        *stepover = 1.5;
    }
    h.execute(&world, CreateOperation::new(&world, "P3", SMALL, src, pocket_prev).expect("pocket"));
    generate(&world, &mut h, "P3");

    h.execute(&world, EditOperationParams::with_suppressed(&world, "R1", true).expect("suppress"));
    let why = refused(&world, "A2");
    assert!(why.contains("operation 'R1' ahead is suppressed"), "{why}");
    assert!(!why.contains("entered previous tool"), "2D Adaptive must not suggest an entered tool: {why}");
    assert!(why.contains("turn rest machining off"), "{why}");
    let pocket_why = refused(&world, "P3");
    assert!(pocket_why.contains("entered previous tool"), "Pocket keeps its entered-tool advice: {pocket_why}");
    let gate = posting::verification_gate(&world).join("\n");
    assert!(gate.contains("A2 was generated against the cut of suppressed R1"), "{gate}");
}

#[test]
fn an_earlier_change_makes_the_rest_adaptive_pass_stale() {
    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    generate(&world, &mut h, "A2");
    let e = model::find_by_name(&world, "A2").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);

    // Changing the earlier tool makes A2 stale; undo brings it back to Ok.
    let big = model::find_by_name(&world, BIG).and_then(|t| model::tool_of(&world, &t)).expect("tool");
    h.execute(&world, ChangeTool::new(&world, BIG, Tool { diameter: 10.0, ..big }).expect("retool"));
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale, "changed earlier tool");
    h.undo(&world);
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);

    // Editing and regenerating the earlier operation makes A2 stale with R1 named.
    h.execute(&world, EditOperationParams::new(&world, "R1", rough(18.0)).expect("edit"));
    generate(&world, &mut h, "R1");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale, "changed earlier depth");
    let why = operation::stale_reason(&world, &e).unwrap_or_default();
    assert!(why.contains("'R1'"), "{why}");

    // Reordering A2 ahead of R1 also invalidates A2.
    h.execute(&world, EditOperationParams::new(&world, "R1", rough(FLOOR)).expect("edit back"));
    generate(&world, &mut h, "R1");
    generate(&world, &mut h, "A2");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    h.execute(&world, ReorderOperation::new(&world, "A2", "R1", false).expect("reorder"));
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale, "changed operation order");
}

#[test]
fn helix_and_ramp_entry_beside_rest_machining_are_named_as_ignored() {
    assert_eq!(adaptive_rest_entry_note(Entry3D::Plunge), None);
    assert_eq!(adaptive_rest_entry_note(Entry3D::Arc), Some(REST_ADAPTIVE_ARC_ENTRY_NOTE));

    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    let plunge = generate(&world, &mut h, "A2");
    for ignored in [REST_ADAPTIVE_HELIX_ENTRY_NOTE, REST_ADAPTIVE_RAMP_ENTRY_NOTE, REST_ADAPTIVE_ARC_ENTRY_NOTE] {
        assert!(!plunge.notes.iter().any(|n| n == ignored), "Plunge has no entry note: {:?}", plunge.notes);
    }

    for (entry, want) in [
        (Entry3D::Helix, REST_ADAPTIVE_HELIX_ENTRY_NOTE),
        (Entry3D::Ramp, REST_ADAPTIVE_RAMP_ENTRY_NOTE),
    ] {
        let mut p = adaptive(Some(from_ops()));
        if let OpParams::Adaptive2D { entry: op_entry, .. } = &mut p {
            *op_entry = entry;
        }
        h.execute(&world, EditOperationParams::new(&world, "A2", p).unwrap_or_else(|e| panic!("{entry:?}: {e}")));
        let got = generate(&world, &mut h, "A2");
        assert!(got.notes.iter().any(|n| n == want), "{entry:?}: missing note in {:?}", got.notes);
        assert_eq!(got.moves.len(), plunge.moves.len(), "{entry:?}: rest pass keeps plunge-only moves");
    }
}

#[test]
fn held_back_rest_material_surfaces_as_advisory_warning_in_status_and_mcp() {
    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    let mut path = generate(&world, &mut h, "A2");
    path.notes.push(format!(
        "{REST_HELD_BACK_NOTE_PREFIX}0.85 mm2 of rest material where no pass holds the optimal load (near (27.50, 17.50)): a finishing pass takes it"
    ));
    let w = rest_material_left_warning(&path).expect("held-back note promotes to warning");
    assert!(matches!(w, Warning::RestMaterialLeft { area_mm2, .. } if (area_mm2 - 0.85).abs() < 1e-9), "{w:?}");
    assert!(!w.blocks_post());

    let e = model::find_by_name(&world, "A2").expect("op");
    e.entity_view(&world).set(camcraft_app::schema::Toolpath::new(path, vec![w]));

    // Round-trip through project save/open into MCP verify to pin the MCP finding shape.
    let file = std::env::temp_dir().join(format!("camcraft-3696-{}.camproj", std::process::id()));
    let path_str = file.to_string_lossy().into_owned();
    project::save(&world, &file).expect("save");
    let mut s = Server::new();
    let (err, body) = call(&mut s, 1, "open_project", json!({ "path": path_str }));
    let _ = std::fs::remove_file(&file);
    assert!(!err, "{body}");

    let (err, body) = call(&mut s, 2, "verify", json!({ "name": "A2" }));
    assert!(!err, "{body}");
    assert_eq!(body["ok"], json!(true), "{body}");
    let findings = body["findings"].as_array().expect("findings array");
    assert!(
        findings.iter().any(|item| item["kind"] == json!("rest_material_left") && item["blocks_post"] == json!(false)),
        "{findings:?}"
    );
    let ops = body["operations"].as_array().expect("operations array");
    let a2 = ops.iter().find(|o| o["name"] == json!("A2")).expect("A2 row");
    let warnings = a2["warnings"].as_array().expect("warnings array");
    assert!(
        warnings.iter().any(|item| item.as_str().is_some_and(|s| s.contains("0.85 mm2 of rest material"))),
        "{warnings:?}"
    );
}
