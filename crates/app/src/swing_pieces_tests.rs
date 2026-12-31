//! A turn of a lone A table is read as the angle about X that the post writes (#9863).
//! Provenance: the rows of the issue; the shipped LinuxCNC and microARC machine files.

use super::*;
use crate::commands::{CreateSetup, GenerateOperation, ImportModel, SelectPost, SetSetupWcsFromPivot, SetStock, TagFixture};
use crate::fixture::FixtureBox;
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::geometry::cube;
use crate::operation::Height;
use crate::schema::{Location, PostRef};
use crate::stock::StockShape;

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];
/// The two shipped machines whose one rotary is an A table, with their posts.
const SHIPPED: [(&str, &str); 2] = [("LinuxCNC 4-axis", "LinuxCNC"), ("Tormach 770MX + microARC 4", "Tormach PathPilot")];
/// The tip of each turn: over the bar of the operation, and clear of it.
const TIP: Point3 = Point3 { x: 0.0, y: 0.0, z: 40.0 };

fn shipped(name: &str) -> Machine {
    crate::machine::parse_mch(crate::posting::builtin_machine_text(name).expect("shipped")).expect("parses")
}

/// One move on the spot for each pose [A, B] of the letters.
fn turns(kind: MoveKind, poses: &[[f64; 2]]) -> Toolpath {
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(kind, TIP, TIP, feed) }).collect())
}

/// A 1 mm box on the shank, 15 mm up the tool at `deg` about X.
fn on_the_tool(deg: f64) -> (Point3, Point3) {
    let (sin, cos) = deg.to_radians().sin_cos();
    let at = |d: f64| Point3::new(TIP.x + d, TIP.y - 15.0 * sin + d, TIP.z + 15.0 * cos + d);
    (at(-0.5), at(0.5))
}

/// The moves that strike a box that rides the part, by the function that the post gate calls.
fn struck(m: &Machine, path: &Toolpath, (min, max): (Point3, Point3)) -> Vec<usize> {
    let (world, _h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(m));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    crate::fixture_struck::warned_moves(&crate::fixture_struck::op_hits(&world, &op, path, &[FixtureBox { min, max }], &[], &[]).expect("judged"))
}

fn each_b() -> impl Iterator<Item = (MoveKind, f64)> {
    KINDS.into_iter().flat_map(|k| (-18..=18).map(move |i| (k, f64::from(i) * 10.0)))
}

/// Into the pole and out of it, for the 37 values of B at both poles.
#[test]
fn a_jaw_on_the_way_of_a_lone_a_table_is_struck_for_each_stated_b() {
    for (name, _) in SHIPPED {
        let m = shipped(name);
        for ((kind, b), pole) in each_b().flat_map(|c| [90.0, -90.0].map(|p| (c, p))) {
            let into = turns(kind, &[[0.0, 0.0], [pole, b]]);
            assert_eq!(struck(&m, &into, on_the_tool(pole / 2.0)), vec![1], "{name} {kind:?}: up to A{pole} B{b}");
            // A20 B180 is 160 degrees about X.
            let out = turns(kind, &[[pole, b], [pole / 90.0 * 20.0, 180.0]]);
            assert_eq!(struck(&m, &out, on_the_tool(pole / 90.0 * 125.0)), vec![1], "{name} {kind:?}: A{pole} B{b} to A160");
        }
    }
}

/// Steel that stands still is read on the same way: the tool stays upright and the tip goes round the A line.
#[test]
fn standing_steel_on_the_way_of_the_tip_is_struck_for_each_stated_b() {
    let (world, _h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(&shipped("LinuxCNC 4-axis")));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    for ((kind, b), pole) in each_b().flat_map(|c| [90.0, -90.0].map(|p| (c, p))) {
        // 15 mm up the upright tool, where the table stands at half the turn.
        let (sin, cos) = (pole / 2.0_f64).to_radians().sin_cos();
        let at = |d: f64| Point3::new(d, TIP.z * sin + d, TIP.z * cos + 15.0 + d);
        let steel = [FixtureBox { min: at(-0.5), max: at(0.5) }];
        let hits = crate::fixture_struck::op_hits(&world, &op, &turns(kind, &[[0.0, 0.0], [pole, b]]), &[], &steel, &[]).expect("judged");
        assert_eq!(crate::fixture_struck::warned_moves(&hits), vec![1], "{kind:?}: A{pole} B{b}");
    }
}

/// A move that states no axis holds the pose: the next turn starts from it, not from the upright.
#[test]
fn a_move_with_no_axis_holds_the_pose_for_the_next_turn() {
    let m = shipped("LinuxCNC 4-axis");
    let mut path = turns(MoveKind::Rapid, &[[90.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
    path.moves[1].axis = None;
    assert_eq!(struck(&m, &path, on_the_tool(125.0)), vec![2], "on the way from A90 to A160");
    assert_eq!(struck(&m, &path, on_the_tool(45.0)), Vec::<usize>::new(), "off that way");
}

/// A jaw on the far side of the bar is off the way of the table, for each B.
#[test]
fn a_jaw_off_the_way_stays_clear() {
    let m = shipped("LinuxCNC 4-axis");
    for ((kind, b), pole) in each_b().flat_map(|c| [90.0, -90.0].map(|p| (c, p))) {
        let path = turns(kind, &[[0.0, 0.0], [pole, b], [0.0, 0.0]]);
        assert_eq!(struck(&m, &path, on_the_tool(-pole / 2.0)), Vec::<usize>::new(), "{kind:?}: A{pole} B{b}");
    }
}

/// Only a machine whose one rotary is an A table is read so, and only where the letters leave the way.
#[test]
fn the_other_machines_and_the_plain_turns_have_no_second_way() {
    let lone = shipped("LinuxCNC 4-axis");
    let to_pole = turns(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]);
    assert!(about_x(&lone, &to_pole).is_some());
    for with in ["b_on_a", "b_head"] {
        assert!(about_x(&a_table_with(Some(with)), &to_pole).is_none(), "{with}");
    }
    assert!(about_x(&crate::fixture_table_head::tests::endless_b_table(), &to_pole).is_none(), "an endless B table");
    for poses in [&[[0.0, 0.0], [60.0, 0.0], [-40.0, 0.0]][..], &[[90.0, 0.0]], &[[90.0, 0.0], [90.0, 130.0]], &[[30.0, 180.0], [70.0, 180.0]]] {
        assert!(about_x(&lone, &turns(MoveKind::Rapid, poses)).is_none(), "{poses:?}");
    }
    assert!(about_x(&lone, &turns(MoveKind::Rapid, &[[0.0, 0.0], [30.0, 40.0]])).is_none(), "off the YZ plane: the post refuses it");
}

/// The pieces join, take the short way, and a half turn is read on its two sides.
#[test]
fn a_turn_is_cut_into_pieces_of_one_degree_the_short_way() {
    let lone = shipped("LinuxCNC 4-axis");
    let about = |p: &Pieces| -> Vec<f64> { p.path.moves.iter().map(|m| angle_about_x(m.axis.expect("posed")).expect("in the plane")).collect() };
    // 160 degrees to -160 degrees: 40 degrees through 180, not 320 through 0.
    let seam = about_x(&lone, &turns(MoveKind::Rapid, &[[20.0, 180.0], [-20.0, -180.0]])).expect("the letters go through B 0");
    assert!(seam.path.moves.len() == 41 && about(&seam).iter().all(|t| t.abs() > 159.0), "{:?}", about(&seam));
    let quarter = about_x(&lone, &turns(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]])).expect("a way of its own");
    assert_eq!((quarter.source(0), quarter.source(1), quarter.source(90)), (None, Some(1), Some(1)));
    assert!(about(&quarter).windows(2).all(|w| (w[1] - w[0] - 1.0).abs() < 1e-6), "{:?}", about(&quarter));
    let half = about_x(&lone, &turns(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 180.0]])).expect("a half turn");
    let at = about(&half);
    assert!(at.iter().any(|t| (t - 90.0).abs() < 1e-6) && at.iter().any(|t| (t + 90.0).abs() < 1e-6), "{at:?}");
}

/// A 3+2 kind: a rotary kind turns about a line of its own, and the lone table law (#9833) leaves it alone.
fn face() -> crate::operation::OpParams {
    crate::operation::OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The two laws of a lone A table on one path, over the seam at 180 degrees: a jaw that rides the part is
/// struck on the way of the table (#9863), and a clamp that stands still is judged about its line (#9833).
/// A turn whose letters leave the plane of the table is refused with a clamp that stands still, clear or not.
#[test]
fn a_jaw_that_rides_and_a_clamp_that_stands_still_are_both_judged() {
    for (name, _) in SHIPPED {
        let (world, _h, _) = seam_world();
        crate::machine::set(&world, "m.mch", Some(&shipped(name)));
        let mut op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
        op.params = face();
        let boxed = |(min, max): (Point3, Point3)| FixtureBox { min, max };
        let at = |z: f64| boxed((Point3::new(-0.5, -0.5, z - 0.5), Point3::new(0.5, 0.5, z + 0.5)));
        for kind in KINDS {
            let said = |poses: &[[f64; 2]], rides: &[FixtureBox], stands: &[FixtureBox]| {
                crate::fixture_struck::op_hits(&world, &op, &turns(kind, poses), rides, stands, &[]).map(|w| crate::fixture_struck::warned_moves(&w))
            };
            let seam = [[50.0, 180.0], [-50.0, -180.0]];
            // At 180 degrees the table has the tip at Z-40, and the shank stands over it.
            let (jaw, clamp, far) = (boxed(on_the_tool(180.0)), at(-25.0), at(900.0));
            assert_eq!(said(&seam, &[jaw], &[far]), Ok(vec![1]), "{name} {kind:?}: the jaw, with a clear clamp");
            assert_eq!(said(&seam, &[], &[clamp]), Ok(vec![1]), "{name} {kind:?}: the clamp");
            assert_eq!(said(&seam, &[], &[far]), Ok(vec![]), "{name} {kind:?}: clear");
            let into = [[0.0, 0.0], [90.0, 90.0]];
            assert_eq!(said(&into, &[boxed(on_the_tool(45.0))], &[]), Ok(vec![1]), "{name} {kind:?}: B 90 with nothing that stands still");
            let why = said(&into, &[], &[far]).expect_err("the letters leave the plane");
            assert!(why.contains("a fixture that stands still is not judged"), "{name} {kind:?}: {why}");
        }
    }
}

/// The lines that turn A, and what the post says, for a job on `machine` with a jaw of 1 mm at `jaw`.
fn posted((machine, post): (&str, &str), b: f64, jaw: (Point3, Point3)) -> Result<Vec<String>, String> {
    let (world, mut h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(&shipped(machine)));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    let bar = Location { pos: Point3::new(-16.0, 0.0, -6.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 12.0, dz: 12.0 }, bar).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("jaw", cube(jaw.0, jaw.1)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut path = turns(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 0.0], [90.0, b]]);
    // In over the jaw, down, and then the turn.
    let high = Point3::new(TIP.x, TIP.y, 60.0);
    (path.moves[0].from, path.moves[0].to, path.moves[1].from) = (high, high, high);
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    let posted = crate::posting::post_setup_unwritten(&world)?;
    Ok(posted.program.lines().filter(|l| l.contains(" A") && !l.contains('(')).map(str::to_owned).collect())
}

/// The whole application on each shipped machine: the posted line turns A alone to 90 degrees, and a jaw on
/// that way holds the post by name.
#[test]
fn a_job_on_each_shipped_machine_is_held_for_the_jaw_and_posts_a_alone() {
    for on in SHIPPED {
        for b in [0.0, 90.0, -120.0] {
            let lines = posted(on, b, on_the_tool(-45.0)).unwrap_or_else(|why| panic!("{on:?} B{b}: a clear jaw posts: {why}"));
            assert!(lines.last().is_some_and(|l| l.contains("A90") || l.contains("A-90")), "{on:?} B{b}: {lines:?}");
            assert!(lines.iter().all(|l| !l.contains('B')), "{on:?}: no B word: {lines:?}");
            let why = posted(on, b, on_the_tool(45.0)).expect_err("the jaw is on the way");
            assert!(why.contains("strikes a fixture") && why.contains("jaw"), "{on:?} B{b}: {why}");
        }
    }
}

/// One move that turns little over a long travel, past the pole or beside it: a clamp that stands still is
/// struck at each place along it.
#[test]
fn standing_steel_is_struck_along_a_long_travel_over_the_pole() {
    let (world, _h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(&shipped("LinuxCNC 4-axis")));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let ways = [(90.0, 90.5), (90.0, 92.0), (89.0, 91.0), (89.6, 90.4), (90.4, 89.6), (89.9998, 90.0002), (94.0, 90.0), (88.6, 89.4)];
    for ((a, b), side) in ways.into_iter().flat_map(|w| [1.0, -1.0].map(|s| (w, s))) {
        let (a, b): (f64, f64) = (a * side, b * side);
        let pose = |deg: f64| Some([0.0, -deg.to_radians().sin(), deg.to_radians().cos()]);
        let at = |x: f64| Point3::new(x, 0.0, 40.0);
        for (kind, i) in KINDS.into_iter().flat_map(|k| (1..10).map(move |i| (k, i))) {
            let feed = (kind == MoveKind::Feed).then_some(500.0);
            let path = Toolpath::new(vec![
                Move { axis: pose(a), ..Move::new(kind, at(-100.0), at(-100.0), feed) },
                Move { axis: pose(b), ..Move::new(kind, at(-100.0), at(100.0), feed) },
            ]);
            let s = f64::from(i) / 10.0;
            let (sin, cos) = (a + (b - a) * s).to_radians().sin_cos();
            // 15 mm up the upright shank, where the table has the tip there.
            let on = |d: f64| Point3::new(-100.0 + 200.0 * s + d, 40.0 * sin + d, 40.0 * cos + 15.0 + d);
            let steel = [FixtureBox { min: on(-0.5), max: on(0.5) }];
            let hits = crate::fixture_struck::op_hits(&world, &op, &path, &[], &steel, &[]).expect("judged");
            assert_eq!(crate::fixture_struck::warned_moves(&hits), vec![1], "{kind:?}: A{a} to A{b}, {i} of 10");
        }
    }
}

/// The last move of a job: its kind, its two ends along X, and the height of the tip over the line of the table.
type Travel = (MoveKind, [f64; 2], f64);

/// What the post says of a job that ends with `travel` from A`a` to A`b`, and a clamp that stands still.
fn posted_past_a_clamp(
    (machine, post): (&str, &str),
    (kind, [x0, x1], r): Travel,
    (a, b): (f64, f64),
    clamp: (Point3, Point3),
) -> Result<Vec<String>, String> {
    let (world, mut h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(&shipped(machine)));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    let bar = Location { pos: Point3::new(-16.0, 0.0, -6.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 12.0, dz: 12.0 }, bar).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("clamp", cube(clamp.0, clamp.1)));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("a fixture"));
    h.execute(&world, crate::commands::SetFixtureFixed::new(&world, "clamp", true).expect("stands still"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    // The tip `r` off the line of the table, on the radius that stands upright at each angle.
    let on = |x: f64, deg: f64, r: f64| Point3::new(x, -r * deg.to_radians().sin(), r * deg.to_radians().cos());
    let pose = |deg: f64| Some([0.0, -deg.to_radians().sin(), deg.to_radians().cos()]);
    let rapid = |from, to, deg| Move { axis: pose(deg), ..Move::new(MoveKind::Rapid, from, to, None) };
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    let path = Toolpath::new(vec![
        rapid(on(x0, 0.0, 60.0), on(x0, 0.0, 60.0), 0.0),
        rapid(on(x0, 0.0, 60.0), on(x0, a, r), a),
        Move { axis: pose(b), ..Move::new(kind, on(x0, a, r), on(x1, b, r), feed) },
    ]);
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    let posted = crate::posting::post_setup_unwritten(&world)?;
    Ok(posted.program.lines().filter(|l| l.contains(" A") && !l.contains('(')).map(str::to_owned).collect())
}

/// The whole application: a clamp that stands still on the way of the shank holds the post, past the pole as beside it.
#[test]
fn a_job_past_the_pole_is_held_for_a_clamp_that_stands_still() {
    let on = |y: f64| (Point3::new(-0.5, y - 0.5, 54.5), Point3::new(0.5, y + 0.5, 55.5));
    let travel = (MoveKind::Rapid, [-40.0, 40.0], 40.0);
    for way in [(88.0, 88.5), (90.0, 90.5)] {
        posted_past_a_clamp(SHIPPED[0], travel, way, on(80.0)).unwrap_or_else(|why| panic!("{way:?}: a clear clamp posts: {why}"));
        let why = posted_past_a_clamp(SHIPPED[0], travel, way, on(0.0)).expect_err("the shank goes through the clamp");
        assert!(why.contains("strikes a fixture") && why.contains("clamp"), "{way:?}: {why}");
    }
}

/// The job of review 6549164907: X60 to X120 with the tip 15 mm over the line of the table, and a clamp of 2 mm
/// in the middle, 5 mm up the tool. At the two poles, feed and rapid, on each shipped machine.
#[test]
fn a_job_on_each_shipped_machine_past_each_pole_is_held_for_a_clamp_that_stands_still() {
    let clamp = |y: f64| (Point3::new(89.0, y - 1.0, 19.0), Point3::new(91.0, y + 1.0, 21.0));
    for (on, kind) in SHIPPED.into_iter().flat_map(|m| KINDS.map(|k| (m, k))) {
        let travel = (kind, [60.0, 120.0], 15.0);
        for (way, side) in [(88.0, 88.8), (90.0, 90.8), (89.6, 90.4)].into_iter().flat_map(|w| [-1.0, 1.0].map(|s| (w, s))) {
            let way = (way.0 * side, way.1 * side);
            // Clear on the far side of the pole. On the near side the reading by the letters, which stays, can
            // hold a clear clamp: `docs/decisions/9863-lone-a-turn.md` names that cost.
            let lines = posted_past_a_clamp(on, travel, way, clamp(80.0 * side));
            assert!(lines.as_ref().is_ok_and(|l| !l.is_empty()), "{on:?} {kind:?} {way:?}: a clear clamp posts: {lines:?}");
            let why = posted_past_a_clamp(on, travel, way, clamp(0.0)).expect_err("the tool goes through the clamp");
            assert!(why.contains("strikes a fixture") && why.contains("clamp"), "{on:?} {kind:?} {way:?}: {why}");
        }
    }
}
