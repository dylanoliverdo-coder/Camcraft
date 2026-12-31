//! #9099: estimated cutting time holds rotary-turning moves to the
//! machine file's rotary axis rate (matching the G93 post rule), leaves
//! non-rotary operations unchanged, and emits a note when the machine
//! file states no rate for the rotary being turned.
//!
//! Provenance: our own integration tests over our own commands, machine
//! definitions, and post processor.
//!
//! Gate map (M4.4): covers app::tool_list, app::op_time, app::op_time_memo, app::program_time, app::setup_mount, app::setup_sheet, app::posting, motion::multiaxis.

use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine,
    SelectPost, SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::op_time::{self, ROTARY_RATE_MISSING_NOTE};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::program_time::{self, NOT_COUNTED};
use camcraft_app::schema::{Location, PostRef, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_list::{self, RAPID_MM_S};
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::IdOperations;
use std::f64::consts::PI;

#[path = "rotary_time_9099/pins.rs"]
mod pins;

fn ok<T, E: std::fmt::Display>(r: Result<T, E>, why: &str) -> T {
    r.unwrap_or_else(|e| panic!("{why}: {e}"))
}

/// Plain hexagon bar: corner radius 10 mm, X 0..30, axis on Y0 Z0.
fn hex_bar_triangles() -> Vec<Triangle> {
    let p: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let a = PI * (k as f64) / 3.0;
            (10.0 * a.cos(), 10.0 * a.sin())
        })
        .collect();
    let mut tris = Vec::with_capacity(24);
    let pt = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    for k in 0..6 {
        let a = p[k];
        let b = p[(k + 1) % 6];
        tris.push(Triangle::new(pt(0.0, a.0, a.1), pt(30.0, b.0, b.1), pt(30.0, a.0, a.1)));
        tris.push(Triangle::new(pt(0.0, a.0, a.1), pt(0.0, b.0, b.1), pt(30.0, b.0, b.1)));
        tris.push(Triangle::new(pt(0.0, 0.0, 0.0), pt(0.0, b.0, b.1), pt(0.0, a.0, a.1)));
        tris.push(Triangle::new(pt(30.0, 0.0, 0.0), pt(30.0, a.0, a.1), pt(30.0, b.0, b.1)));
    }
    tris
}

/// Parse the total cutting time (seconds) stated by the G93 and G94 G1
/// F words of a posted NC program.
fn posted_feed_secs(nc: &str) -> f64 {
    let mut g93 = false;
    let mut motion: Option<u8> = None;
    let mut f: Option<f64> = None;
    let mut pos = [0.0f64; 4]; // X, Y, Z, A
    let mut mins = 0.0f64;

    for raw in nc.lines() {
        let line = strip_comments(raw);
        if line.contains("G53") {
            continue;
        }
        let mut next = pos;
        for w in line.split_whitespace() {
            match w {
                "G93" => g93 = true,
                "G94" => g93 = false,
                "G0" => motion = Some(0),
                "G1" => motion = Some(1),
                _ => {
                    let mut chars = w.chars();
                    let Some(letter) = chars.next() else { continue };
                    let Ok(val) = chars.as_str().parse::<f64>() else { continue };
                    match letter {
                        'X' => next[0] = val,
                        'Y' => next[1] = val,
                        'Z' => next[2] = val,
                        'A' => next[3] = val,
                        'F' => f = Some(val),
                        _ => {}
                    }
                }
            }
        }
        if motion == Some(1)
            && next != pos
            && let Some(feed) = f.filter(|v| *v > 0.0)
        {
            if g93 {
                mins += 1.0 / feed;
            } else {
                let dx = next[0] - pos[0];
                let dy = next[1] - pos[1];
                let dz = next[2] - pos[2];
                let lin = (dx * dx + dy * dy + dz * dz).sqrt();
                let da = (next[3] - pos[3]).abs();
                let dist = if lin > 0.0 { lin } else { da };
                mins += dist / feed;
            }
        }
        pos = next;
    }
    mins * 60.0
}

fn strip_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0usize;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

#[test]
fn rotary_contour_estimate_matches_posted_g93_and_g94_time() {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ok(LoadMachine::builtin(&world, "Tormach 770MX + microARC 4"), "machine"),
    );
    h.execute(
        &world,
        ok(SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())), "post"),
    );
    h.execute(
        &world,
        ImportModel::from_mesh("part", Mesh::from_facets(hex_bar_triangles())),
    );
    h.execute(&world, ok(CreateSetup::new(&world, Some("S"), None), "setup"));
    h.execute(
        &world,
        ok(
            SetStock::new(
                &world,
                StockShape::Cylinder { diameter: 20.0, height: 30.0 },
                Location {
                    pos: Point3::new(0.0, 0.0, 0.0),
                    rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2),
                },
            ),
            "stock",
        ),
    );
    h.execute(
        &world,
        ok(SetSetupWcsFromPivot::new(&world, "S", Some([0.0; 3])), "pivot"),
    );
    let mut ball = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("BN-0600 catalog tool");
    ball.rpm = 10_000.0;
    ball.feed = 1200.0;
    h.execute(&world, ok(AddTool::new(&world, "ball", ball), "tool"));
    let params = OpParams::RotaryContour {
        pass_lead: Default::default(),
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(0.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: Some([1.0, 0.0, 0.0]),
        picks: Default::default(),
    };
    h.execute(
        &world,
        ok(
            CreateOperation::new(
                &world,
                "Rings",
                "ball",
                SrcRef::Entity("part".into()),
                params,
            ),
            "op",
        ),
    );
    h.execute(&world, ok(GenerateOperation::new(&world, "Rings"), "generate"));

    let posted = ok(posting::post_setup_unwritten(&world), "post");
    let nc_secs = posted_feed_secs(&posted.program);
    let pt = program_time::program(&world);
    let cut_s = pt.cut_s();

    // Posted F words are >30 min (linear-only without A rate would be ~3-4 min);
    // estimate must match the posted F-word time closely.
    assert!(nc_secs > 1800.0, "expected >30 min posted program, got {nc_secs:.1} s");
    let rel_err = (cut_s - nc_secs).abs() / nc_secs;
    assert!(
        rel_err < 0.02,
        "cut_s ({cut_s:.1} s) should match posted F-word time ({nc_secs:.1} s), rel_err={rel_err:.4}"
    );
    assert!(!pt.rotary_rate_missing(), "Tormach microARC 4 states A rate 360 deg/min");
    assert_eq!(pt.not_counted_text(), NOT_COUNTED);
    assert!(program_time::counted().contains("rotary axis rate"));

    let rows = tool_list::for_setup(&world, Some("S"));
    assert_eq!(rows.len(), 1);
    assert!((rows[0].cut_min * 60.0 - cut_s).abs() < 1e-6);
}

#[test]
fn non_rotary_and_indexed_operations_keep_exact_linear_estimate() {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ok(LoadMachine::builtin(&world, "Tormach 770MX + microARC 4"), "machine"),
    );

    // Pure 3-axis path: 100 mm rapid + 120 mm feed at 600 mm/min = 1.0 s rapid, 12.0 s cut.
    let moves_3ax = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 20.0), Point3::new(100.0, 0.0, 20.0), None),
        Move::new(MoveKind::Feed, Point3::new(100.0, 0.0, 20.0), Point3::new(220.0, 0.0, 20.0), Some(600.0)),
    ];
    let e3 = world.entity().set(Toolpath::new(ClPath { moves: moves_3ax, ..Default::default() }, Vec::new())).id();
    let t3 = op_time::cached(&world, &e3).expect("3-axis op time");
    assert!((t3.cut_s - 12.0).abs() < 1e-9, "{t3:?}");
    assert!((t3.rapid_s - 100.0 / RAPID_MM_S).abs() < 1e-9, "{t3:?}");
    assert!(!t3.rotary_rate_missing, "{t3:?}");

    // 3+2 indexed path: constant tilted axis across all moves (no rotary turn during cut).
    let tilt = [0.0, -(45.0_f64.to_radians().sin()), 45.0_f64.to_radians().cos()];
    let moves_3p2 = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 20.0), Point3::new(10.0, 0.0, 20.0), None).with_axis(tilt),
        Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 20.0), Point3::new(70.0, 0.0, 20.0), Some(600.0)).with_axis(tilt),
    ];
    let e_idx = world.entity().set(Toolpath::new(ClPath { moves: moves_3p2, ..Default::default() }, Vec::new())).id();
    let t_idx = op_time::cached(&world, &e_idx).expect("3+2 op time");
    assert!((t_idx.cut_s - 6.0).abs() < 1e-9, "{t_idx:?}");
    assert!(!t_idx.rotary_rate_missing, "{t_idx:?}");
}

#[test]
fn unrated_rotary_emits_note_and_updates_when_rate_is_added() {
    let world = camcraft_app::world::new_world();
    let unrated_machine = Machine {
        model: "Unrated 4-axis".into(),
        axes: vec![AxisLimits {
            name: "A".into(),
            rotary: true,
            axis: Some([1.0, 0.0, 0.0]),
            feed: None,
            rapid: None,
            ..AxisLimits::default()
        }],
        ..Machine::default()
    };
    camcraft_app::machine::set(&world, "unrated.mch", Some(&unrated_machine));

    // A cutting move turning A by 90 deg over a 1 mm linear move at 1200 mm/min (0.05 s linear).
    let a0 = [0.0, 0.0, 1.0];
    let a90 = [0.0, -1.0, 0.0];
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None).with_axis(a0),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(1.0, 0.0, 10.0), Some(1200.0)).with_axis(a90),
    ];
    let e = world.entity().set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new())).id();

    let t_unrated = op_time::cached(&world, &e).expect("unrated op time");
    assert!(t_unrated.rotary_rate_missing, "unrated rotary must set rotary_rate_missing");
    assert!((t_unrated.cut_s - 0.05).abs() < 1e-9, "falls back to linear time: {t_unrated:?}");

    let pt = program_time::ProgramTime {
        ops: vec![program_time::OpCut {
            key: "R".into(),
            name: "R".into(),
            tool: "T1".into(),
            time: Some(t_unrated),
        }],
        tool_changes: 1,
    };
    assert!(pt.rotary_rate_missing());
    let json = pt.to_json();
    assert!(
        json["not_counted"].as_str().is_some_and(|s| s.contains(ROTARY_RATE_MISSING_NOTE)),
        "program_time.not_counted must carry the missing-rate note: {json}"
    );
    assert_eq!(json["operations"][0]["note"], serde_json::json!(ROTARY_RATE_MISSING_NOTE));

    // Now mount a machine with A feed = 360 deg/min: 90 deg at 360 deg/min = 15.0 s!
    let mut rated_machine = unrated_machine;
    rated_machine.axes[0].feed = Some(360.0);
    camcraft_app::machine::set(&world, "rated.mch", Some(&rated_machine));

    let t_rated = op_time::cached(&world, &e).expect("rated op time");
    assert!(!t_rated.rotary_rate_missing, "rated rotary clears rotary_rate_missing");
    assert!((t_rated.cut_s - 15.0).abs() < 1e-9, "90 deg at 360 deg/min is 15 s: {t_rated:?}");
}

#[test]
fn pure_rotary_and_c_axis_moves_respect_stated_rotary_rate() {
    let world = camcraft_app::world::new_world();
    let machine = Machine {
        model: "A+C test".into(),
        axes: vec![
            AxisLimits {
                name: "A".into(),
                rotary: true,
                axis: Some([1.0, 0.0, 0.0]),
                feed: Some(360.0),
                ..AxisLimits::default()
            },
            AxisLimits {
                name: "C".into(),
                rotary: true,
                axis: Some([0.0, 0.0, 1.0]),
                feed: Some(720.0),
                ..AxisLimits::default()
            },
        ],
        ..Machine::default()
    };
    camcraft_app::machine::set(&world, "ac.mch", Some(&machine));

    // Pure rotary A feed (from == to, 180 deg turn at 360 deg/min = 30.0 s).
    let a_moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), Some(1200.0))
            .with_axis([0.0, 0.0, -1.0]),
    ];
    let ea = world.entity().set(Toolpath::new(ClPath { moves: a_moves, ..Default::default() }, Vec::new())).id();
    let ta = op_time::cached(&world, &ea).expect("pure A time");
    assert!((ta.cut_s - 30.0).abs() < 1e-9, "180 deg at 360 deg/min is 30 s: {ta:?}");
    assert!(!ta.rotary_rate_missing);

    // Unwrapped C-axis feed (0 -> 720 deg at 720 deg/min = 60.0 s).
    let c_moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), None).with_rotary(0.0),
        Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 0.0, -1.0), Some(600.0)).with_rotary(720.0),
    ];
    let ec = world.entity().set(Toolpath::new(ClPath { moves: c_moves, ..Default::default() }, Vec::new())).id();
    let tc = op_time::cached(&world, &ec).expect("C-axis time");
    assert!((tc.cut_s - 60.0).abs() < 1e-9, "720 deg at 720 deg/min is 60 s: {tc:?}");
    assert!(!tc.rotary_rate_missing);

    // Same XYZ/feed/dwell with a different C turn must not collide in op_time_memo.
    let c_moves_2 = vec![
        Move::new(MoveKind::Rapid, Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), None).with_rotary(0.0),
        Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 0.0, -1.0), Some(600.0)).with_rotary(360.0),
    ];
    let ec2 = world.entity().set(Toolpath::new(ClPath { moves: c_moves_2, ..Default::default() }, Vec::new())).id();
    let tc2 = op_time::cached(&world, &ec2).expect("second C-axis time");
    assert!((tc2.cut_s - 30.0).abs() < 1e-9, "360 deg at 720 deg/min is 30 s: {tc2:?}");
}
