//! Pins of the first turn of a rotary operation (#9914): the ways that a
//! control can turn, and what each of them goes through.
//! Provenance: our own fixtures, an r 6 bar of part and stock along X.

use super::*;

pub(super) fn bar(r: f64) -> Vec<Triangle> {
    long_bar(r, 16.0)
}

pub(super) fn long_bar(r: f64, half: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * (j % 32) as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..32 {
        let (a, b, c, d) = (v(j, -half), v(j + 1, -half), v(j, half), v(j + 1, half));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
    }
    f
}

pub(super) fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

pub(super) const AX: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
pub(super) const LAW: RotaryLaw = RotaryLaw { cell: 0.5, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
const DONE: [f64; 3] = [1.0; 3];

/// The turn to the joints `a`, `b` with the tip at radius `r`, from Z30.
pub(super) fn turn(a: f64, b: f64, a_outer: bool, r: f64) -> FirstTurn {
    let mut t = FirstTurn { to: Point3::ZERO, from_z: 30.0, joints: [a, b], a_outer };
    let n = t.axis(1.0, 1.0);
    t.to = Point3::new(r * n[0], r * n[1], r * n[2]);
    t
}

fn read(stock: f64) -> FirstTurnLaw {
    FirstTurnLaw::new(&AX, (Some(&bar(stock)), None), &bar(6.0), &cutter(), &LAW).unwrap_or_else(|e| panic!("{e}"))
}

pub(super) fn travel(t: &FirstTurn) -> [f64; 3] {
    [t.to.z - t.from_z, t.joints[0], t.joints[1]]
}

fn every_way(t: &FirstTurn) -> Vec<TurnWay> {
    turn_ways(travel(t), [None; 3])
}

fn stays_out(t: &FirstTurn, stock: Option<&[Triangle]>) -> Option<bool> {
    FirstTurnLaw::stays_out(t, &every_way(t), &AX, (stock, None), &bar(6.0), &cutter(), &LAW)
}

#[test]
fn each_axis_at_its_own_rate_stops_when_it_is_there() {
    // Z needs 1 s, A 2 s and B 4 s.
    let read = turn_ways([-20.0, 30.0, 60.0], [Some(20.0), Some(15.0), Some(15.0)]);
    assert_eq!(read, [TurnWay::Stops(vec![DONE]), TurnWay::Stops(vec![[1.0, 0.5, 0.25], [1.0, 1.0, 0.5], DONE])]);
}

/// The two stated axes go together, and the third is read at each place.
#[test]
fn one_rate_that_is_not_stated_keeps_the_two_that_are() {
    let stated = [Some(20.0), Some(15.0), Some(15.0)];
    let ways = |k: usize, rate: Option<f64>| {
        let mut rates = stated;
        rates[k] = rate;
        turn_ways([-20.0, 30.0, 60.0], rates)
    };
    // Z needs 1 s, A 2 s and B 4 s.
    let want = [
        [vec![[1.0, 0.0, 0.0], [1.0, 1.0, 0.5], DONE], vec![[0.0, 1.0, 0.5], [0.0, 1.0, 1.0], DONE]],
        [vec![[0.0, 1.0, 0.0], [1.0, 1.0, 0.25], DONE], vec![[1.0, 0.0, 0.25], [1.0, 0.0, 1.0], DONE]],
        [vec![[0.0, 0.0, 1.0], [1.0, 0.5, 1.0], DONE], vec![[1.0, 0.5, 0.0], [1.0, 1.0, 0.0], DONE]],
    ];
    for (k, [first, last]) in want.into_iter().enumerate() {
        let mut times = [Some(1.0), Some(2.0), Some(4.0)];
        times[k] = None;
        let want = [TurnWay::Stops(vec![DONE]), TurnWay::Stops(first), TurnWay::Stops(last), TurnWay::Within(times)];
        // A rate that is no rate is not stated.
        for rate in [None, Some(0.0), Some(-5.0), Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(ways(k, rate), want, "axis {k} at {rate:?}");
        }
    }
}

#[test]
fn two_rates_that_are_not_stated_read_each_order() {
    let none = turn_ways([-20.0, 30.0, 60.0], [None; 3]);
    assert_eq!(none.len(), 8, "in proportion, six orders, and the places between them: {none:?}");
    assert!(none.contains(&TurnWay::Stops(vec![[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], DONE])), "{none:?}");
    assert_eq!(none.last(), Some(&TurnWay::Within([None; 3])));
    for k in 0..3 {
        let mut rates = [None; 3];
        rates[k] = Some(15.0);
        assert_eq!(turn_ways([-20.0, 30.0, 60.0], rates), none, "one stated rate alone gives no order");
    }
}

#[test]
fn an_axis_that_stands_still_needs_no_rate() {
    let own = |rates| turn_ways([-20.0, 0.0, 180.0], rates);
    assert_eq!(own([Some(20.0), None, Some(90.0)]), [TurnWay::Stops(vec![DONE]), TurnWay::Stops(vec![[1.0, 1.0, 0.5], DONE])]);
    let ends = [TurnWay::Stops(vec![DONE]), TurnWay::Stops(vec![[1.0, 1.0, 0.0], DONE]), TurnWay::Stops(vec![[0.0, 1.0, 1.0], DONE]), TurnWay::Within([None, Some(0.0), None])];
    assert_eq!(own([None; 3]), ends);
    assert_eq!(turn_ways([0.0, 0.0, 180.0], [None; 3]), [TurnWay::Stops(vec![DONE])], "one axis alone has one way");
}

#[test]
fn a_turn_to_the_far_side_goes_through_the_part_in_each_order() {
    for (a, b, a_outer) in [(0.0, 180.0, false), (0.0, 180.0, true), (180.0, 0.0, true), (-1.7, 180.0, false)] {
        let t = turn(a, b, a_outer, 12.0);
        for way in every_way(&t).into_iter().filter(|w| matches!(w, TurnWay::Stops(_))) {
            assert_eq!(read(7.0).strikes(&t, std::slice::from_ref(&way)), Ok(Some(true)), "A{a} B{b}, {way:?}");
        }
        assert_eq!(stays_out(&t, Some(&bar(7.0))), Some(false));
    }
}

#[test]
fn a_turn_on_the_near_side_is_clear() {
    let t = turn(20.0, 0.0, true, 12.0);
    assert_eq!(read(7.0).strikes(&t, &every_way(&t)), Ok(None));
    assert_eq!(stays_out(&t, Some(&bar(7.0))), Some(true));
}

/// The order decides here: the upright ball that goes down first cuts the
/// side of the bar, and the tool that leans out on the way does not.
#[test]
fn clear_in_proportion_is_no_acquittal() {
    let t = turn(130.0, 0.0, true, 12.0);
    let struck: Vec<bool> = every_way(&t).iter().map(|w| read(7.0).strikes(&t, std::slice::from_ref(w)).is_ok_and(|h| h.is_some())).collect();
    assert_eq!(struck, [false, true, false, true], "in proportion, Z first, A first, each place");
    assert!(matches!(read(7.0).strikes(&t, &every_way(&t)), Ok(Some(_))));
}

#[test]
fn the_stock_alone_is_named_as_the_stock() {
    let t = turn(20.0, 0.0, true, 12.0);
    assert_eq!(read(14.0).strikes(&t, &[TurnWay::Stops(vec![DONE])]), Ok(Some(false)));
}

/// The mesh of a declared round is inside it (#9852). Over the middle of a
/// flat side, a tip that is over the mesh is 0.2 mm in the round.
#[test]
fn the_true_round_of_the_stock_is_read() {
    let mut mesh = bar(60.0);
    for k in 0..32 {
        let (rim, next) = (mesh[2 * k], mesh[2 * k + 1]);
        mesh.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), rim.b, rim.a));
        mesh.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), next.c, next.b));
    }
    let round = RoundBar::of(&mesh).expect("a round bar");
    let t = FirstTurn { from_z: 90.0, ..turn(180.0 / 32.0, 0.0, true, 59.8) };
    for (round, want) in [(None, None), (Some(round), Some(false))] {
        let read = FirstTurnLaw::new(&AX, (Some(&mesh), round), &bar(6.0), &cutter(), &LAW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(read.strikes(&t, &every_way(&t)), Ok(want), "{round:?}");
        let out = FirstTurnLaw::stays_out(&t, &every_way(&t), &AX, (Some(&mesh), round), &bar(6.0), &cutter(), &LAW);
        assert_eq!(out, Some(false), "the door is not shut on either");
    }
}

#[test]
fn a_turn_about_the_work_keeps_the_radius_and_the_tool_radial() {
    let t = turn(180.0, 0.0, true, 12.0);
    let (to, axis) = read(7.0).about(t.to, t.axis(1.0, 1.0), 90.0);
    for (got, want) in [(to.x, 0.0), (to.y, 12.0), (to.z, 0.0), (axis[0], 0.0), (axis[1], 1.0), (axis[2], 0.0)] {
        assert!((got - want).abs() < 1e-9, "{to:?} {axis:?}");
    }
}

#[test]
fn what_cannot_be_read_is_never_clear() {
    let t = turn(180.0, 0.0, true, 12.0);
    for bad in [FirstTurn { from_z: f64::NAN, ..t }, FirstTurn { joints: [f64::NAN, 0.0], ..t }, FirstTurn { to: Point3::new(f64::NAN, 0.0, 0.0), ..t }] {
        assert!(read(7.0).strikes(&bad, &every_way(&t)).is_err());
        assert_eq!(stays_out(&bad, None), None);
    }
    let flat = RotaryAxis { origin: Point3::ZERO, dir: [0.0; 3] };
    assert!(FirstTurnLaw::new(&flat, (None, None), &bar(6.0), &cutter(), &LAW).is_err());
    // No work at all is not a clear turn.
    assert_eq!(FirstTurnLaw::stays_out(&t, &every_way(&t), &AX, (None, None), &[], &cutter(), &LAW), None);
}

#[path = "rotary_first_rates_tests.rs"]
mod rates;
#[path = "rotary_first_flat_tests.rs"]
mod flat;
