//! #6771: A Z-turned WCS in default Bake mode posts table XY (not WCS axes).
//! Non-G68 posts (e.g. Grbl 1.1) and G68-capable posts in Bake mode must emit
//! a non-blocking post warning, a concise header note within Grbl's 79-char
//! line limit, and clear setup-sheet wording.
//!
//! Provenance: our own reproduction over Grbl 1.1 and Fanuc posts with rotated
//! G54 fixtures; no vendor material consulted.

use camcraft_app::commands::{
    CreateOperation, CreateSetup, GenerateOperation, LoadMachine, SelectPost, SetPostOptions,
    SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, quat_from_euler};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::operation::SrcRef;
use camcraft_app::post_preview::{self, PreviewRequest};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostOptions, PostRef, WcsRotationOutput};
use camcraft_app::setup_sheet;

fn coord_rot_machine() -> Machine {
    Machine {
        model: "TEST-G68-VMC".into(),
        kind: Some("mill".into()),
        axes: vec![
            AxisLimits { name: "X".into(), travel: Some((-250.0, 250.0)), ..Default::default() },
            AxisLimits { name: "Y".into(), travel: Some((-250.0, 250.0)), ..Default::default() },
            AxisLimits { name: "Z".into(), travel: Some((-200.0, 200.0)), ..Default::default() },
        ],
        spindles: Some(1),
        safe_retract_z: Some(200.0),
        coordinate_rotation: Some(true),
        ..Default::default()
    }
}

#[test]
fn grbl_rotated_wcs_bake_mode_warns_and_writes_short_header_note() {
    let (world, mut h) = super::box_world(60.0, 20.0, 20.0);
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("Grbl 1.1"));

    let b = model::stock_world_aabb_for(&world, None).expect("stock box");
    let origin = Point3::new(b.min.x, b.min.y, b.max.z);
    let rot = quat_from_euler(0.0, 0.0, 90f64.to_radians());
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos: origin, rot }).expect("place G54"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            super::face_params(4.0, b.max.z - 0.5, b.max.z + 5.0),
        )
        .expect("create op"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));

    let posted = posting::post_setup_unwritten(&world).expect("Grbl 1.1 posts in Bake mode");
    let header_lines: Vec<&str> = posted.program.lines().take(20).collect();

    assert!(
        posted.warnings.iter().any(|w| {
            let lower = w.to_ascii_lowercase();
            lower.contains("bake")
                && lower.contains("table axes")
                && w.contains("G54")
                && w.contains("Grbl 1.1")
                && w.contains("90.0 deg")
        }),
        "expected Bake table-axis warning in Posted.warnings, got {:?}\nprogram:\n{}",
        posted.warnings,
        posted.program
    );

    let note_line = posted
        .program
        .lines()
        .find(|line| line.contains("Bake") && line.contains("G54") && line.contains("table XY"))
        .unwrap_or_else(|| {
            panic!(
                "expected Bake header comment in Grbl 1.1 NC program:\n{}",
                header_lines.join("\n")
            )
        });
    assert!(
        note_line.len() <= 79,
        "Grbl 1.1 truncates lines over 79 chars: len={} line={note_line:?}",
        note_line.len()
    );

    let sheet = setup_sheet::render(&world, None).expect("setup sheet");
    assert!(
        sheet.contains("rotated 90.000 deg about Z (baked into XY)") && sheet.contains("table axes"),
        "setup sheet must clarify table-axis coordinates in Bake mode:\n{sheet}"
    );
}

#[test]
fn bake_warning_and_header_note_track_rotation_and_control_mode() {
    let (world, mut h) = super::box_world(60.0, 20.0, 20.0);
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("Grbl 1.1"));
    let b = model::stock_world_aabb_for(&world, None).expect("stock box");
    let origin = Point3::new(b.min.x, b.min.y, b.max.z);
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            super::face_params(4.0, b.max.z - 0.5, b.max.z + 5.0),
        )
        .expect("create op"),
    );

    // 1) Square WCS -> no Bake warning and no Bake header note.
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate square"));
    let square = posting::post_setup_unwritten(&world).expect("square Grbl posts");
    assert!(
        !square.warnings.iter().any(|w| w.contains("Bake mode:")),
        "square WCS must not emit Bake warning: {:?}",
        square.warnings
    );
    assert!(
        !square.program.contains("Bake:"),
        "square WCS must not emit Bake header comment:\n{}",
        square.program
    );

    // 2) Turn WCS +90 deg on Fanuc + capable machine in Bake mode -> suggests Control.
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc".into())).expect("Fanuc"));
    h.execute(
        &world,
        LoadMachine::new(&world, "g68.mch".into(), Some(coord_rot_machine())).expect("machine"),
    );
    h.execute(
        &world,
        SetWcsOrigin::new(
            &world,
            Location { pos: origin, rot: quat_from_euler(0.0, 0.0, 90f64.to_radians()) },
        )
        .expect("rotate G54"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("regen rotated"));
    let fanuc_bake = posting::post_setup_unwritten(&world).expect("Fanuc Bake posts");
    assert!(
        fanuc_bake
            .warnings
            .iter()
            .any(|w| w.contains("Bake mode:") && w.contains("Control (G68 / ROT)")),
        "capable post/machine in Bake mode must suggest Control: {:?}",
        fanuc_bake.warnings
    );
    assert!(
        fanuc_bake.program.contains("Bake: G54 turned 90.0 deg Z - table XY, not WCS axes"),
        "Fanuc Bake program must include header note:\n{}",
        fanuc_bake.program
    );

    // 3) Switch to Control -> clears both Bake warning and Bake header note.
    h.execute(
        &world,
        SetPostOptions::new(
            &world,
            PostOptions { wcs_rotation: WcsRotationOutput::Control, ..Default::default() },
        )
        .expect("Control"),
    );
    let fanuc_ctrl = posting::post_setup_unwritten(&world).expect("Fanuc Control posts");
    assert!(
        !fanuc_ctrl.warnings.iter().any(|w| w.contains("Bake mode:")),
        "Control mode must not emit Bake warning: {:?}",
        fanuc_ctrl.warnings
    );
    assert!(
        !fanuc_ctrl.program.contains("Bake:"),
        "Control mode must not emit Bake header note:\n{}",
        fanuc_ctrl.program
    );

    // 4) Resetting WCS back to IDENTITY_Q leaves no warning.
    assert!(
        posting::bake_yaw_setup_warning(&world, None, Some(WcsRotationOutput::Bake), None, None)
            .is_some()
    );
    h.execute(
        &world,
        SetWcsOrigin::new(&world, Location { pos: origin, rot: IDENTITY_Q }).expect("square"),
    );
    assert!(
        posting::bake_yaw_setup_warning(&world, None, Some(WcsRotationOutput::Bake), None, None)
            .is_none()
    );
}

#[test]
fn preview_and_paren_setup_name_emit_safe_grbl_bake_header_note() {
    let (world, mut h) = super::box_world(60.0, 20.0, 20.0);
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Fix (1)"), None).expect("create setup"),
    );
    h.execute(
        &world,
        SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("Grbl 1.1"),
    );
    let b = model::stock_world_aabb_for(&world, None).expect("stock box");
    let origin = Point3::new(b.min.x, b.min.y, b.max.z);
    h.execute(
        &world,
        SetWcsOrigin::new(
            &world,
            Location { pos: origin, rot: quat_from_euler(0.0, 0.0, 90f64.to_radians()) },
        )
        .expect("place G54"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            super::face_params(4.0, b.max.z - 0.5, b.max.z + 5.0),
        )
        .expect("create op"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));

    let (_, cps) = posting::script_source(&world).expect("Grbl script");
    let preview = post_preview::preview(
        &world,
        PreviewRequest { cps: &cps, ..Default::default() },
    )
    .expect("preview succeeds");
    assert!(
        preview.warnings.iter().any(|w| w.contains("Bake mode:") && w.contains("table axes")),
        "document preview must include Bake warning: {:?}",
        preview.warnings
    );
    let program = preview.program.expect("preview program");
    let note_line = program
        .lines()
        .find(|l| l.contains("Bake:") && l.contains("table XY"))
        .unwrap_or_else(|| panic!("expected Bake header note in preview:\n{program}"));
    assert!(note_line.len() <= 79, "Grbl line > 79 chars: {note_line:?}");
    let inner = note_line
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(note_line);
    assert!(
        !inner.contains('(') && !inner.contains(')'),
        "Grbl comment must not contain nested parens: {note_line:?}"
    );
}
