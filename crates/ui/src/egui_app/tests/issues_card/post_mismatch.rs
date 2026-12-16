//! #6132: a machine/post mismatch stays visible as a non-blocking Issues
//! note after posting, persists when a later action replaces the toast,
//! and disappears once the post matches the mounted machine.
//! Provenance: our own regression test over `issues_card::rows`.

use super::*;
use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine, SetStock};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;

fn face_params() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

#[test]
fn post_mismatch_note_persists_in_issues_after_toast_change_and_clears_when_fixed() {
    let mut state = State::new();
    let mut tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    tool.rpm = 6000.0;
    state.history.execute(&state.world, AddTool::new(&state.world, "EM-0400-2FL", tool).expect("tool"));
    state.history.execute(
        &state.world,
        SetStock::new(&state.world, StockShape::Box { dx: 50.0, dy: 50.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params()).expect("op"),
    );
    state.history.execute(&state.world, LoadMachine::builtin(&state.world, "Tormach 770MX").expect("machine"));
    state.pending.push_back(CommandKind::SelectPostNamed("Fanuc".into()));
    state.drain_actions();
    state.generate_operation("Face1");

    // Post with user-picked Fanuc on Tormach 770MX (which names Tormach PathPilot):
    // succeeds with a toast warning AND a non-blocking Issues note naming both posts.
    let out = std::env::temp_dir().join(format!("camcraft-6132-post-mismatch-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    state.pending.push_back(CommandKind::PostProgramFile(out.clone()));
    state.drain_actions();
    assert!(out.exists(), "mismatched post must still write program: {}", state.status);
    let _ = std::fs::remove_file(&out);
    assert!(
        state.reason_only_in_card("Tormach PathPilot") && state.status.contains("WARNING"),
        "post toast must warn of the mismatch: {}",
        state.issues_view.reasons.text()
    );

    let has_mismatch_note = |s: &State| {
        rows::collect(s).into_iter().any(|r| {
            r.level == Level::Note
                && matches!(r.fix, Fix::ChoosePost(_))
                && r.subject().is_none()
                && r.cause.contains("Fanuc")
                && r.cause.contains("Tormach PathPilot")
                && r.cause.contains("Tormach 770MX")
        })
    };
    assert!(has_mismatch_note(&state), "Issues card must show the mismatch note after posting: {:?}", rows::collect(&state));
    assert!(state.reason_only_in_card("Tormach PathPilot"), "the warning is a stored row, not on the bar");

    // Another action replaces the status toast, but the Issues note persists.
    state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    state.drain_actions();
    assert!(!state.status.contains("Tormach PathPilot"), "toast was replaced: {}", state.status);
    assert!(has_mismatch_note(&state), "Issues note must persist after toast replacement: {:?}", rows::collect(&state));

    // Selecting the machine's named post clears the Issues note.
    state.pending.push_back(CommandKind::SelectPostNamed("Tormach PathPilot".into()));
    state.drain_actions();
    assert!(!has_mismatch_note(&state), "Issues note must clear once post matches machine: {:?}", rows::collect(&state));
    // A later post that wrote its file clears the stored warning row (#6300).
    state.pending.push_back(CommandKind::PostProgramFile(out.clone()));
    state.drain_actions();
    assert!(out.exists(), "the matching post writes its program: {}", *state.status);
    let _ = std::fs::remove_file(&out);
    // The stored warnings are those of the last post: the mismatch is gone, the
    // machine's own spindle note (a warning of every post) stays.
    assert!(!state.issues_view.reasons.text().contains("Fanuc"), "{:?}", state.issues_view.reasons);
}
