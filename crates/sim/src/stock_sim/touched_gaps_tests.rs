//! #9331: the material that a part of a column touches. Our own blocks.

use super::*;
use crate::geometry::cube;

fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.to_vec()
}

/// A closed prism along X from `x0` to `x1` over the convex `profile` (Y, Z), counterclockwise seen from +X.
fn prism(x0: f64, x1: f64, profile: &[[f64; 2]]) -> Vec<Triangle> {
    let at = |x: f64, k: usize| Point3::new(x, profile[k % profile.len()][0], profile[k % profile.len()][1]);
    let mut out = Vec::new();
    for k in 0..profile.len() {
        out.push(Triangle::new(at(x0, k), at(x1, k + 1), at(x0, k + 1)));
        out.push(Triangle::new(at(x0, k), at(x1, k), at(x1, k + 1)));
        if k > 0 && k + 1 < profile.len() {
            out.push(Triangle::new(at(x1, 0), at(x1, k), at(x1, k + 1)));
            out.push(Triangle::new(at(x0, 0), at(x0, k + 1), at(x0, k)));
        }
    }
    out
}

/// 10 x 10 columns of 1 mm from the origin.
fn lattice() -> Dexel {
    Dexel::block(0.0, 0.0, 10.0, 10.0, 30.0, 1.0).expect("a grid")
}

/// The top of each column of the row of X4 to X5, along Y.
fn along_y(declared: &[Triangle], carried: &[Triangle]) -> Vec<f64> {
    let dex = lattice();
    DeclaredGaps::touched(&dex, declared, true, carried, || Ok(())).expect("readable").map_or_else(
        || vec![f64::NEG_INFINITY; dex.ny],
        |g| {
            let air = dex.with_tops(&vec![f64::NEG_INFINITY; dex.nx * dex.ny]);
            let filled = g.fill(&air, Ok).expect("one grid");
            (0..dex.ny).map(|j| filled.top_at(4 + j * dex.nx)).collect()
        },
    )
}

fn only(row: &[f64]) -> Vec<(usize, f64)> {
    row.iter().copied().enumerate().filter(|(_, t)| t.is_finite()).collect()
}

const AIR: f64 = f64::NEG_INFINITY;

#[test]
fn a_rib_with_no_centre_in_it_is_read_at_its_height() {
    // The centres are at Y4.5 and Y5.5.
    let rib = block([-5.0, 5.1, 0.0], [15.0, 5.3, 20.0]);
    assert_eq!(only(&along_y(&rib, &[])), [(5, 20.0)]);
    let over_the_line = block([-5.0, 4.9, 0.0], [15.0, 5.1, 20.0]);
    assert_eq!(only(&along_y(&over_the_line, &[])), [(4, 20.0), (5, 20.0)]);
    // On a base, as in the issue: the bounds of the rib alone would move the centres into it.
    let base = block([-5.0, -5.0, -5.0], [15.0, 15.0, 0.0]);
    let part = [base.clone(), rib.clone()].concat();
    assert_eq!(only(&along_y(&part, &base)), [(5, 20.0)]);
    assert!(DeclaredGaps::of(&lattice(), &part, Some(&[base.clone(), rib]), &base).expect("readable").is_none(), "the reading at the centres does not see it");
}

#[test]
fn only_the_part_past_the_first_block_counts() {
    let first = block([-5.0, -20.0, 0.0], [15.0, 4.0, 20.0]);
    let moved = |by: f64| block([-5.0, -20.0 + by, 0.0], [15.0, 4.0 + by, 20.0]);
    assert_eq!(only(&along_y(&moved(0.1), &first)), [(4, 20.0)], "a tenth past it");
    assert_eq!(only(&along_y(&moved(1.5), &first)), [(4, 20.0), (5, 20.0)]);
    for by in [0.0, -0.1, -3.0, 1e-7] {
        assert_eq!(only(&along_y(&moved(by), &first)), [], "{by}: in the first block");
    }
    // A wall on the line between two columns is in the one that has the material.
    assert_eq!(only(&along_y(&block([-5.0, 4.0, 0.0], [15.0, 6.0, 20.0]), &first)), [(4, 20.0), (5, 20.0)], "beside it");
    assert_eq!(only(&along_y(&block([-5.0, -20.0, 0.0], [15.0, 4.0, 25.0]), &first)).len(), 4, "over it");
}

#[test]
fn a_part_under_the_top_of_the_first_block_has_its_own_height() {
    let first = block([-5.0, -20.0, 10.0], [15.0, 20.0, 20.0]);
    let low = block([-5.0, 3.2, 0.0], [15.0, 3.4, 15.0]);
    assert_eq!(only(&along_y(&low, &first)), [(3, 10.0)], "from the underside of the first block down");
    let high = block([-5.0, 3.2, 0.0], [15.0, 3.4, 22.0]);
    assert_eq!(only(&along_y(&high, &first)), [(3, 22.0)]);
}

#[test]
fn a_slope_that_the_two_have_in_common_gives_nothing() {
    let wedge = prism(-5.0, 15.0, &[[-20.0, 0.0], [8.0, 0.0], [-20.0, 28.0]]);
    assert_eq!(only(&along_y(&wedge, &wedge)), []);
    // The same wedge 0.2 further: a skin of 0.2 on the slope, up to the high side of each column.
    let past = prism(-5.0, 15.0, &[[-20.0, 0.0], [8.2, 0.0], [-20.0, 28.2]]);
    let row = along_y(&past, &wedge);
    for (j, top) in row.iter().enumerate().take(8) {
        assert!((top - (8.2 - j as f64)).abs() < 1e-4, "column {j}: {top}");
    }
    assert!((row[8] - 0.2).abs() < 1e-4 && row[9] == AIR, "{row:?}");
}

#[test]
fn a_hollow_that_the_first_block_has_is_read() {
    // A tunnel through the first block, and a declared block with none: the material in it is not in the first one.
    let first: Vec<Triangle> = {
        // Outside, and the tunnel with its facets inward to the tunnel: one shell in the sense of the winding.
        let mut f = block([-5.0, -5.0, 0.0], [15.0, 15.0, 20.0]);
        f.extend(block([-4.0, 3.2, 5.0], [14.0, 3.6, 8.0]).iter().map(|t| Triangle::new(t.a, t.c, t.b)));
        f
    };
    let full = block([-5.0, -5.0, 0.0], [15.0, 15.0, 20.0]);
    assert_eq!(only(&along_y(&full, &first)), [(3, 8.0)]);
    assert_eq!(only(&along_y(&first, &full)), []);
}

/// #9293: a block that is not surely closed is its solid outer box, as in the reading at the centres. The facets of this one end at Z8 in
/// the column that only its last 0.05 mm is in, and its box goes up to Z20.
#[test]
fn a_block_that_is_not_surely_closed_is_its_outer_box() {
    let step = [block([-5.0, -20.0, 0.0], [15.0, 4.05, 8.0]), block([-5.0, -20.0, 8.0], [15.0, 2.0, 20.0])].concat();
    let first = block([-5.0, -20.0, 0.0], [15.0, 4.0, 20.0]);
    let read = |closed: bool, carried: &[Triangle]| {
        let dex = lattice();
        let air = dex.with_tops(&vec![AIR; dex.nx * dex.ny]);
        let gaps = DeclaredGaps::touched(&dex, &step, closed, carried, || Ok(())).expect("readable");
        gaps.map(|g| g.fill(&air, Ok).expect("one grid")).map(|d| (0..dex.ny).map(|j| d.top_at(4 + j * dex.nx)).collect::<Vec<_>>())
    };
    assert_eq!(read(true, &first).map(|r| only(&r)), Some(vec![(4, 8.0)]), "surely closed: its facets");
    assert_eq!(read(false, &first).map(|r| only(&r)), Some(vec![(4, 20.0)]), "not surely closed: its box");
    assert_eq!(read(false, &step), None, "the same mesh");
}

#[test]
fn what_cannot_be_read_is_an_error_and_never_air() {
    let bad = vec![Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0))];
    let good = block([0.0; 3], [5.0; 3]);
    let of = |a: &[Triangle], b: &[Triangle]| DeclaredGaps::touched(&lattice(), a, true, b, || Ok(()));
    assert!(of(&bad, &good).is_err() && of(&good, &bad).is_err());
    assert!(DeclaredGaps::touched(&lattice(), &good, true, &[], || Err("stopped".into())).is_err());
    assert!(of(&[], &good).expect("no stock").is_none());
}

/// Random pairs of a stock and a first block, against the answer that two boxes have in closed form.
#[test]
fn random_blocks_agree_with_the_answer_for_two_boxes() {
    let mut seed = 9331_u64;
    let mut next = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 33) as f64 / f64::from(1_u32 << 31))
    };
    let dex = lattice();
    for round in 0..200 {
        let mut a_block = || {
            let (x, y, z) = (next(-2.0, 9.0), next(-2.0, 9.0), next(0.0, 10.0));
            ([x, y, z], [x + next(0.05, 6.0), y + next(0.05, 6.0), z + next(0.5, 15.0)])
        };
        let (s, f) = (a_block(), a_block());
        let gaps = DeclaredGaps::touched(&dex, &block(s.0, s.1), true, &block(f.0, f.1), || Ok(())).expect("readable");
        let air = dex.with_tops(&vec![AIR; dex.nx * dex.ny]);
        let read = gaps.map_or_else(|| air.clone(), |g| g.fill(&air, Ok).expect("one grid"));
        for k in 0..dex.nx * dex.ny {
            let c = dex.center(k % dex.nx, k / dex.nx);
            // The answer for two boxes: over the parts of the square outside and inside of the first one.
            let (x0, x1) = (s.0[0].max(c.x - 0.5), s.1[0].min(c.x + 0.5));
            let (y0, y1) = (s.0[1].max(c.y - 0.5), s.1[1].min(c.y + 0.5));
            let want = if x0 >= x1 || y0 >= y1 {
                AIR
            } else if x0 < f.0[0] || x1 > f.1[0] || y0 < f.0[1] || y1 > f.1[1] || s.1[2] > f.1[2] || s.1[2] <= f.0[2] {
                s.1[2]
            } else if s.0[2] < f.0[2] {
                f.0[2]
            } else {
                AIR
            };
            let got = read.top_at(k);
            assert!(got == want || (got - want).abs() < 1e-6, "round {round}, column {k}: {got} for {want}, {s:?} {f:?}");
        }
    }
}
