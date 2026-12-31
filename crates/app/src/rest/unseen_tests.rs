//! Pins of #9373, #9406 and #9415 on the parts of a facet that are asked. The jobs are
//! in `tests/drill_prior/carried_rib_9373.rs` and `carried_strip_9406.rs`.
//! Provenance: our own synthetic fixtures.

use super::*;

fn facet(slope: f64) -> Vec<Point3> {
    [(0.0, 0.0), (10.0, 0.0), (0.0, 4.0)].map(|(x, y)| Point3::new(x, y, 5.0 + slope * x)).to_vec()
}

/// The two halves are the whole facet, and they keep its slope.
#[test]
fn the_halves_of_a_facet_are_the_whole_facet() {
    let mut parts = vec![facet(0.1)];
    for _ in 0..5 {
        parts = parts.iter().flat_map(|p| halves(p, rect(p))).filter(|p| !is_edge_on(p, rect(p))).collect();
    }
    assert!((parts.iter().map(|p| extent(p)).sum::<f64>() - 20.0).abs() < 1e-9);
    assert!(parts.iter().flatten().all(|p| (p.z - 5.0 - 0.1 * p.x).abs() < 1e-9));
    assert!(parts.iter().all(|p| rect(p)[1] - rect(p)[0] < 1.3), "the longer side is halved");
}

/// A wall is not asked, and a part with no width is not asked.
#[test]
fn a_wall_is_edge_on() {
    let wall = [Point3::new(1.2, 0.0, 0.0), Point3::new(1.2, 9.0, 0.0), Point3::new(1.2, 9.0, 5.0)];
    assert!(is_edge_on(&wall, rect(&wall)));
    assert!(is_edge_on(&[], rect(&[])));
    assert!(!is_edge_on(&facet(0.0), rect(&facet(0.0))));
}

/// The heights at which a rectangle is in the box: under the top, and none beside a side.
#[test]
fn the_heights_in_the_box_follow_the_turn() {
    let body = Arc::new(Body::on_floor(crate::stock_sim::Dexel::block(0.0, 0.0, 10.0, 10.0, 5.0, 1.0).expect("grid"), 0.0));
    let record = |to_here: Vec<CarryTurn>| Record { common: body.clone(), copies: Vec::new(), to_here };
    let now = (Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 4.0));
    let (_, to) = record(Vec::new()).heights_in([1.0, 2.0, 1.0, 2.0], now).expect("in the box");
    assert!((to - 4.0).abs() < 1e-5, "{to}");
    assert!(record(Vec::new()).heights_in([9.0, 11.0, 1.0, 2.0], now).is_none(), "over the side");
    // The old Z is along -Y here: the box ends the heights at its two sides in Y.
    let turn = crate::stock_sim::TiltTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0, 0.0, 0.0]).map(CarryTurn::Tilted).expect("turn");
    let (from, to) = record(vec![turn]).heights_in([1.0, 2.0, 1.0, 2.0], now).expect("in the box");
    assert!((from + 10.0).abs() < 1e-5 && to.abs() < 1e-5, "{from} {to}");
}

/// Ball grooves of 12 mm along Y, down to Z4 of a block of 24 x 40 x 9, each at one of `at`.
/// The block stands on its edge then: the grooves go along Z, and the old top is at Y9.
fn grooves(at: &[f64]) -> Record {
    use crate::cl::{Move, MoveKind};
    use crate::stock_sim::{CarriedStock, Dexel, SimOp};
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-12.0, -20.0, 12.0, 20.0, 9.0, 0.75).expect("grid"), 0.0));
    let moves: Vec<Move> = at.iter().map(|x| Move::new(MoveKind::Feed, Point3::new(*x, -35.0, TIP), Point3::new(*x, 35.0, TIP), Some(600.0))).collect();
    stock.simulate(&[SimOp { moves: &moves, radius: R, ball: true, cone: None, corner: None }]).expect("cuts");
    let turn = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]], [0.0; 3]).expect("on its edge");
    let body = Arc::new(stock.carry_through(&turn).expect("turned").into_body().expect("body"));
    Record { common: body, copies: Vec::new(), to_here: Vec::new() }
}
const TIP: f64 = 4.0;
const R: f64 = 6.0;

/// A line 0.0002 mm beside the groove at X0, `dx` from its middle.
fn beside(dx: f64) -> Point3 {
    Point3::new(dx, TIP + R - ((R + 0.0002).powi(2) - dx * dx).sqrt(), 55.0)
}

/// #9392: a line 0.0002 mm beside a ball groove spends the budget of the exact read. In the
/// air of the next groove it is no metal, and in the metal under the groove it still is.
#[test]
fn a_line_that_spends_its_budget_is_metal_only_where_metal_stands() {
    let record = grooves(&[0.0, 6.0]);
    let (air, metal) = (beside(5.0), beside(1.0));
    for p in [air, metal] {
        assert!(record.common.continuous_spans_at(p.x, p.y).is_err(), "the exact read must refuse {p:?}");
    }
    let left = Cell::new(REFUSED);
    assert_eq!(record.standing(air, &left), None);
    let (lo, hi) = record.standing(metal, &left).expect("metal");
    assert!((lo + 20.0).abs() < 1e-6 && (hi - 20.0).abs() < 1e-6, "{lo} {hi}");
    // With no work left, each refused line is metal at the place that is asked.
    for p in [air, metal] {
        assert_eq!(record.standing(p, &Cell::new(0)), Some((p.z, p.z)));
    }
}

/// The box over `n` grooves beside each other, from the uncut face over them, and the height of
/// the cusps that the grooves leave. `work`: what the refused lines can spend; the rest comes back.
fn box_over(n: u32, work: usize) -> (f64, f64, usize) {
    let step = 36.0 / f64::from(n - 1);
    let record = grooves(&(0..n).map(|i| -17.375 + step * f64::from(i)).collect::<Vec<_>>());
    let cusp = TIP + R - (R * R - step * step / 4.0).sqrt();
    let c = |x: f64, y: f64| Point3::new(x, y, 20.0);
    let facets = [[c(-12.0, 0.0), c(12.0, 0.0), c(12.0, 9.0)], [c(-12.0, 0.0), c(12.0, 9.0), c(-12.0, 9.0)]];
    let columns = (Point3::new(-12.0, 0.0, -20.0), Point3::new(12.0, cusp, 20.0));
    let left = Cell::new(work);
    let now = record.grown(&facets, columns, (columns.0, Point3::new(12.0, 9.0, 20.0)), &left).expect("not cancelled");
    (now.1.y, cusp, left.get())
}

/// #9408, review: each refused line is slow, and a line in the air ends no part of a facet. So
/// the parts went on for hours. The refused lines share a limit of work: under it the box ends
/// at the cusps, and after it a refused line is metal and the box goes out to it.
#[test]
fn the_refused_lines_of_one_read_share_a_limit_of_work() {
    let (side, cusp, left) = box_over(7, REFUSED);
    assert!((side - cusp).abs() < 1e-9 && left > 0 && left < REFUSED, "{side}, cusps to {cusp}, {left} left");
    let (side, cusp, left) = box_over(7, 400_000);
    assert!(side > cusp + 1.0 && left == 0, "{side}, cusps to {cusp}, {left} left");
}

#[test]
fn a_turn_is_taken_back() {
    let turn = crate::stock_sim::TiltTurn::from_matrix([[0.8, -0.6, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]], [3.0, -2.0, 7.0]).map(CarryTurn::Tilted).expect("turn");
    let p = unapply(&turn, turn.apply(Point3::new(1.0, 2.0, 3.0)));
    assert!((p.x - 1.0).abs() < 1e-12 && (p.y - 2.0).abs() < 1e-12 && (p.z - 3.0).abs() < 1e-12, "{p:?}");
}
