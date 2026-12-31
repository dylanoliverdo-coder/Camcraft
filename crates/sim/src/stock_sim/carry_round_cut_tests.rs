//! #9460: the proof of air over a bull or ball mill, against the exact record of the cuts.
//! Provenance: our own geometry; no vendor material.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, RegionStock, SimOp};

const TOP: f64 = 10.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn line(a: (f64, f64), b: (f64, f64), z: f64) -> Move {
    Move::new(MoveKind::Feed, p(a.0, a.1, z), p(b.0, b.1, z), Some(300.0))
}

fn cutter(moves: &[Move], radius: f64, corner: Option<f64>) -> SimOp<'_> {
    SimOp { moves, radius, ball: corner.is_none(), cone: None, corner }
}

/// A block of 40 x 40 x 10 mm after `ops`, then `turn`.
fn body(ops: &[SimOp], turn: Option<CarryTurn>) -> Body {
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(0.0, 0.0, 40.0, 40.0, TOP, 1.0).expect("grid"), 0.0));
    stock.simulate(ops).expect("cuts");
    let stock = turn.iter().fold(stock, |s, t| s.carry_through(t).expect("carry"));
    stock.into_body().expect("body")
}

fn read(b: &Body, x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> RegionStock {
    b.classify_region(x, y, z, 0.0, 1e-6, &mut u64::MAX.clone())
}

#[test]
fn the_flat_of_a_bull_mill_is_a_proof_of_air_and_its_corner_is_not() {
    // 12 mm with a corner of 1 mm along Y20: flat to 5 mm from the path, wall at 6 mm.
    let b = body(&[cutter(&[line((5.0, 20.0), (35.0, 20.0), 6.0)], 6.0, Some(1.0))], None);
    assert_eq!(read(&b, (10.0, 30.0), (15.1, 24.9), (6.0, TOP)), RegionStock::Empty);
    assert_eq!(read(&b, (10.0, 30.0), (15.1, 24.9), (0.0, TOP)), RegionStock::Full(vec![(0.0, 6.0)]));
    // At 5.6 mm the corner is 1 - sqrt(1 - 0.36) = 0.2 mm over the tip.
    assert_eq!(read(&b, (10.0, 30.0), (25.0, 25.6), (6.2001, TOP)), RegionStock::Empty);
    assert!(matches!(read(&b, (10.0, 30.0), (25.0, 25.6), (6.19, TOP)), RegionStock::Mixed(d, _) if d < 0.0101));
    // The wall is in the rectangle: nothing is proved.
    assert!(matches!(read(&b, (10.0, 30.0), (25.0, 26.1), (6.0, TOP)), RegionStock::Mixed(d, _) if d == TOP - 6.0));
}

#[test]
fn a_ball_mill_a_ramp_and_a_tapered_cutter() {
    // 12 mm ball: at 3.6 mm from the path the ball is 6 - 4.8 = 1.2 mm over the tip.
    let b = body(&[cutter(&[line((5.0, 20.0), (35.0, 20.0), 6.0)], 6.0, None)], None);
    assert_eq!(read(&b, (10.0, 30.0), (16.4, 23.6), (7.2001, TOP)), RegionStock::Empty);
    assert!(matches!(read(&b, (10.0, 30.0), (16.4, 23.6), (7.19, TOP)), RegionStock::Mixed(..)));
    let ramp = [Move::new(MoveKind::Feed, p(5.0, 20.0, 6.0), p(35.0, 20.0, 5.0), Some(300.0))];
    let b = body(&[cutter(&ramp, 6.0, Some(1.0))], None);
    assert!(matches!(read(&b, (10.0, 30.0), (18.0, 22.0), (7.0, TOP)), RegionStock::Mixed(..)), "a ramp gives no proof");
    let moves = [line((5.0, 20.0), (35.0, 20.0), 6.0)];
    let b = body(&[SimOp { cone: Some(1.0), ..cutter(&moves, 6.0, Some(1.0)) }], None);
    assert!(matches!(read(&b, (10.0, 30.0), (16.0, 24.0), (8.0, TOP)), RegionStock::Mixed(..)), "a taper gives no proof");
}

/// Numbers that are the same in each run (a linear congruential generator).
struct Dice(u64);

impl Dice {
    fn next(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((self.0 >> 33) as f64 / (1u64 << 31) as f64)
    }
}

/// Some level cuts, lines and arcs, of one round cutter.
fn some_moves(d: &mut Dice) -> Vec<Move> {
    (0..3)
        .map(|_| {
            let z = d.next(4.0, 9.0);
            let (a, b) = ((d.next(5.0, 35.0), d.next(5.0, 35.0)), (d.next(5.0, 35.0), d.next(5.0, 35.0)));
            if d.next(0.0, 1.0) < 0.4 {
                return line(a, b, z);
            }
            let (o, r) = ((d.next(12.0, 28.0), d.next(12.0, 28.0)), d.next(1.0, 10.0));
            let at = |t: f64| (o.0 + r * t.cos(), o.1 + r * t.sin());
            let from = d.next(0.0, 6.0);
            let to = from + d.next(0.3, 6.2);
            line(at(from), at(to), z).with_arc(Point2::new(o.0, o.1), d.next(0.0, 1.0) < 0.5)
        })
        .collect()
}

/// What the region read says is true at each point of the rectangle: `Empty` has no metal,
/// `Full` has just its heights in `z`, and `Mixed` has no more metal than it says.
#[test]
fn no_region_that_a_round_cutter_leaves_metal_in_is_read_as_empty() {
    let over = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], [0.0, 40.0, TOP]).expect("turn over");
    let quarter = CarryTurn::from_matrix([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], [40.0, 0.0, 0.0]).expect("quarter turn");
    let mut d = Dice(9460);
    let (mut empty, mut full, mut mixed) = (0, 0, 0);
    for round in 0..120 {
        let moves = some_moves(&mut d);
        let r = d.next(2.0, 7.0);
        let corner = [None, Some(0.3 * r), Some(0.9 * r), Some(r)][round % 4];
        let b = body(&[cutter(&moves, r, corner)], [None, Some(over), Some(quarter)][round % 3]);
        for _ in 0..60 {
            let (x, y, w) = (d.next(3.0, 36.0), d.next(3.0, 36.0), d.next(0.05, 1.5));
            let (a, c) = (d.next(0.0, TOP), d.next(0.0, TOP));
            let (x, y, z) = ((x, x + w), (y, y + d.next(0.05, 1.5)), (a.min(c), a.max(c)));
            let tol = [0.0, 0.2][round % 2];
            let got = b.classify_region(x, y, z, tol, 1e-6, &mut u64::MAX.clone());
            match got {
                RegionStock::Empty => empty += 1,
                RegionStock::Full(_) => full += 1,
                _ => mixed += 1,
            }
            for i in 0..=6 {
                for j in 0..=6 {
                    let at = (x.0 + (x.1 - x.0) * f64::from(i) / 6.0, y.0 + (y.1 - y.0) * f64::from(j) / 6.0);
                    let spans = b.eroded_spans_at(at.0, at.1, tol).expect("spans");
                    let metal: f64 = spans.iter().map(|s| (s.1.min(z.1) - s.0.max(z.0)).max(0.0)).sum();
                    let most = match &got {
                        RegionStock::Empty => 1e-6,
                        RegionStock::Full(all) => {
                            // The cuts over and under `z` are not read.
                            let read: f64 = all.iter().map(|s| (s.1.min(z.1) - s.0.max(z.0)).max(0.0)).sum();
                            assert!((read - metal).abs() < 1e-6, "round {round}, {x:?} {y:?} {z:?} at {at:?}: {all:?} is read, {spans:?} stands");
                            continue;
                        }
                        RegionStock::Mixed(most, _) => *most,
                        RegionStock::Unread(_) => continue,
                    };
                    assert!(metal <= most + 1e-6, "round {round}, {x:?} {y:?} {z:?} at {at:?}: {metal} stands, {got:?} is read");
                }
            }
        }
    }
    assert!(empty > 200 && full > 500 && mixed > 500, "each answer is asked: {empty} {full} {mixed}");
}
