//! Pins of the first turn against a fixture (#9993): the clamp of the issue,
//! each order of the axes, steel under a table that turns, and what cannot be
//! read.
//! Provenance: our own fixtures; the numbers of the first test are those of
//! issue #9993.

use super::*;
use crate::geometry::Triangle;
use crate::verify::{turn_ways, FixturePart};

const DONE: [f64; 3] = [1.0; 3];
const X: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
const Y: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [0.0, 1.0, 0.0] };

fn band(part: FixturePart, lo: f64, hi: f64, r: f64) -> SteelBand {
    SteelBand { part, lo, hi, r }
}

/// A ball of 6 mm, and a holder of radius 20 from 40 to 80 mm over the tip.
fn stack() -> Vec<SteelBand> {
    vec![band(FixturePart::Shank, 10.0, 40.0, 3.0), band(FixturePart::Holder, 40.0, 80.0, 20.0), band(FixturePart::Flute, 0.0, 10.0, 3.0)]
}

fn block(min: [f64; 3], max: [f64; 3]) -> FixtureBox {
    FixtureBox { min: Point3::new(min[0], min[1], min[2]), max: Point3::new(max[0], max[1], max[2]) }
}

/// The turn to A130 at radius 17.5, from Z17.5.
fn turn() -> FirstTurn {
    let (s, c) = 130f64.to_radians().sin_cos();
    FirstTurn { to: Point3::new(0.0, -17.5 * s, 17.5 * c), from_z: 17.5, joints: [130.0, 0.0], a_outer: false }
}

fn clamp(y: f64) -> FixtureBox {
    block([-10.0, y - 10.0, 0.0], [10.0, y, 15.0])
}

fn meets(turn: &FirstTurn, tables: &[TurnTable], ways: &[TurnWay], steel: &FixtureBox) -> Result<bool, String> {
    FirstTurnSteel::new(turn, tables, &stack(), 0.0)?.meets(ways, steel, None).map_err(|why| format!("{why:?}"))
}

fn stops(s: &[[f64; 3]]) -> [TurnWay; 1] {
    [TurnWay::Stops(s.to_vec())]
}

/// Every way of the turn where the machine states no rate.
fn every(turn: &FirstTurn) -> Vec<TurnWay> {
    turn_ways([turn.to.z - turn.from_z, turn.joints[0], turn.joints[1]], [None; 3])
}

#[test]
fn a_clamp_beside_the_bar_is_struck_in_each_order() {
    let (turn, near, far) = (turn(), clamp(-60.0), clamp(-190.0));
    let stack = stack();
    let read = FirstTurnSteel::new(&turn, &[], &stack, 0.0).expect("readable");
    for end in [[0.0; 3], DONE] {
        let (tip, axis) = read.place(end);
        assert!(read.clear(tip, axis, 0.0, &near, None), "the ends of the turn are clear: {end:?}");
    }
    let orders = [vec![DONE], vec![[0.0, 1.0, 1.0], DONE], vec![[1.0, 0.0, 0.0], DONE]];
    for order in orders {
        assert_eq!(meets(&turn, &[], &stops(&order), &near), Ok(true), "{order:?}");
        assert_eq!(meets(&turn, &[], &stops(&order), &far), Ok(false), "{order:?}");
    }
    assert_eq!(meets(&turn, &[], &every(&turn), &near), Ok(true));
    assert_eq!(meets(&turn, &[], &every(&turn), &far), Ok(false));
}

/// A block that only one of the two orders goes through.
#[test]
fn a_strike_in_one_order_alone_is_found() {
    let turn = turn();
    // Over the arc of the holder when Z is down first, under it when the
    // rotaries go first.
    let high = block([-10.0, -60.0, 82.0], [10.0, -50.0, 90.0]);
    let first = |z: f64| stops(&[[z, 1.0 - z, 1.0 - z], DONE]);
    assert_eq!(meets(&turn, &[], &first(0.0), &high), Ok(true), "the rotaries turn at the clearance");
    assert_eq!(meets(&turn, &[], &first(1.0), &high), Ok(false), "Z is down first");
    assert_eq!(meets(&turn, &[], &every(&turn), &high), Ok(true));
}

/// The table turns the part and the tool stays upright: a clamp beside the
/// bar that stands still is clear, and one that rides the part is not.
#[test]
fn steel_that_stands_still_is_read_in_the_frame_of_the_machine() {
    let (turn, near) = (turn(), clamp(-60.0));
    let table = [TurnTable { joint: 0, line: X }];
    for way in [every(&turn), stops(&[DONE]).to_vec()] {
        assert_eq!(meets(&turn, &table, &way, &near), Ok(false));
        assert_eq!(meets(&turn, &[], &way, &near), Ok(true));
    }
    // The tip goes round the bar at its own radius, and ends over it.
    let stack = stack();
    let read = FirstTurnSteel::new(&turn, &table, &stack, 0.0).expect("readable");
    let (tip, axis) = read.place(DONE);
    assert!(way(tip, Point3::new(0.0, 0.0, 17.5)) < 1e-9 && axis == [0.0, 0.0, 1.0], "{tip:?} {axis:?}");
    // With the rotary first, the tip swings out to Y13.4 on the machine.
    let beside = block([-5.0, 14.0, -20.0], [5.0, 30.0, 60.0]);
    assert_eq!(meets(&turn, &table, &stops(&[[0.0, 1.0, 1.0], DONE]), &beside), Ok(true));
    assert_eq!(meets(&turn, &table, &stops(&[[0.0, 1.0, 1.0], DONE]), &block([-5.0, 60.0, -20.0], [5.0, 80.0, 60.0])), Ok(false));
}

/// Two tables, and a table under a head: the tool leans by the head alone.
#[test]
fn a_pair_carries_the_tool_to_the_lean_of_its_head() {
    let mut turn = FirstTurn { to: Point3::new(4.0, -9.0, 6.0), from_z: 30.0, joints: [35.0, 70.0], a_outer: true };
    let stack = stack();
    let (a, b) = (TurnTable { joint: 0, line: X }, TurnTable { joint: 1, line: Y });
    let lean = |turn: &FirstTurn, tables: &[TurnTable]| FirstTurnSteel::new(turn, tables, &stack, 0.0).expect("readable").place(DONE).1;
    let near = |x: [f64; 3], y: [f64; 3]| (0..3).all(|k| (x[k] - y[k]).abs() < 1e-9);
    assert!(near(lean(&turn, &[a, b]), [0.0, 0.0, 1.0]));
    let (s, c) = 70f64.to_radians().sin_cos();
    assert!(near(lean(&turn, &[a]), [s, 0.0, c]), "the head has B");
    turn.a_outer = false;
    assert!(near(lean(&turn, &[b, a]), [0.0, 0.0, 1.0]));
    let (s, c) = 35f64.to_radians().sin_cos();
    assert!(near(lean(&turn, &[b]), [0.0, -s, c]), "the head has A");
}

/// No point of the tool moves more than the bound of its axis, on tables with
/// lines that do not meet too.
#[test]
fn the_bound_on_the_motion_holds() {
    let turn = FirstTurn { to: Point3::new(12.0, -31.0, -8.0), from_z: 45.0, joints: [95.0, -140.0], a_outer: true };
    let off = RotaryAxis { origin: Point3::new(3.0, 0.0, 25.0), dir: [0.0, 1.0, 0.0] };
    let (a, b) = (TurnTable { joint: 0, line: X }, TurnTable { joint: 1, line: off });
    let stack = stack();
    for tables in [&[][..], &[a], &[a, b]] {
        let read = FirstTurnSteel::new(&turn, tables, &stack, 0.0).expect("readable");
        for k in 0..3 {
            for (i, j) in [(0, 0), (3, 7), (10, 4), (6, 10)] {
                let mut at = [f64::from(i) / 10.0, f64::from(j) / 10.0, f64::from(i) / 10.0];
                at[k] = 0.4;
                let (p, u) = read.place(at);
                at[k] = 0.41;
                let (q, v) = read.place(at);
                let point = |p: Point3, u: [f64; 3]| Point3::new(p.x + 80.0 * u[0], p.y + 80.0 * u[1], p.z + 80.0 * u[2]);
                let moved = way(p, q).max(way(point(p, u), point(q, v)));
                assert!(moved <= 0.01 * read.travel[k] + 1e-9, "axis {k} on {} tables: {moved} over {}", tables.len(), 0.01 * read.travel[k]);
            }
        }
    }
}

fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| Point3::new(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
    [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]].map(|[a, b, c]| Triangle::new(p(a), p(b), p(c))).to_vec()
}

/// Two closed blocks with a wide gap: one fixture with one box.
fn hollow() -> Vec<Triangle> {
    [cube([-200.0, -70.0, 0.0], [-150.0, -60.0, 15.0]), cube([150.0, -70.0, 0.0], [200.0, -60.0, 15.0])].concat()
}

#[test]
fn the_gap_of_a_closed_mesh_is_clear_and_its_steel_is_not() {
    let steel = block([-200.0, -70.0, 0.0], [200.0, -60.0, 15.0]);
    let (stack, mut turn) = (stack(), turn());
    let mesh = MeshedFixture::new("vise", steel, hollow().into());
    let open = MeshedFixture::new("vise", steel, hollow()[1..].to_vec().into());
    let read = |turn: &FirstTurn, mesh: Option<&MeshedFixture>| FirstTurnSteel::new(turn, &[], &stack, 0.0).expect("a reading").meets(&every(turn), &steel, mesh);
    assert_eq!(read(&turn, None), Ok(true), "the box closes the gap");
    assert_eq!(read(&turn, Some(&mesh)), Ok(false));
    assert_eq!(read(&turn, Some(&open)), Ok(true), "an open mesh proves nothing");
    turn.to.x = 175.0;
    assert_eq!(read(&turn, Some(&mesh)), Ok(true));
    // A tool that is all inside the steel touches no face of it.
    let (lo, hi) = ([-500.0; 3], [500.0; 3]);
    let solid = MeshedFixture::new("solid", block(lo, hi), cube(lo, hi).into());
    let inside = FirstTurnSteel::new(&turn, &[], &stack, 0.0).expect("a reading").meets(&every(&turn), &block(lo, hi), Some(&solid));
    assert_eq!(inside, Ok(true));
}

/// The distance that the control can leave the turn by counts against the job.
#[test]
fn the_pad_makes_a_near_miss_a_strike() {
    let (turn, stack) = (turn(), stack());
    // The holder goes out to its far corner: 17.5 + hypot(80, 20) from the axis at the most.
    let beside = clamp(-101.0);
    let read = |pad: f64| FirstTurnSteel::new(&turn, &[], &stack, pad).expect("a reading").meets(&every(&turn), &beside, None);
    assert_eq!(read(0.0), Ok(false));
    assert_eq!(read(6.0), Ok(true));
}

#[test]
fn what_cannot_be_read_is_an_error() {
    let steel = clamp(-60.0);
    let bad = |f: fn(&mut FirstTurn)| {
        let mut t = turn();
        f(&mut t);
        meets(&t, &[], &stops(&[DONE]), &steel)
    };
    assert!(bad(|t| t.joints[1] = f64::NAN).is_err() && bad(|t| t.from_z = f64::INFINITY).is_err() && bad(|t| t.to.y = f64::NAN).is_err());
    let turn = turn();
    assert!(meets(&turn, &[], &stops(&[[f64::NAN; 3]]), &steel).is_err());
    let flat = RotaryAxis { origin: Point3::ZERO, dir: [0.0; 3] };
    assert!(meets(&turn, &[TurnTable { joint: 0, line: flat }], &stops(&[DONE]), &steel).is_err());
    assert!(meets(&turn, &[TurnTable { joint: 2, line: X }], &stops(&[DONE]), &steel).is_err());
    for pad in [-1.0, f64::NAN] {
        assert!(FirstTurnSteel::new(&turn, &[], &stack(), pad).is_err());
    }
    assert!(FirstTurnSteel::new(&turn, &[], &[], 0.0).is_err(), "no tool");
    // Steel that is nowhere is a strike, never clear.
    assert_eq!(meets(&turn, &[], &stops(&[DONE]), &block([f64::NAN; 3], [1.0; 3])), Ok(true));
}
