//! #9207: pinning tests for rotary timing behaviour and memo-key completeness:
//! 1. `rapid` rate fallback when a rotary states no `feed`;
//! 2. a rapid move that turns a rotary adds no turn time (nor missing-rate note);
//! 3. the short way from A350 to A10;
//! 4. `est_note` in the MCP JSON of an operation (`get_job`);
//! 5. the missing-rate note on the setup sheet;
//! 6. the machine of a setup that has its own machine;
//! 7. `machine_rotary_digest` / `op_time_memo` distinguishes `turns_part`,
//!    `parent`, `rollover`, and `sign_convention`.
//!
//! Provenance: our own regression tests over our own commands and APIs.

use super::ok;
use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupMachine, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Machine, RotarySignConvention};
use camcraft_app::mcp;
use camcraft_app::model;
use camcraft_app::op_time::{self, ROTARY_RATE_MISSING_NOTE};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::setup_sheet;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_list::RAPID_MM_S;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::IdOperations;
use serde_json::{Value, json};

fn box_mesh() -> Mesh {
    let pt = Point3::new;
    let p = [
        pt(0.0, 0.0, 0.0), pt(40.0, 0.0, 0.0), pt(40.0, 40.0, 0.0), pt(0.0, 40.0, 0.0),
        pt(0.0, 0.0, 10.0), pt(40.0, 0.0, 10.0), pt(40.0, 40.0, 10.0), pt(0.0, 40.0, 10.0),
    ];
    let idx = [
        (0, 2, 1), (0, 3, 2), (4, 5, 6), (4, 6, 7), (0, 1, 5), (0, 5, 4),
        (2, 3, 7), (2, 7, 6), (1, 2, 6), (1, 6, 5), (3, 0, 4), (3, 4, 7),
    ];
    Mesh::from_facets(idx.into_iter().map(|(a, b, c)| Triangle::new(p[a], p[b], p[c])).collect())
}

fn rotary_a_machine(model: &str, feed: Option<f64>, rapid: Option<f64>) -> Machine {
    let ax = AxisLimits {
        name: "A".into(),
        rotary: true,
        axis: Some([1.0, 0.0, 0.0]),
        feed,
        rapid,
        ..AxisLimits::default()
    };
    Machine { model: model.into(), axes: vec![ax], ..Machine::default() }
}

fn a_turn_90_moves() -> Vec<Move> {
    vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(1.0, 0.0, 10.0), Some(1200.0))
            .with_axis([0.0, -1.0, 0.0]),
    ]
}

fn face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        stepover: 4.0,
        clearance_z: Height::fixed(20.0),
        cut_z: Height::fixed(9.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: Default::default(),
        tilt: None,
        picks: Default::default(),
    }
}

/// Build a world with a setup `S`, a current generated facing op `Op1`,
/// and replace its cached moves with a 90 deg A-axis cut while keeping
/// its status `Ok`.
fn setup_with_current_rotary_op(machine: &Machine) -> (flecs_ecs::prelude::World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    camcraft_app::machine::set(&world, "m.mch", Some(machine));
    h.execute(&world, ImportModel::from_mesh("part", box_mesh()));
    h.execute(&world, ok(CreateSetup::new(&world, Some("S"), None), "setup"));
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, ok(SetStock::new(&world, stock, Location::default()), "stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("EM-0600-4FL");
    h.execute(&world, ok(AddTool::new(&world, "em", tool), "tool"));
    h.execute(&world, ok(CreateOperation::new(&world, "Op1", "em", SrcRef::Entity("part".into()), face_params()), "op"));
    h.execute(&world, ok(GenerateOperation::new(&world, "Op1"), "gen"));
    let e = model::find_by_name(&world, "Op1").expect("Op1");
    world.entity_from_id(e).set(Toolpath::new(ClPath { moves: a_turn_90_moves(), ..Default::default() }, Vec::new()));
    (world, h)
}

#[test]
fn rapid_rate_fallback_when_rotary_states_no_feed() {
    let world = camcraft_app::world::new_world();
    // No feed stated, only rapid = 720 deg/min -> 90 deg takes 7.5 s.
    let m = rotary_a_machine("Rapid-only A", None, Some(720.0));
    camcraft_app::machine::set(&world, "rapid-only.mch", Some(&m));
    let e = world
        .entity()
        .set(Toolpath::new(ClPath { moves: a_turn_90_moves(), ..Default::default() }, Vec::new()))
        .id();
    let t = op_time::cached(&world, &e).expect("rapid-fallback time");
    assert!(!t.rotary_rate_missing, "rapid rate satisfies rotary rate lookup: {t:?}");
    assert!((t.cut_s - 7.5).abs() < 1e-9, "90 deg at rapid 720 deg/min = 7.5 s: {t:?}");
}

#[test]
fn rapid_move_turning_rotary_adds_no_turn_time_or_missing_note() {
    let world = camcraft_app::world::new_world();
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, 20.0), None)
            .with_axis([0.0, 0.0, 1.0]),
        // Rapid turns A by 90 deg over 10 mm linear (0.1 s rapid; 15 s if wrongly timed as rotary).
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 20.0), Point3::new(10.0, 0.0, 20.0), None)
            .with_axis([0.0, -1.0, 0.0]),
        // Cutting move holds the same axis over 60 mm at 600 mm/min = 6.0 s.
        Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 20.0), Point3::new(70.0, 0.0, 20.0), Some(600.0))
            .with_axis([0.0, -1.0, 0.0]),
    ];
    let e = world
        .entity()
        .set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new()))
        .id();

    let rated = rotary_a_machine("Rated A", Some(360.0), None);
    camcraft_app::machine::set(&world, "rated.mch", Some(&rated));
    let t_rated = op_time::cached(&world, &e).expect("rated rapid turn");
    assert!((t_rated.rapid_s - 10.0 / RAPID_MM_S).abs() < 1e-9, "rapid adds no turn time: {t_rated:?}");
    assert!((t_rated.cut_s - 6.0).abs() < 1e-9, "cut holds axis, pure linear 6 s: {t_rated:?}");
    assert!(!t_rated.rotary_rate_missing);

    let unrated = rotary_a_machine("Unrated A", None, None);
    camcraft_app::machine::set(&world, "unrated.mch", Some(&unrated));
    let t_unrated = op_time::cached(&world, &e).expect("unrated rapid turn");
    assert!((t_unrated.rapid_s - 10.0 / RAPID_MM_S).abs() < 1e-9);
    assert!((t_unrated.cut_s - 6.0).abs() < 1e-9);
    assert!(!t_unrated.rotary_rate_missing, "rapid turn must not flag missing rate: {t_unrated:?}");
}

#[test]
fn short_way_from_a350_to_a10() {
    let world = camcraft_app::world::new_world();
    let m = rotary_a_machine("A 360", Some(360.0), None);
    camcraft_app::machine::set(&world, "a360.mch", Some(&m));

    // A = 350 deg (-10 deg) -> A = 10 deg (+10 deg): 20 deg short way, NOT 340 deg.
    let s10 = 10.0_f64.to_radians().sin();
    let c10 = 10.0_f64.to_radians().cos();
    let a350 = [0.0, s10, c10];
    let a10 = [0.0, -s10, c10];
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis(a350),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.1, 0.0, 10.0), Some(1200.0))
            .with_axis(a10),
    ];
    let e = world
        .entity()
        .set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new()))
        .id();
    let t = op_time::cached(&world, &e).expect("A350->A10 time");
    let want = 60.0 * 20.0 / 360.0;
    assert!((t.cut_s - want).abs() < 1e-6, "A350->A10 must take 20 deg ({want:.4} s), got {t:?}");
}

#[test]
fn operation_json_carries_est_note_when_rotary_rate_missing() {
    let unrated = rotary_a_machine("Unrated A", None, None);
    let (world, mut h) = setup_with_current_rotary_op(&unrated);
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "get_job", "arguments": {} }
    })
    .to_string();

    let read_op = |w: &flecs_ecs::prelude::World, hist: &mut History| -> Value {
        let ans = mcp::answer_live(w, hist, None, &req);
        let wire: Value = serde_json::from_str(ans.reply.as_deref().expect("reply")).expect("json");
        let text = wire["result"]["content"][0]["text"].as_str().expect("tool text");
        let job: Value = serde_json::from_str(text).expect("job json");
        job["operations"]
            .as_array()
            .expect("operations")
            .iter()
            .find(|o| o["key"] == "Op1")
            .cloned()
            .expect("Op1 in get_job")
    };

    let op_unrated = read_op(&world, &mut h);
    assert_eq!(op_unrated["est_note"], json!(ROTARY_RATE_MISSING_NOTE), "est_note expected: {op_unrated}");

    let rated = rotary_a_machine("Rated A", Some(360.0), None);
    camcraft_app::machine::set(&world, "rated.mch", Some(&rated));
    let op_rated = read_op(&world, &mut h);
    assert!(op_rated.get("est_note").is_none(), "rated rotary clears est_note: {op_rated}");
}

#[test]
fn setup_sheet_carries_note_when_rotary_rate_missing() {
    let unrated = rotary_a_machine("Unrated A", None, None);
    let (world, _h) = setup_with_current_rotary_op(&unrated);

    let sheet_unrated = ok(setup_sheet::render(&world, Some("S")), "render unrated sheet");
    assert!(
        sheet_unrated.contains(ROTARY_RATE_MISSING_NOTE),
        "setup sheet must carry missing-rate note:\n{sheet_unrated}"
    );

    let rated = rotary_a_machine("Rated A", Some(360.0), None);
    camcraft_app::machine::set(&world, "rated.mch", Some(&rated));
    let sheet_rated = ok(setup_sheet::render(&world, Some("S")), "render rated sheet");
    assert!(
        !sheet_rated.contains(ROTARY_RATE_MISSING_NOTE),
        "rated rotary must clear note on setup sheet:\n{sheet_rated}"
    );
}

#[test]
fn setup_with_own_machine_uses_its_own_rotary_rate() {
    // Document machine has no rotary rate; Setup2 mounts its own machine with A feed = 720 deg/min.
    let doc_unrated = rotary_a_machine("Doc unrated", None, None);
    let (world, mut h) = setup_with_current_rotary_op(&doc_unrated);
    h.execute(&world, ok(CreateSetup::new(&world, Some("S2"), None), "setup S2"));
    let s2_fast = rotary_a_machine("S2 fast", Some(720.0), None);
    h.execute(
        &world,
        ok(SetSetupMachine::new(&world, "S2", Some(("s2.mch".into(), Some(s2_fast)))), "mount S2"),
    );
    h.execute(&world, ok(ActivateSetup::new(&world, Some("S2")), "activate S2"));
    h.execute(
        &world,
        ok(CreateOperation::new(&world, "Op2", "em", SrcRef::Entity("part".into()), face_params()), "op2"),
    );
    let e2 = model::find_by_name(&world, "Op2").expect("Op2");
    world.entity_from_id(e2).set(Toolpath::new(
        ClPath { moves: a_turn_90_moves(), ..Default::default() },
        Vec::new(),
    ));

    let e1 = model::find_by_name(&world, "Op1").expect("Op1");
    let t1 = op_time::cached(&world, &e1).expect("S1 time");
    let t2 = op_time::cached(&world, &e2).expect("S2 time");
    assert!(t1.rotary_rate_missing, "S1 inherits unrated document machine: {t1:?}");
    assert!(!t2.rotary_rate_missing, "S2 uses its own rated machine: {t2:?}");
    assert!((t2.cut_s - 7.5).abs() < 1e-9, "S2 90 deg at 720 deg/min = 7.5 s: {t2:?}");
}

#[test]
fn memo_key_distinguishes_turns_part_parent_rollover_and_sign_convention() {
    let world = camcraft_app::world::new_world();

    // Compound tilt move where AOuter (Rx*Ry*Z) and Letters (Ry*Rx*Z) yield different (A, B).
    let norm = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let tilt_moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis(norm([0.1, -0.1, 0.99])),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.5, 0.0, 10.0), Some(6000.0))
            .with_axis(norm([0.6, -0.6, 0.52])),
    ];
    let e_tilt = world
        .entity()
        .set(Toolpath::new(ClPath { moves: tilt_moves, ..Default::default() }, Vec::new()))
        .id();

    let ab_machine = |a_tp: Option<bool>, b_tp: Option<bool>, a_parent: Option<&str>, b_parent: Option<&str>| Machine {
        model: "AB".into(),
        axes: vec![
            AxisLimits {
                name: "A".into(),
                rotary: true,
                axis: Some([1.0, 0.0, 0.0]),
                feed: Some(360.0),
                turns_part: a_tp,
                parent: a_parent.map(str::to_owned),
                ..AxisLimits::default()
            },
            AxisLimits {
                name: "B".into(),
                rotary: true,
                axis: Some([0.0, 1.0, 0.0]),
                feed: Some(180.0),
                turns_part: b_tp,
                parent: b_parent.map(str::to_owned),
                ..AxisLimits::default()
            },
        ],
        ..Machine::default()
    };

    // 1. Differing ONLY in `turns_part`: (true, false) -> AOuter vs (false, true) -> Letters.
    let m_aouter = ab_machine(Some(true), Some(false), None, Some("A"));
    let m_letters = ab_machine(Some(false), Some(true), None, Some("A"));
    camcraft_app::machine::set(&world, "tp1.mch", Some(&m_aouter));
    let t_aouter = op_time::cached(&world, &e_tilt).expect("AOuter time");
    camcraft_app::machine::set(&world, "tp2.mch", Some(&m_letters));
    let t_letters = op_time::cached(&world, &e_tilt).expect("Letters time");
    assert!(
        (t_aouter.cut_s - t_letters.cut_s).abs() > 0.1,
        "turns_part must invalidate memo: AOuter={t_aouter:?} vs Letters={t_letters:?}"
    );

    // 2. Differing ONLY in `parent`: head chain with B on A (AOuter) vs A on B (Letters).
    let m_b_on_a = ab_machine(Some(false), Some(false), None, Some("A"));
    let m_a_on_b = ab_machine(Some(false), Some(false), Some("B"), None);
    camcraft_app::machine::set(&world, "p1.mch", Some(&m_b_on_a));
    let t_p1 = op_time::cached(&world, &e_tilt).expect("B-on-A time");
    camcraft_app::machine::set(&world, "p2.mch", Some(&m_a_on_b));
    let t_p2 = op_time::cached(&world, &e_tilt).expect("A-on-B time");
    assert!(
        (t_p1.cut_s - t_p2.cut_s).abs() > 0.1,
        "parent must invalidate memo: B-on-A={t_p1:?} vs A-on-B={t_p2:?}"
    );

    // 3. Differing ONLY in `rollover`: B crosses +-180 seam (multi-turn unwound vs wrapped jump).
    let b_seam_moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis(norm([0.1, 0.0, -0.995])),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.5, 0.0, 10.0), Some(6000.0))
            .with_axis(norm([-0.1, 0.0, -0.995])),
    ];
    let e_seam = world
        .entity()
        .set(Toolpath::new(ClPath { moves: b_seam_moves, ..Default::default() }, Vec::new()))
        .id();
    let mut m_roll_false = ab_machine(Some(true), Some(true), None, Some("A"));
    m_roll_false.axes[1].rollover = Some(false);
    let mut m_roll_true = m_roll_false.clone();
    m_roll_true.axes[1].rollover = Some(true);
    camcraft_app::machine::set(&world, "r1.mch", Some(&m_roll_false));
    let t_r1 = op_time::cached(&world, &e_seam).expect("rollover=false time");
    camcraft_app::machine::set(&world, "r2.mch", Some(&m_roll_true));
    let t_r2 = op_time::cached(&world, &e_seam).expect("rollover=true time");
    assert!(
        (t_r1.cut_s - t_r2.cut_s).abs() > 10.0,
        "rollover must invalidate memo: false={t_r1:?} vs true={t_r2:?}"
    );

    // 4a. Differing ONLY in machine-level `sign_convention`: asymmetric A travel forces alternate
    // branch under TableRh (pose 1 A ~ +12 deg fits [-20, 180] in both; pose 2 A ~ +32 deg flips).
    let mut m_tool_rh = ab_machine(Some(true), Some(false), None, Some("A"));
    m_tool_rh.axes[0].travel = Some((-20.0, 180.0));
    m_tool_rh.sign_convention = Some(RotarySignConvention::ToolRh);
    let mut m_table_rh = m_tool_rh.clone();
    m_table_rh.sign_convention = Some(RotarySignConvention::TableRh);
    let sign_moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
            .with_axis(norm([0.2, -0.2, 0.96])),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.5, 0.0, 10.0), Some(6000.0))
            .with_axis(norm([0.3, -0.5, 0.81])),
    ];
    let e_sign = world
        .entity()
        .set(Toolpath::new(ClPath { moves: sign_moves, ..Default::default() }, Vec::new()))
        .id();
    camcraft_app::machine::set(&world, "sc1.mch", Some(&m_tool_rh));
    let t_sc1 = op_time::cached(&world, &e_sign).expect("ToolRh time");
    camcraft_app::machine::set(&world, "sc2.mch", Some(&m_table_rh));
    let t_sc2 = op_time::cached(&world, &e_sign).expect("TableRh time");
    assert!((t_sc1.cut_s - t_sc2.cut_s).abs() > 10.0, "machine sign_convention must invalidate memo: {t_sc1:?} vs {t_sc2:?}");

    // 4b. Differing ONLY in per-axis `axes[0].sign_convention` (machine-level None).
    let mut m_ax_tool = ab_machine(Some(true), Some(false), None, Some("A"));
    m_ax_tool.axes[0].travel = Some((-20.0, 180.0));
    m_ax_tool.axes[0].sign_convention = Some(RotarySignConvention::ToolRh);
    let mut m_ax_table = m_ax_tool.clone();
    m_ax_table.axes[0].sign_convention = Some(RotarySignConvention::TableRh);
    camcraft_app::machine::set(&world, "sca1.mch", Some(&m_ax_tool));
    let t_sca1 = op_time::cached(&world, &e_sign).expect("axis ToolRh time");
    camcraft_app::machine::set(&world, "sca2.mch", Some(&m_ax_table));
    let t_sca2 = op_time::cached(&world, &e_sign).expect("axis TableRh time");
    assert!((t_sca1.cut_s - t_sca2.cut_s).abs() > 10.0, "axis sign_convention must invalidate memo: {t_sca1:?} vs {t_sca2:?}");
}
