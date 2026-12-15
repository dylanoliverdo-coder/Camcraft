//! #6771: WCS page and Post dialog warn in Bake mode when the WCS is turned
//! about Z, and clear the warning when square or set to Control (G68 / ROT).
//!
//! Provenance: our own UI tests over `wcs_page`, `wcs_footer`, and `post_dialog`;
//! no vendor material consulted.

use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::posting;
use camcraft_app::schema::{PostOptions, PostRef, WcsRotationOutput};
use camcraft_app::stock::StockShape;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, LoadMachine, SelectPost};
use camcraft_app::operation::SrcRef;

use super::super::post_dialog_keys_tests::frame as post_dialog_frame;
use super::*;

fn capable_machine() -> Machine {
    Machine {
        model: "UI-G68-VMC".into(),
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
fn wcs_page_warns_when_turned_about_z_in_bake_mode_and_clears_when_square_or_control() {
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetStock {
            shape: StockShape::Box { dx: 60.0, dy: 20.0, dz: 20.0 },
            pos: [0.0, 0.0, 0.0],
            yaw_deg: 0.0,
        });
        st.pending.push_back(CommandKind::SetWcs {
            pos: [0.0, 0.0, 20.0],
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: 90.0,
        });
        crate::actions::target(st, UiTarget::Wcs);
    }
    h.run_steps(3);

    assert!(
        h.query_by_label_contains("Bake mode:").is_some(),
        "WCS page must warn in Bake mode when turned about Z"
    );
    assert!(
        h.query_by_label_contains("table axes").is_some(),
        "WCS page warning must clarify table axes"
    );

    // Square WCS -> warning disappears.
    h.state_mut().state.pending.push_back(CommandKind::SetWcs {
        pos: [0.0, 0.0, 20.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
    });
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("Bake mode:").is_none(),
        "square WCS must clear Bake warning on WCS page"
    );

    // Re-rotate +90 deg Z and switch to Control on a capable machine -> warning disappears.
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetWcs {
            pos: [0.0, 0.0, 20.0],
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: 90.0,
        });
        st.history
            .execute(
                &st.world,
                LoadMachine::new(&st.world, "g68.mch".into(), Some(capable_machine()))
                    .expect("load machine"),
            );
        st.pending.push_back(CommandKind::SetPostOptions(PostOptions {
            wcs_rotation: WcsRotationOutput::Control,
            ..Default::default()
        }));
    }
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("Bake mode:").is_none(),
        "Control mode must clear Bake warning on WCS page"
    );
}

#[test]
fn post_dialog_warns_before_posting_when_wcs_is_turned_about_z_in_bake_mode() {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 20.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    state.history.execute(
        &state.world,
        SelectPost::new(&state.world, PostRef::Named("Grbl 1.1".into())).expect("Grbl 1.1"),
    );
    let tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("EM-0400-2FL");
    state.history.execute(
        &state.world,
        AddTool::new(&state.world, "EM-0400-2FL", tool).expect("add tool"),
    );
    state.pending.push_back(CommandKind::SetWcs {
        pos: [0.0, 0.0, 20.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 90.0,
    });
    state.drain_actions();
    state.history.execute(
        &state.world,
        CreateOperation::new(
            &state.world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                blend_turns: false,
                blend_radius: None,
                tilt: None,
                stepover: 4.0,
                clearance_z: Height::fixed(25.0),
                cut_z: Height::fixed(19.5),
                top_z: None,
                stepdown: None,
                feed: 1200.0,
                plunge_feed: 300.0,
                climb: true,
                picks: Default::default(),
            },
        )
        .expect("create op"),
    );
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face1").expect("gen"));
    state.pending.push_back(CommandKind::PostProgramDialog);
    state.drain_actions();

    let mut h = Harness::builder()
        .with_size(Vec2::new(1100.0, 900.0))
        .build_ui_state(post_dialog_frame, state);
    h.run();

    assert!(
        h.query_by_label_contains("Bake mode:").is_some(),
        "Post dialog must show Bake mode warning before posting"
    );
    assert!(
        h.query_by_label_contains("Grbl 1.1 (built-in) does not support G68 / ROT").is_some(),
        "Post dialog warning must name Grbl 1.1 when it lacks G68 / ROT"
    );

    // Square WCS clears the warning on reopen.
    {
        let st = h.state_mut();
        st.post_dialog = None;
        st.pending.push_back(CommandKind::SetWcs {
            pos: [0.0, 0.0, 20.0],
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: 0.0,
        });
        st.drain_actions();
        let _ = posting::post_of(&st.world);
        st.pending.push_back(CommandKind::PostProgramDialog);
        st.drain_actions();
    }
    h.run();
    assert!(
        h.query_by_label_contains("Bake mode:").is_none(),
        "square WCS must clear Bake mode warning in Post dialog"
    );
}
