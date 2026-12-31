//! A swing between the upright and A 90 is read against the part on the way that the machine
//! turns (#9846).
//! Provenance: the rows of the issue; the machines of the tests of #9778 and #8085.

use super::*;
use crate::cl::{Move, angles_to_axis};
use crate::commands::{History, ImportModel, SelectPost, SetStock};
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::fixture_table_head::tests::endless_b_table;
use crate::geometry::{Point3, cube};
use crate::machine::Machine;
use crate::pole_swing::tests::with_travel;
use crate::schema::{Location, PostRef};
use crate::stock::StockShape;

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];
/// The tip of each swing: far from the bar of the operation.
const TIP: Point3 = Point3 { x: 0.0, y: 500.0, z: 0.0 };
/// The middle of the shank half way through a swing at B 0, from the tip.
const HALF_WAY: [f64; 3] = [0.0, -14.0, 14.0];
/// The same on the way from A 0 B 0 to A -90 B 180.
const FLIPPED: [f64; 3] = [20.0, 0.0, 0.0];

fn swing(kind: MoveKind, poses: &[[f64; 2]]) -> Toolpath {
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(kind, TIP, TIP, feed) }).collect())
}

fn at(from_tip: [f64; 3], half: f64) -> (Point3, Point3) {
    let p = |d: f64| Point3::new(TIP.x + from_tip[0] + d, TIP.y + from_tip[1] + d, TIP.z + from_tip[2] + d);
    (p(-half), p(half))
}

/// The bar and its operation, and a 2 mm block of a second part at `wall` from the tip.
fn job(wall: Option<[f64; 3]>) -> (World, History) {
    let (world, mut h, _) = seam_world();
    if let Some(wall) = wall {
        let (lo, hi) = at(wall, 1.0);
        h.execute(&world, ImportModel::from_mesh("wall", cube(lo, hi)));
    }
    (world, h)
}

fn cache(world: &World, m: &Machine, path: &Toolpath) {
    crate::machine::set(world, "m.mch", Some(m));
    let e = model::find_by_name(world, "OP").expect("op");
    e.entity_view(world).set(crate::schema::Toolpath::new(path.clone(), Vec::new()));
}

/// What the gate's clause says of `path` on `m`.
fn said(world: &World, m: &Machine, path: &Toolpath) -> Vec<String> {
    cache(world, m, path);
    problems(world, &|declared| crate::pole_swing::mounted(world, declared))
}

/// Whether the stated way enters the wall: the finding of generation.
fn stated(path: &Toolpath, wall: [f64; 3]) -> bool {
    let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    let (lo, hi) = at(wall, 1.0);
    let law = SolidLaw { step: STEP, allow: GOUGE_TOL, hole_walls: false };
    !verify::solid_hits(path, &cube(lo, hi).facets, &Cutter::of(&tool), &law).is_empty()
}

fn wall_at(says: &[String], at: usize) -> bool {
    matches!(says, [one] if one.starts_with("OP: ") && one.contains("the part 'wall'") && one.contains(&format!("(move {})", at + 1)))
}

/// Row 1 of the issue: a wall in the way at B 0 is found for each stated B, feed and rapid.
#[test]
fn a_wall_in_the_way_of_the_shank_is_found_for_each_stated_b() {
    let (world, _h) = job(Some(HALF_WAY));
    let m = endless_b_table();
    let mut by_gate = 0;
    for (kind, b) in KINDS.into_iter().flat_map(|k| (-17..=17).map(move |i| (k, f64::from(i) * 10.0))) {
        let down = swing(kind, &[[0.0, 0.0], [90.0, b]]);
        let says = said(&world, &m, &down);
        // Where the stated way enters the wall too, generation has said it.
        assert_eq!(wall_at(&says, 1), !stated(&down, HALF_WAY), "{kind:?} B{b}: {says:?}");
        by_gate += usize::from(!says.is_empty());
        // From the pole back to the upright.
        let up = swing(kind, &[[0.0, 0.0], [90.0, 0.0], [90.0, b], [0.0, 0.0]]);
        let says = said(&world, &m, &up);
        assert!(says.len() == 1 || stated(&up, HALF_WAY), "{kind:?} B{b} and back: {says:?}");
    }
    assert!(by_gate >= 50, "main says nothing for these: {by_gate}");
}

/// Rows 2 and 3: a B with a travel turns as stated, and a swing to A 60 is no pole.
#[test]
fn a_machine_that_writes_the_letters_keeps_its_verdict() {
    let (world, _h) = job(Some(HALF_WAY));
    let limited = with_travel(endless_b_table(), "B", (-360.0, 360.0));
    for kind in KINDS {
        assert_eq!(said(&world, &limited, &swing(kind, &[[0.0, 0.0], [90.0, 90.0]])), Vec::<String>::new(), "{kind:?}: B 90 on the way");
        assert_eq!(said(&world, &endless_b_table(), &swing(kind, &[[0.0, 0.0], [60.0, 45.0]])), Vec::<String>::new(), "{kind:?}: A 60");
    }
}

/// A lone A table turns about X alone (#9863), for each stated B.
#[test]
fn a_wall_on_the_way_of_a_lone_a_table_is_found() {
    let (world, _h) = job(Some(HALF_WAY));
    let m = a_table_with(None);
    for (kind, b) in KINDS.into_iter().flat_map(|k| [90.0, -120.0, 180.0].map(|b| (k, b))) {
        let says = said(&world, &m, &swing(kind, &[[0.0, 0.0], [90.0, b]]));
        assert!(wall_at(&says, 1), "{kind:?} B{b}: {says:?}");
    }
}

#[test]
fn a_clear_way_says_nothing() {
    let (world, _h) = job(Some([0.0, 14.0, 14.0]));
    for (kind, b) in KINDS.into_iter().flat_map(|k| [-90.0, 45.0, 170.0].map(|b| (k, b))) {
        assert_eq!(said(&world, &endless_b_table(), &swing(kind, &[[0.0, 0.0], [90.0, b], [0.0, 0.0]])), Vec::<String>::new(), "{kind:?} B{b}");
    }
}

/// The travel of A leaves only A -90 B 180: the tool goes round by +X, and not through A 45 B 0.
#[test]
fn a_chain_that_goes_to_a_minus_90_b_180_is_read_on_that_way() {
    let flips = with_travel(a_table_with(Some("b_head")), "A", (-120.0, 30.0));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [90.0, 0.0]]);
        let (world, _h) = job(Some(FLIPPED));
        assert!(!stated(&path, FLIPPED));
        let says = said(&world, &flips, &path);
        assert!(wall_at(&says, 1), "{kind:?}: {says:?}");
        assert_eq!(said(&world, &a_table_with(Some("b_head")), &path), Vec::<String>::new(), "{kind:?}: no travel, to A 90 B 0");
    }
}

/// A chain with A outside, two more ways of its own: a lean that the travel of A turns to A -135 B 180, and
/// the tool along X, where the chain keeps the A that it held.
#[test]
fn a_lean_at_its_other_solution_and_the_tool_along_x_are_read_on_the_joints() {
    let chain = a_table_with(Some("b_head"));
    let turned = with_travel(chain.clone(), "A", (-150.0, 30.0));
    // Held at A 80: half way back to the upright the joints are A 40 B 45.
    let from_x = crate::cl::tilt_chain::chain_axis([40.0, 45.0]).map(|v| v * 20.0);
    let back = [[0.0, 0.0], [80.0, 0.0], [0.0, 90.0], [0.0, 0.0]];
    for kind in KINDS {
        for a in [45.0, 60.0] {
            let path = swing(kind, &[[0.0, 0.0], [a, 0.0]]);
            let (world, _h) = job(Some(FLIPPED));
            let says = said(&world, &turned, &path);
            assert!(wall_at(&says, 1), "{kind:?} A{a}: {says:?}");
            assert_eq!(said(&world, &chain, &path), Vec::<String>::new(), "{kind:?} A{a}: no travel, as stated");
        }
        let (world, _h) = job(Some(from_x));
        let says = said(&world, &chain, &swing(kind, &back));
        assert!(wall_at(&says, 3), "{kind:?}: {says:?}");
    }
}

/// The upright to a lean with an A and a B, no pole in it (row 4 of #9954): a wall on the way of the joints.
#[test]
fn a_lean_with_two_letters_is_read_on_the_joints_of_a_chain_with_a_outside() {
    let chain = a_table_with(Some("b_head"));
    let joints = crate::machine::tilt_chain::joint_angles(&chain, [30.0, -150.0, 0.0]).expect("solved");
    let wall = crate::cl::tilt_chain::chain_axis([0.5 * joints[0], 0.5 * joints[1]]).map(|v| v * 20.0);
    let (world, _h) = job(Some(wall));
    let limited = with_travel(endless_b_table(), "B", (-360.0, 360.0));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [30.0, -150.0]]);
        assert!(!stated(&path, wall));
        let says = said(&world, &chain, &path);
        assert!(wall_at(&says, 1), "{kind:?}: {says:?}");
        assert_eq!(said(&world, &limited, &path), Vec::<String>::new(), "{kind:?}: B turns as stated");
    }
}

/// The edge is on a block at the tip on each way, as in an allowed cut. The shank meets the wall of the same
/// part on the way of the machine only, and the law of the shank says it.
#[test]
fn an_entry_of_the_edge_does_not_hide_the_shank() {
    let (world, mut h) = job(None);
    let block = |from_tip: [f64; 3], half: f64| {
        let (lo, hi) = at(from_tip, half);
        cube(lo, hi)
    };
    let mut part = block([0.0; 3], 1.0);
    part.facets = part.facets.iter().chain(block(HALF_WAY, 1.0).facets.iter()).copied().collect();
    h.execute(&world, ImportModel::from_mesh("wall", part));
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    assert!(stated(&path, [0.0; 3]) && !stated(&path, HALF_WAY));
    let says = said(&world, &endless_b_table(), &path);
    assert!(wall_at(&says, 1), "{says:?}");
}

/// A small block beside the edge, and nothing at the shank: the law of the whole tool says it.
#[test]
fn an_entry_of_the_edge_alone_is_found() {
    let (world, mut h) = job(None);
    let up = 9.0 * std::f64::consts::FRAC_1_SQRT_2;
    let (lo, hi) = at([0.0, -up, up], 0.25);
    h.execute(&world, ImportModel::from_mesh("wall", cube(lo, hi)));
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let says = said(&world, &endless_b_table(), &path);
    assert!(wall_at(&says, 1), "{says:?}");
    assert_eq!(said(&world, &with_travel(endless_b_table(), "B", (-360.0, 360.0)), &path), Vec::<String>::new(), "B turns as stated");
}

/// More raw stock does not give less warning: the stated way meets this stock too.
#[test]
fn a_rapid_through_the_raw_stock_on_the_two_ways_is_found() {
    let (world, mut h) = job(None);
    let (lo, _) = at(HALF_WAY, 1.0);
    // X -1 to 14 from the tip.
    let pos = Point3::new(lo.x + 7.5, lo.y + 1.0, lo.z);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 15.0, dy: 2.0, dz: 2.0 }, Location { pos, ..Location::default() }).expect("stock"));
    let says = said(&world, &endless_b_table(), &swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]));
    assert!(matches!(&says[..], [one] if one.contains("the rapid at move 2 goes through the raw stock")), "{says:?}");
}

/// The raw stock holds a rapid only: a feed is there to cut it.
#[test]
fn a_rapid_through_the_raw_stock_is_found() {
    let (world, mut h) = job(None);
    let (lo, _) = at(HALF_WAY, 1.0);
    let pos = Point3::new(lo.x + 1.0, lo.y + 1.0, lo.z);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 2.0, dy: 2.0, dz: 2.0 }, Location { pos, ..Location::default() }).expect("stock"));
    let m = endless_b_table();
    let says = said(&world, &m, &swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]));
    assert!(matches!(&says[..], [one] if one.contains("the rapid at move 2 goes through the raw stock")), "{says:?}");
    assert_eq!(said(&world, &m, &swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]])), Vec::<String>::new());
}

/// An operation whose source is the stock reads the raw stock too (review 6555076859 of #9880).
#[test]
fn a_rapid_through_the_raw_stock_is_found_when_the_source_is_the_stock() {
    let (world, mut h) = job(None);
    let (lo, _) = at(HALF_WAY, 1.0);
    let pos = Point3::new(lo.x + 1.0, lo.y + 1.0, lo.z);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 2.0, dy: 2.0, dz: 2.0 }, Location { pos, ..Location::default() }).expect("stock"));
    let e = model::find_by_name(&world, "OP").expect("op");
    let mut op = model::operation_of(&world, &e).expect("operation");
    op.src = crate::operation::SrcRef::Stock;
    e.entity_view(&world).set(op);
    let m = endless_b_table();
    let says = said(&world, &m, &swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]));
    assert!(matches!(&says[..], [one] if one.contains("the rapid at move 2 goes through the raw stock")), "{says:?}");
    assert_eq!(said(&world, &m, &swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]])), Vec::<String>::new(), "a feed cuts it");
}

/// The post gate holds the program, with the kind of a gouge.
#[test]
fn the_post_gate_holds_the_program() {
    let (world, _h) = job(Some(HALF_WAY));
    cache(&world, &endless_b_table(), &swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]));
    let gate = crate::posting::verification_report(&world);
    let i = gate.problems.iter().position(|p| p.contains("the part 'wall' (move 2)")).unwrap_or_else(|| panic!("{:?}", gate.problems));
    assert_eq!(gate.kind_of(i).map(|k| k.name()), Some("stock_sim"));
}

/// Over the upright: a turn from A 178 to A -178 passes it only when A turns back.
const OVER: [f64; 3] = [0.0, 0.0, 20.0];

/// An A table under a B head that cannot turn the tool over: the solver goes from A 178 to A -178.
fn turns_back() -> Machine {
    with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0))
}

/// The refusals of the gate for `path` through the text of the script `given`, or through the mounted post.
fn gate_says(world: &World, given: Option<&str>) -> Vec<String> {
    let text = given.map(|name| crate::posting::builtin_post_text(name).expect("a built-in post"));
    let gate = match text {
        None => crate::posting::verification_report(world),
        Some(text) => {
            let voice = crate::post::dialect::script_voice(text).expect("loads");
            crate::posting::verification_report_by(world, &|_| voice)
        }
    };
    gate.problems.into_iter().filter(|p| p.contains("on a different way than the path states")).collect()
}

/// Haas and Tormach write A alone and count on through 180 (#9876). A script that is given at the post is read,
/// and not the mounted one.
#[test]
fn a_post_that_counts_on_through_180_is_read_on_its_own_way() {
    let (world, mut h) = job(Some(OVER));
    for kind in KINDS {
        let path = swing(kind, &[[2.0, 180.0], [-2.0, 180.0]]);
        assert!(!stated(&path, OVER));
        for (post, holds) in [("Haas", false), ("Tormach PathPilot", false), ("Fanuc", true)] {
            h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
            let says = said(&world, &turns_back(), &path);
            assert_eq!((says.len(), wall_at(&says, 1)), (usize::from(holds), holds), "{kind:?} {post}: {says:?}");
            assert_eq!(gate_says(&world, None), says, "{kind:?}: {post} is mounted");
            assert_eq!(gate_says(&world, Some("Haas")), Vec::<String>::new(), "{kind:?}: Haas is given, {post} is mounted");
            assert!(wall_at(&gate_says(&world, Some("Fanuc")), 1), "{kind:?}: Fanuc is given, {post} is mounted");
        }
    }
}

/// The same posts over A 90: the letters turn B there, and A goes through the tool along Y.
#[test]
fn a_post_that_writes_a_alone_is_held_for_a_wall_on_the_way_of_a() {
    let along_y = [0.0, -20.0, 0.0];
    let (world, mut h) = job(Some(along_y));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("post"));
    for kind in KINDS {
        let path = swing(kind, &[[70.0, 0.0], [110.0, 0.0]]);
        assert!(!stated(&path, along_y));
        let says = said(&world, &turns_back(), &path);
        assert!(wall_at(&says, 1), "{kind:?}: {says:?}");
    }
}

/// The 'Do not touch' law reads the way of the post too.
#[test]
fn a_protected_face_is_read_on_the_way_of_the_post() {
    let (world, _h) = job(None);
    let path = swing(MoveKind::Feed, &[[2.0, 180.0], [-2.0, 180.0]]);
    let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    let (lo, hi) = at(OVER, 1.0);
    let item = verify::AvoidItem { label: "face".into(), tris: cube(lo, hi).facets.to_vec(), edges: vec![] };
    let spec = verify::AvoidSpec { items: vec![item], cutter: Cutter::of(&tool), clearance: 0.5 };
    cache(&world, &turns_back(), &path);
    let op = model::operation_of(&world, &model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let said = |joints: bool| clearance_problems(&world, &op, &path, &spec, &move |_| joints);
    assert_eq!(said(false), Vec::<String>::new(), "A alone");
    assert!(matches!(&said(true)[..], [one] if one.contains("face at move 2")), "{:?}", said(true));
}

/// A protected face in the way at the held B. The stated way passes it.
#[test]
fn a_protected_face_is_read_on_the_way_of_the_machine() {
    let (world, _h) = job(None);
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    let (lo, hi) = at(HALF_WAY, 1.0);
    let item = verify::AvoidItem { label: "face".into(), tris: cube(lo, hi).facets.to_vec(), edges: vec![] };
    let spec = verify::AvoidSpec { items: vec![item], cutter: Cutter::of(&tool), clearance: 0.5 };
    let said = |m: &Machine| {
        cache(&world, m, &path);
        let op = model::operation_of(&world, &model::find_by_name(&world, "OP").expect("op")).expect("operation");
        clearance_problems(&world, &op, &path, &spec, &|_| true)
    };
    let says = said(&endless_b_table());
    assert!(matches!(&says[..], [one] if one.contains("violates 'Do not touch' face at move 2")), "{says:?}");
    assert_eq!(said(&with_travel(endless_b_table(), "B", (-360.0, 360.0))), Vec::<String>::new(), "B turns as stated");
}
