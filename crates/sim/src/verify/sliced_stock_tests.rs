//! #9360: tests of [`super`], on our own synthetic solids.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::cube;
use crate::verify::{Mode, ToolGeom, Warning, verify};

/// Half the diagonal of a square of 60: how far the block on its edge goes from its axis.
const HALF: f64 = 30.0 * std::f64::consts::SQRT_2;
/// The height of its widest line.
const WIDE: f64 = 26.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A bar along X from X-50 to X50 with the section `ring` in Y and Z, counter-clockwise seen from +X.
fn bar(ring: &[(f64, f64)]) -> Vec<Triangle> {
    let n = ring.len();
    let at = |x: f64, k: usize| p(x, ring[k % n].0, ring[k % n].1);
    let mut f = Vec::new();
    for k in 0..n {
        f.push(Triangle::new(at(-50.0, k), at(50.0, k + 1), at(50.0, k)));
        f.push(Triangle::new(at(-50.0, k), at(-50.0, k + 1), at(50.0, k + 1)));
    }
    for k in 1..n - 1 {
        f.push(Triangle::new(at(50.0, 0), at(50.0, k), at(50.0, k + 1)));
        f.push(Triangle::new(at(-50.0, 0), at(-50.0, k + 1), at(-50.0, k)));
    }
    f
}

/// The block of the issue, 100 x 60 x 60 on its edge.
fn on_edge() -> Vec<Triangle> {
    bar(&[(0.0, WIDE - HALF), (HALF, WIDE), (0.0, WIDE + HALF), (-HALF, WIDE)])
}

/// The outline that slices give: 2.65 mm inside the widest line.
fn outline() -> Region {
    let y = HALF - 2.65;
    Region::new(vec![Loop::new(vec![Point2::new(-50.0, -y), Point2::new(50.0, -y), Point2::new(50.0, y), Point2::new(-50.0, y)]).expect("loop")]).expect("region")
}

const TOOL: ToolGeom = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 30.0 };

fn judged(moves: Vec<Move>, facets: Option<&[Triangle]>) -> Vec<Warning> {
    let outline = outline();
    let cx = VerifyContext {
        region: &outline,
        stock: Some(&outline),
        stock_facets: facets,
        tool: &TOOL,
        mode: Mode::Area,
        stock_top_z: WIDE + HALF,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    let hits = |w: &Warning| matches!(w, Warning::RapidInStock { .. });
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx).into_iter().filter(hits).collect()
}

/// Along the widest line at height `z`, the cutter `deep` mm past the edge.
fn hop(z: f64, deep: f64) -> Move {
    Move::new(MoveKind::Rapid, p(-61.0, HALF + 3.0 - deep, z), p(61.0, HALF + 3.0 - deep, z), None)
}

const HELD: [Warning; 1] = [Warning::RapidInStock { at: 0 }];

#[test]
fn a_hop_in_metal_past_the_outline_is_held() {
    let block = on_edge();
    for deep in [0.1, 1.0, 2.0, 2.5] {
        assert_eq!(judged(vec![hop(WIDE - 2.0, deep)], Some(&block)), HELD, "{deep} mm in it");
        assert_eq!(judged(vec![hop(WIDE - 2.0, deep)], None), vec![], "{deep} mm in it: the outline alone misses it");
    }
    assert_eq!(judged(vec![hop(WIDE - 2.0, -0.1)], Some(&block)), vec![], "clear of it");
}

/// 1 mm past the edge the metal goes from Z25 to Z27 only. A hop over it is
/// clear, and so is one in the channel that a cut before it opened.
#[test]
fn a_hop_over_the_metal_or_in_its_own_channel_is_clear() {
    let block = on_edge();
    assert_eq!(judged(vec![hop(WIDE + 0.9, 1.0)], Some(&block)), HELD, "under the top of the metal");
    assert_eq!(judged(vec![hop(WIDE + 1.1, 1.0)], Some(&block)), vec![], "over the metal");
    let mut cut = hop(WIDE - 2.0, 1.0);
    (cut.kind, cut.feed) = (MoveKind::Feed, Some(500.0));
    assert_eq!(judged(vec![cut, hop(WIDE - 2.0, 1.0)], Some(&block)), vec![], "in its own channel");
}

#[test]
fn a_rapid_down_into_that_metal_is_held_one_time() {
    let block = on_edge();
    let down = |to: f64, deep: f64| Move::new(MoveKind::Rapid, p(0.0, HALF + 3.0 - deep, 100.0), p(0.0, HALF + 3.0 - deep, to), None);
    assert_eq!(judged(vec![down(WIDE - 2.0, 1.0)], Some(&block)), HELD);
    assert_eq!(judged(vec![down(WIDE + 1.1, 1.0)], Some(&block)), vec![], "it stops over the metal");
    assert_eq!(judged(vec![down(WIDE - 2.0, -0.1)], Some(&block)), vec![], "beside it");
}

#[test]
fn only_a_stock_with_one_section_has_an_exact_outline() {
    let upright = cube(p(-50.0, -30.0, 0.0), p(50.0, 30.0, 60.0)).facets.to_vec();
    assert!(outline_is_exact(&upright));
    assert!(outline_is_exact(&[]), "no stock");
    assert!(!outline_is_exact(&on_edge()), "a block on its edge");
    let mut stepped = upright.clone();
    stepped.extend(cube(p(-10.0, -10.0, 60.0), p(10.0, 10.0, 61.0)).facets.iter().copied());
    assert!(!outline_is_exact(&stepped), "a step");
    let mut broken = upright;
    broken[0].a.x = f64::NAN;
    assert!(!outline_is_exact(&broken), "a number that is not finite");
}

/// The bins give the answer of all the facets together, for a round of many
/// facets that lies along X; a stock that cannot be read is metal.
#[test]
fn the_index_reads_as_all_the_facets_do() {
    let ring: Vec<(f64, f64)> = (0..200).map(|k| (std::f64::consts::TAU * f64::from(k) / 200.0).sin_cos()).map(|(s, c)| (40.0 * c, 40.0 * s)).collect();
    let round = bar(&ring);
    let cx = VerifyContext { stock_facets: Some(&round), ..VerifyContext::default() };
    let s = SlicedStock::of(&cx).expect("a round that lies");
    let mut metal = 0;
    for k in 0..4000 {
        let v = |f: f64| (f64::from(k) * f).sin();
        let (q, lo) = (Point2::new(v(1.3) * 55.0, v(2.7) * 43.0), v(0.9) * 45.0);
        let all = metal_between(round.iter(), q, lo, lo + 3.0);
        assert_eq!(s.metal(q, lo, lo + 3.0), all, "({}, {}) from Z{lo}", q.x, q.y);
        metal += usize::from(all);
    }
    assert!((500..3500).contains(&metal), "the sample has the two answers: {metal}");
    let mut broken = round.clone();
    broken[7].b.y = f64::NAN;
    let cx = VerifyContext { stock_facets: Some(&broken), ..VerifyContext::default() };
    let s = SlicedStock::of(&cx).expect("not exact");
    assert!(s.metal(Point2::new(500.0, 0.0), 0.0, 1.0) && !s.metal(Point2::new(500.0, 0.0), 1.0, 0.0));
}
