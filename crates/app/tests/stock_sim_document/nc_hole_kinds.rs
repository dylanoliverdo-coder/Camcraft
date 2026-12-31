//! #3573: the reamer and the counterbore in the NC program simulation.
//! A square-front reamer and an unpiloted counterbore sweep their body
//! cylinder. An unsupported lead chamfer is refused by name. A piloted
//! counterbore is swept stepped (#4990, `drill_prior::piloted_counterbore`).
//!
//! Gate map (#3573): covers camcraft_app::nc_sim (tools).
//!
//! Provenance: our own fixture (the suite's box stock) and our own
//! catalog tools. No vendor material.
//!
//! A submodule of the `stock_sim_document` suite (#3187).

use super::*;

fn mapped(name: &str, t: camcraft_app::tools::Tool) -> NcSimOptions {
    NcSimOptions {
        initial_position_known: true,
        tool_map: vec![(7, name.into())],
        library: vec![LibraryTool::bare(name, t)],
        ..Default::default()
    }
}

#[test]
fn nc_a_square_front_reamer_and_a_counterbore_sweep_their_body_cylinder() {
    let world = world();
    let (text, _) = face(7, 18.0, [0.0; 3], false);
    for name in ["RM-0600", "CB-1100"] {
        let mut cutter = tool(name);
        if name == "RM-0600" {
            cutter.tip_angle = 0.0;
            cutter.tip_diameter = 0.0;
        }
        let opts = mapped(name, cutter);
        let report = run(&world, &text, &opts).unwrap_or_else(|e| panic!("{name}: {e}"));
        let parsed = parse_with(&text, &known_parse()).expect("NC program");
        play_seed(&world, &parsed, &opts, 4096.0).expect("square front playback");
        assert_eq!(report.sections[0].tool, name);
    }
}

#[test]
fn nc_a_chamfered_reamer_is_refused_by_name() {
    let world = world();
    let text = "G21 G17 G90 G94 G54\nT7 M6\nG0 X0 Y0 Z25\nG1 Z6 F100\nM30";
    let opts = mapped("RM-0600", tool("RM-0600"));
    let err = run(&world, text, &opts).expect_err("the lead chamfer has no stock atom");
    assert_lead_refusal(err);
}

#[test]
fn nc_playback_refuses_a_chamfered_reamer_by_name() {
    let world = world();
    let text = "G21 G17 G90 G94 G54\nT7 M6\nG0 X0 Y0 Z25\nG1 Z6 F100\nM30";
    let parsed = parse_with(text, &known_parse()).expect("NC program");
    let opts = mapped("RM-0600", tool("RM-0600"));
    let err = play_seed(&world, &parsed, &opts, 4096.0).expect_err("no cylinder may remove the chamfer's stock");
    assert_lead_refusal(err);
}

fn assert_lead_refusal(err: NcSimError) {
    match err {
        NcSimError::Refused(why) => {
            assert!(why.contains("T7 'RM-0600'") && why.contains("lead chamfer"), "{why}");
        }
        other => panic!("wrong refusal: {other}"),
    }
}

fn spot(kind: camcraft_app::tools::ToolKind) -> camcraft_app::tools::Tool {
    let mut t = tool("DR-0600");
    t.kind = kind;
    t.tip_angle = 90.0;
    t.flute_len = 12.0;
    if kind == camcraft_app::tools::ToolKind::CenterDrill {
        t.tip_angle = 60.0;
        t.tip_diameter = 2.0;
        t.width = 3.0;
    }
    t
}

#[test]
fn nc_a_spot_drill_is_swept_and_a_center_drill_is_refused_by_name() {
    // #897: a spot drill sweeps its point cone; a center drill's pilot has no atom yet.
    let world = world();
    let (text, _) = face(7, 18.0, [0.0; 3], false);
    let opts = mapped("SD", spot(camcraft_app::tools::ToolKind::SpotDrill));
    let report = run(&world, &text, &opts).expect("a spot drill is swept");
    assert_eq!(report.sections[0].tool, "SD");
    let err = run(&world, &text, &mapped("CD", spot(camcraft_app::tools::ToolKind::CenterDrill))).expect_err("refused");
    // The center drill is not a swept kind: the program's T7 stays unmapped, by name.
    let why = err.to_string();
    assert!(why.contains("T7") && why.contains("'CD'") && why.contains("center drill"), "{why}");
}
