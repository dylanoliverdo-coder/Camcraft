//! #7667: the rotary verify reads the letters that the post writes. The
//! ellipsoid's Rotary Contour rings step onto the axis ±Y, where the
//! pose letter B jumps from 0 to 180:
//!
//! - on a machine with one A rotary the post turns A alone, and the
//!   program verifies clean and posts no B;
//! - on a pair with A outer the joints keep B there: a finding stands
//!   only where the solved joints themselves turn B;
//! - on a pair with B outer the control turns B 180 degrees inside the
//!   cut and leans the flute into the part: the verify reports it and
//!   the post refuses;
//! - a program judged clean on one chain is judged again on another.
//!
//! Provenance: our own fixtures, machine files and posts. No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::machine::tilt_chain::path_joints;
use camcraft_app::machine::{Machine, parse_mch};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, operation, posting};

use super::rotary_parallel_non_round::{MICROARC, ellipsoid};

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");

/// The shipped tilt head with 200 degrees of travel either way and the
/// rotary named `outer` carrying the other.
fn tilt_head(outer: &str) -> Machine {
    let mut m = parse_mch(include_str!("../../../../assets/machines/tilthead.mch")).expect("tilt head");
    m.model = format!("TILT HEAD, {outer} OUTER");
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.travel = Some((-200.0, 200.0));
        a.parent = (a.name != outer).then(|| outer.to_owned());
    }
    m
}

/// The ellipsoid's ring finish of `rotary_contour_non_round`, its line
/// stated on the operation (the tilt head states no part line).
fn world_on(mount: impl FnOnce(&World) -> LoadMachine) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, mount(&world));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(ellipsoid())));
    let stock = StockShape::FromModel { source: "bar".into() };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let params = OpParams::RotaryContour {
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-4.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: Some([1.0, 0.0, 0.0]),
        pass_lead: Default::default(),
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "RC", "BN-0600", SrcRef::Entity("bar".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "RC").expect("generate"));
    world
}

fn blocking(world: &World) -> Vec<Warning> {
    let e = model::find_by_name(world, "RC").expect("op");
    let cached = model::toolpath_of(world, &e).expect("a cached path");
    cached.warnings.into_iter().filter(|w| w.blocks_post()).collect()
}

/// The blocking findings that the post, the verify tool and the rows read
/// on the machine that is mounted now.
fn live(world: &World) -> usize {
    let e = model::find_by_name(world, "RC").expect("op");
    operation::first_traverse_entity_warnings(world, &e).iter().filter(|w| w.blocks_post()).count()
}

/// The program the post script writes, or its refusal.
fn post(world: &World, name: &str, cps: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-7667-{}-{name}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, cps);
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    posted.map(|_| text.expect("a written program"))
}

/// The words of `letter` in the program's motion blocks, in order.
fn words(nc: &str, letter: char) -> Vec<f64> {
    nc.lines()
        .filter(|l| !l.trim_start().starts_with(['(', '%']))
        .flat_map(str::split_whitespace)
        .filter_map(|w| w.strip_prefix(letter).and_then(|v| v.parse().ok()))
        .collect()
}

#[test]
fn a_lone_a_table_posts_the_rings_with_no_b_and_a_that_counts_on() {
    let world = world_on(|w| LoadMachine::builtin(w, MICROARC).expect("machine"));
    assert_eq!(blocking(&world), vec![], "A alone turns: nothing leans into the part");
    let nc = post(&world, "lone", TORMACH).unwrap_or_else(|e| panic!("posts: {e}"));
    assert!(words(&nc, 'B').is_empty(), "no B word on a machine that has no B");
    // The very words the verdict read: no step jumps, through ±Y too.
    let a = words(&nc, 'A');
    assert!(a.len() > 100, "a turning program: {} A words", a.len());
    let widest = a.windows(2).skip(1).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    assert!(widest < 20.0, "A steps round, {widest} degrees at most");
}

#[test]
fn a_pair_with_a_outer_reports_only_the_turns_that_its_joints_make() {
    let machine = tilt_head("A");
    let world = world_on(|w| LoadMachine::new(w, "a.mch".into(), Some(machine.clone())).expect("machine"));
    let e = model::find_by_name(&world, "RC").expect("op");
    let path = model::toolpath_of(&world, &e).expect("a cached path").path;
    // The joints that the post writes, solved by the post's own law.
    let b: Vec<Option<f64>> = path_joints(&machine, &path).into_iter().map(|j| j.and_then(Result::ok).map(|s| s.joints[1])).collect();
    let found: Vec<usize> = blocking(&world)
        .iter()
        .map(|w| match w {
            Warning::Gouge { at } => *at,
            other => panic!("only the flute is read: {other:?}"),
        })
        .collect();
    // A 200 degree travel cannot take a whole turn, so the solver changes
    // branch once a ring and the block that comes back upright (A0 B0)
    // turns B 180 degrees in the cut: a motion of the posted words.
    assert!(!found.is_empty(), "the branch change is read");
    for &at in &found {
        let turn = b[at].zip(b[at - 1]).map(|(x, y)| (x - y).abs());
        assert_eq!(turn, Some(180.0), "move {at}: a finding only where the joint B turns");
    }
    // The letter B jumps at the steps onto ±Y; the joint B does not.
    let letter = |i: usize| path.moves[i].axis.map(camcraft_app::cl::axis_to_angles);
    let onto_y: Vec<usize> = (1..path.moves.len())
        .filter(|&i| letter(i).zip(letter(i - 1)).is_some_and(|(x, y)| x[0].abs() > 89.9 && (x[1] - y[1]).abs() > 90.0))
        .collect();
    assert!(onto_y.len() >= 10, "the rings step onto ±Y: {}", onto_y.len());
    assert!(onto_y.iter().all(|i| !found.contains(i)), "no finding there: {onto_y:?} in {found:?}");
    post(&world, "a-outer", FANUC).expect_err("the branch change is refused");
}

#[test]
fn a_pair_with_b_outer_reports_the_turn_of_b_and_the_post_refuses() {
    let world = world_on(|w| LoadMachine::new(w, "b.mch".into(), Some(tilt_head("B"))).expect("machine"));
    let found = blocking(&world);
    assert_eq!(found.len(), 10, "one for each step onto ±Y: {found:?}");
    assert!(found.iter().all(|w| matches!(w, Warning::Gouge { .. })), "{found:?}");
    let why = post(&world, "b-outer", FANUC).expect_err("a program that swings B into the part never posts");
    assert!(why.contains("RC"), "the refusal names the operation: {why}");
}

#[test]
fn a_program_judged_on_one_chain_is_judged_again_on_another() {
    let world = world_on(|w| LoadMachine::builtin(w, MICROARC).expect("machine"));
    assert_eq!(blocking(&world), vec![]);
    let nc = post(&world, "before", TORMACH).unwrap_or_else(|e| panic!("posts: {e}"));
    let mount = LoadMachine::new(&world, "b.mch".into(), Some(tilt_head("B"))).expect("machine");
    History::default().execute(&world, mount);
    assert_eq!(live(&world), 10, "the live gate reads the turns of the new chain");
    let why = post(&world, "swapped", FANUC).expect_err("its control swings B into the part");
    assert!(why.contains("RC") && !why.contains("inputs moved"), "refused by its finding: {why}");
    // Back on the first machine the same program posts, not regenerated.
    let mount = LoadMachine::builtin(&world, MICROARC).expect("machine");
    History::default().execute(&world, mount);
    assert_eq!(live(&world), 0);
    assert_eq!(post(&world, "back", TORMACH).unwrap_or_else(|e| panic!("posts: {e}")), nc);
}
