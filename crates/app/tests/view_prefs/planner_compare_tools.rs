//! #8185: the per-chain overrides and the tool kinds of 2D Contour on both
//! planners, on the roughed round pocket. A bull nose plans on v1 and on v2,
//! and the V2 path passes the simulation with the real tool shape; the old
//! planner reads the overrides only on a DXF sketch source, so on picked
//! walls both planners plan a contour with an override row for each chain as
//! they plan it without; a tool kind that the 2D Contour tool law refuses is
//! refused on V2 too. Provenance: our own tests, specced from the issue's
//! acceptance checks; design record `docs/decisions/8185-v2-contour-overrides-tools.md`.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, cached, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::commands::{AddTool, EditOperationLinks, GenerateOperation, History};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::pathkernel::entry::HELIX_CORE;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, ChainOverride, ChainSide, Height, OpParams, tool_gate};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Operation;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

const BULL: &str = "BB-0600-R1";

fn add(world: &World, h: &mut History, name: &str) {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    h.execute(world, AddTool::new(world, name, t).expect("tool"));
}

/// The roughed pocket with `tool` in the library (the roughing stays on the
/// 6 mm end mill, the tool that V2 reads as the cleared material), and its
/// contour retargeted to `tool` by the command when the tool law takes it,
/// or else as a copy that names it.
fn on_tool(tool: &str) -> (World, History, Operation) {
    let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
    add(&world, &mut h, tool);
    match EditOperationLinks::new(&world, OP, Some(tool), None) {
        Ok(cmd) => h.execute(&world, cmd),
        Err(e) => assert!(e.to_string().contains("flat end mill or bull-nose"), "{tool}: the command refuses it by the tool law: {e}"),
    }
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    (world, h, Operation { tool: tool.to_string(), ..op })
}

/// The least distance of the floor feeds to the wall, and the largest
/// distance of a wall point to the nearest floor feed.
fn gouge_and_rest(path: &camcraft_app::cl::Toolpath) -> (f64, f64) {
    let cuts = floor_cuts(path);
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    let nearest = cuts.iter().map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
    let rest = (0..FACETS * 2)
        .map(|i| {
            let (a, b) = wall(i / 2);
            let t = (i % 2) as f64 * 0.5;
            let w = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            cuts.iter().map(|p| (p.0 - w.0).hypot(p.1 - w.1)).fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);
    (nearest, rest)
}

#[test]
fn a_bull_nose_contour_plans_on_v1_and_on_v2_and_passes_the_simulation_with_its_shape() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h, op) = on_tool(BULL);
    assert_eq!(tool_gate::tool_problem(&world, OP, &op), None, "the 2D Contour tool law takes a bull nose");
    set_planner_choice(&world, false);
    let v1 = operation::generate(&world, &op, OP);
    assert!(v1.is_ok(), "the old planner plans a bull nose: {:?}", v1.err());
    set_planner_choice(&world, true);
    let (path, _) = operation::generate(&world, &op, OP).unwrap_or_else(|e| panic!("V2 plans a bull nose: {e}"));
    let (nearest, rest) = gouge_and_rest(&path);
    assert!(nearest >= 3.0 - 0.005, "gouge: the tool centre comes to {nearest} of the wall");
    assert!(rest <= 3.0 + 0.01, "rest: a wall point is {rest} from the tool centre");
    let round = format!("the bull nose leaves a round of 1.000 mm at the foot of the wall: the wall is cut to its face down to Z{:.3}", FLOOR + 1.0);
    assert!(path.notes.contains(&round), "{:?}", path.notes);
    // The kernel gets the real shape: a helix of R 2.5 is wider than the flat
    // bottom of this bull nose (R 3 less its corner of 1), never a core left.
    let mut helix = op.clone();
    if let OpParams::Contour { entry, helix_radius, .. } = &mut helix.params {
        (*entry, *helix_radius) = (Entry3D::Helix, 2.5);
    }
    let Err(why) = operation::generate(&world, &helix, OP) else { panic!("V2 plans a helix wider than the flat bottom of the bull nose") };
    assert!(why.to_string().contains(HELIX_CORE), "{why}");
    // The same job through the command, the stock simulation with the real
    // bull nose, and the post hold.
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 generates the bull nose"));
    assert_eq!(cached(&world).as_ref(), Some(&path), "the command plans the same V2 path");
    let sim = simulate_document(&world).expect("the simulation judges the V2 path");
    assert_eq!(sim.dev.gouge_cells, 0, "the simulation with the bull nose finds a gouge of the V2 path");
    let held = verification_gate(&world);
    let hold = format!("{OP}: the path is experimental (DEBUGGING V2 PATHS) and cannot be posted - turn DEBUGGING V2 PATHS off and generate again");
    assert!(held.contains(&hold), "the post stays held: {held:?}");
}

/// #8185: a cut less deep than the corner radius. V2 plans it, and its note
/// says the round covers the whole depth, never a face down to a Z above the top.
#[test]
fn a_bull_nose_cut_less_deep_than_its_corner_says_the_round_covers_the_cut() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h, mut op) = on_tool(BULL);
    if let OpParams::Contour { top_z, .. } = &mut op.params {
        *top_z = Height::fixed(FLOOR + 0.5);
    }
    set_planner_choice(&world, true);
    let (path, _) = operation::generate(&world, &op, OP).unwrap_or_else(|e| panic!("V2 plans the shallow bull-nose cut: {e}"));
    let round = format!("the bull nose leaves a round of 1.000 mm at the foot of the wall: the round covers the full depth of the cut, Z{FLOOR:.3} to Z{:.3}, so no part of the wall is cut to its face", FLOOR + 0.5);
    assert!(path.notes.contains(&round), "{:?}", path.notes);
}

#[test]
fn a_contour_with_an_override_for_each_chain_plans_on_both_planners_as_without() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    let with = |rows: &[(Option<ChainSide>, bool)]| {
        let mut op = base.clone();
        if let OpParams::Contour { chain_overrides, .. } = &mut op.params {
            *chain_overrides = rows.iter().enumerate().map(|(k, &(side, reverse))| ChainOverride { entity: "part".into(), chain: ChainId(k as u128 + 1), side, reverse }).collect();
        }
        op
    };
    // An Inside, an Outside and a reverse-only row: the old planner reads
    // them on the chains of a DXF sketch only, and picked walls have none.
    let rows = with(&[(Some(ChainSide::Outside), true), (Some(ChainSide::Inside), false), (None, true)]);
    // A Left row (an open side) names no picked chain: the door of each job refuses it.
    let sided = with(&[(Some(ChainSide::Left), false)]);
    let mut refusals = Vec::new();
    for v2 in [false, true] {
        set_planner_choice(&world, v2);
        let (plain, _) = operation::generate(&world, &base, OP).unwrap_or_else(|e| panic!("V2 {v2}: plans without overrides: {e}"));
        let (over, _) = operation::generate(&world, &rows, OP).unwrap_or_else(|e| panic!("V2 {v2}: plans with an override row for each chain: {e}"));
        assert_eq!(over, plain, "V2 {v2}: the override rows of picked walls change no move");
        assert_eq!(plain.notes.iter().any(|n| n.contains("DEBUGGING V2 PATHS")), v2, "V2 {v2}: the planner asked for");
        let Err(why) = operation::generate(&world, &sided, OP) else { panic!("V2 {v2}: a Left row on picked walls plans") };
        refusals.push(why.to_string());
    }
    assert!(refusals[0].contains("per-chain override is not in this operation's selected chains"), "{}", refusals[0]);
    assert_eq!(refusals[0], refusals[1], "the same door refuses the Left row on both planners");
}

#[test]
fn a_ball_and_a_chamfer_mill_are_refused_on_v1_and_on_v2() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for tool in ["BN-0600", "CM-0600-90"] {
        let (world, _h, op) = on_tool(tool);
        // The door of the generate command, the same on both planners.
        let door = tool_gate::tool_problem(&world, OP, &op).unwrap_or_else(|| panic!("{tool}: the 2D Contour tool law refuses it"));
        assert!(door.contains("a 2D Contour operation cuts with a flat end mill or bull-nose"), "{tool}: {door}");
        // Past the door, V2 refuses it by name on its own.
        set_planner_choice(&world, true);
        let Err(why) = operation::generate(&world, &op, OP) else { panic!("{tool}: V2 plans it") };
        let why = why.to_string();
        assert!(why.contains("plans a flat end mill or a bull nose only") && why.contains("DEBUGGING V2 PATHS"), "{tool}: {why}");
    }
}
