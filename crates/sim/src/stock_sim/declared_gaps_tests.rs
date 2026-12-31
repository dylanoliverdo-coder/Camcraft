//! Pins of [`super::DeclaredGaps`] (#9139, #9199): our own synthetic blocks.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::cube;

fn block(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, z)).facets.to_vec()
}

fn grid() -> Dexel {
    Dexel::block(-10.0, -10.0, 10.0, 10.0, 30.0, 0.5).expect("grid")
}

/// `facets` turned by 45 degrees about Z.
fn turned(facets: &[Triangle]) -> Vec<Triangle> {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let t = |p: Point3| Point3::new(s * (p.x - p.y), s * (p.x + p.y), p.z);
    facets.iter().map(|f| Triangle::new(t(f.a), t(f.b), t(f.c))).collect()
}

fn top(g: &Dexel, x: f64, y: f64) -> f64 {
    g.top_at(g.col(Point2::new(x, y)).expect("on the grid"))
}

/// `declared` is of boxes, each with 12 facets.
fn gaps(declared: &[Triangle], carried: &[Triangle]) -> Option<DeclaredGaps> {
    let bodies: Vec<Vec<Triangle>> = declared.chunks(12).map(<[Triangle]>::to_vec).collect();
    DeclaredGaps::of(&grid(), declared, Some(&bodies), carried).expect("readable")
}

/// Equal blocks, a lower one, a narrower one, and the same stepped model on the
/// two sides: nothing is declared over an empty part.
#[test]
fn a_stock_that_fills_the_declared_block_has_no_gap() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let step = [block(-10.0, -10.0, 0.0, 10.0, 30.0), block(0.0, -10.0, 10.0, 10.0, 10.0)].concat();
    for declared in [&full, &block(-10.0, -10.0, 10.0, 10.0, 12.0), &block(-7.3, -4.1, 6.2, 9.9, 30.0), &step] {
        assert!(gaps(declared, &full).is_none());
    }
    assert!(gaps(&step, &step).is_none(), "the same model on the two sides");
}

/// The low side of a step and the corners beside a turned block are gaps, one
/// column wider than they read; the rest keeps its top.
#[test]
fn the_empty_part_of_the_bounds_is_a_gap() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let step = [block(-10.0, -10.0, 0.0, 10.0, 30.0), block(0.0, -10.0, 10.0, 10.0, 10.0)].concat();
    let left = grid().with_tops(&vec![5.0; 1600]);
    let filled = gaps(&full, &step).expect("a gap").fill(&left, Ok).expect("filled");
    assert_eq!([top(&filled, 5.0, 0.0), top(&filled, -0.25, 0.0), top(&filled, -0.75, 0.0)], [30.0, 30.0, 5.0]);
    let diamond = turned(&full);
    let filled = gaps(&full, &diamond).expect("a gap");
    assert!(filled.tops.iter().all(|t| *t == f64::NEG_INFINITY || *t == 30.0));
    // The turned square holds |x| + |y| up to 14.14.
    let filled = filled.fill(&left, Ok).expect("filled");
    assert_eq!([top(&filled, 9.0, 9.0), top(&filled, 5.0, 5.0)], [30.0, 5.0]);
}

/// #9245, #9293: a declared block that is not closed is its solid outer box, beside
/// the carried stock too. The same mesh on the two sides has no gap.
#[test]
fn a_declared_stock_that_is_not_closed_is_its_outer_box() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let mut open = full.clone();
    open.retain(|f| [f.a, f.b, f.c].iter().any(|p| p.z < 29.0));
    assert_eq!(open.len(), 10);
    let left = grid().with_tops(&vec![5.0; 1600]);
    let filled = DeclaredGaps::of(&grid(), &open, None, &turned(&full)).expect("readable").expect("a gap").fill(&left, Ok).expect("filled");
    assert_eq!([top(&filled, 9.0, 9.0), top(&filled, 5.0, 5.0)], [30.0, 5.0]);
    // The corners of the box where the mesh itself has nothing.
    let mut round = turned(&block(-7.0, -7.0, 7.0, 7.0, 30.0));
    round.remove(0);
    let low = block(-10.0, -10.0, 10.0, 10.0, 10.0);
    let filled = DeclaredGaps::of(&grid(), &round, None, &low).expect("readable").expect("a gap").fill(&left, Ok).expect("filled");
    assert_eq!(top(&filled, 9.0, 9.0), 30.0);
    assert!(DeclaredGaps::of(&grid(), &round, None, &round).expect("readable").is_none(), "the same mesh");
}

/// The proof of the module law: no point of the declared block without carried
/// material is in a column that keeps the carried top.
#[test]
fn no_part_of_a_kept_column_is_empty() {
    let full = block(-9.9, -9.7, 9.8, 9.9, 30.0);
    let carried = turned(&full);
    let g = grid();
    let gaps = gaps(&full, &carried).expect("a gap");
    let fine: Vec<f64> = (0..400).map(|i| -9.975 + 0.05 * f64::from(i)).collect();
    let (want, have) = (tops_at(&full, &fine, &fine), tops_at(&carried, &fine, &fine));
    for (n, (w, h)) in want.iter().zip(&have).enumerate().filter(|(_, (w, h))| *w > *h) {
        let q = Point2::new(fine[n % 400], fine[n / 400]);
        let k = g.col(q).expect("on the grid");
        assert_eq!(gaps.tops[k], 30.0, "{q:?}: declared {w}, carried {h}");
    }
}

/// Only the operations of the setup itself cut a gap, and the higher top stands.
#[test]
fn a_gap_is_cut_by_the_given_cut_only() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let step = [block(-10.0, -10.0, 0.0, 10.0, 30.0), block(0.0, -10.0, 10.0, 10.0, 10.0)].concat();
    let left = grid().with_tops(&vec![5.0; 1600]);
    let cut = |mut d: Dexel| {
        for (x, z) in [(5.25, 12.0), (7.25, 2.0)] {
            let k = d.col(Point2::new(x, 0.0)).ok_or("off")?;
            d.set(k, z);
        }
        Ok(d)
    };
    let filled = gaps(&full, &step).expect("a gap").fill(&left, cut).expect("filled");
    assert_eq!([top(&filled, 5.25, 0.0), top(&filled, 7.25, 0.0), top(&filled, 8.25, 0.0)], [12.0, 5.0, 30.0]);
    let small = Dexel::block(0.0, 0.0, 1.0, 1.0, 1.0, 0.5).expect("grid");
    assert!(gaps(&full, &step).expect("a gap").fill(&small, Ok).is_err(), "a different grid is refused");
}

/// #9199: a column that was cut through is air down to the underside of the
/// carried stock and material under it. A higher top stands, the setup's own cut
/// counts, and noise on the bottom is no gap.
#[test]
fn material_under_the_carried_stock_is_a_gap() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let deeper = |z: f64| cube(Point3::new(-10.0, -10.0, z), Point3::new(10.0, 10.0, 30.0)).facets.to_vec();
    assert!(gaps(&deeper(-5e-6), &full).is_none(), "noise");
    let mut left = grid().with_tops(&vec![f64::NEG_INFINITY; 1600]);
    let high = left.col(Point2::new(5.25, 0.0)).expect("on the grid");
    left.set(high, 12.0);
    let cut = |mut d: Dexel| {
        let k = d.col(Point2::new(7.25, 0.0)).ok_or("off")?;
        d.set(k, -4.0);
        Ok(d)
    };
    let filled = gaps(&deeper(-20.0), &full).expect("a gap").fill(&left, cut).expect("filled");
    assert_eq!([top(&filled, 0.0, 0.0), top(&filled, 5.25, 0.0), top(&filled, 7.25, 0.0)], [0.0, 12.0, -4.0]);
}

/// #9199: only the columns under the high side of a step are a gap, one column
/// wider than they read, and the gap ends at the underside of the step.
#[test]
fn the_empty_part_under_a_step_is_a_gap() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let high = cube(Point3::new(0.0, -10.0, 20.0), Point3::new(10.0, 10.0, 30.0)).facets.to_vec();
    let step = [block(-10.0, -10.0, 0.0, 10.0, 30.0), high].concat();
    let left = grid().with_tops(&vec![f64::NEG_INFINITY; 1600]);
    let filled = gaps(&full, &step).expect("a gap").fill(&left, Ok).expect("filled");
    assert_eq!([top(&filled, 5.0, 0.0), top(&filled, -0.25, 0.0), top(&filled, -0.75, 0.0)], [20.0, 20.0, f64::NEG_INFINITY]);
}

/// A laid bar's section says "air" beside the bar at each height. The block
/// that is declared over it is not air there.
#[test]
fn a_grid_of_declared_tops_has_no_laid_section() {
    let bar = Dexel::laid_cylinder(20.0, 20.0, true, 0.5).expect("bar");
    assert!(bar.laid.is_some());
    let filled = bar.with_tops(&vec![10.0; bar.nx * bar.ny]);
    let read = |d: &Dexel| d.record_free_top_in_disk(Point2::new(5.0, 9.75), 0.1);
    assert!(filled.laid.is_none() && read(&filled).is_none(), "the column tops answer");
}

#[test]
fn a_point_that_is_not_a_number_is_refused() {
    let full = block(-10.0, -10.0, 10.0, 10.0, 30.0);
    let mut bad = full.clone();
    bad[0].a.x = f64::NAN;
    assert!(DeclaredGaps::of(&grid(), &bad, None, &full).is_err());
    assert!(DeclaredGaps::of(&grid(), &full, None, &bad).is_err());
}
