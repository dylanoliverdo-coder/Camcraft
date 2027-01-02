//! Tests of the sure cut (#6224, #6260): every column bounds its whole cell, and a cut flush with a cell edge is kept; our own fixtures.

use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geo2d::Point2;

const CELL: f64 = 0.375;

fn feed(from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind: MoveKind::Feed,
        from: Point3::new(from.0, from.1, from.2),
        to: Point3::new(to.0, to.1, to.2),
        feed: Some(100.0),
        arc: None,
        axis: None,
    }
}

fn block(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Dexel {
    match Dexel::block(x0, y0, x1, y1, z, CELL) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    }
}

fn flat(moves: &[Move], r: f64) -> SimOp<'_> {
    SimOp { moves, radius: r, ball: false, cone: None, corner: None }
}

fn sure(mut dex: Dexel, ops: &[SimOp]) -> Dexel {
    if let Err(e) = simulate_sure(&mut dex, ops) {
        panic!("sure cut: {e:?}");
    }
    dex
}

fn top(d: &Dexel, x: f64, y: f64) -> f64 {
    match d.col(Point2::new(x, y)) {
        Some(k) => d.top_at(k),
        None => panic!("({x}, {y}) is off the grid"),
    }
}

/// Points of cell `(ix, iy)`: a 7 x 7 lattice, its edges and corners in.
fn samples(d: &Dexel, ix: usize, iy: usize) -> Vec<(f64, f64)> {
    let (x0, y0) = (d.x0 + ix as f64 * d.cell, d.y0 + iy as f64 * d.cell);
    (0..7).flat_map(|i| (0..7).map(move |j| (x0 + d.cell * f64::from(i) / 6.0, y0 + d.cell * f64::from(j) / 6.0))).collect()
}

/// #6260 (the first-part example): a 6 mm pass faces the block 0..6 flush
/// to both edges. Each corner of the edge cells is exactly the radius from
/// the pass, so the sure grid lowers each column - an isotropic shrink by
/// half a cell diagonal kept the edge rows at the raw top.
#[test]
fn a_cut_flush_with_the_block_edge_is_sure() {
    let m = [feed((3.0, -10.0, 5.0), (3.0, 16.0, 5.0))];
    let d = sure(block(0.0, 0.0, 6.0, 6.0, 10.0), &[flat(&m, 3.0)]);
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            assert_eq!(d.top_at(ix + iy * d.nx), 5.0, "cell ({ix}, {iy})");
        }
    }
}

/// #6224: a ridge 0.36 wide between two lowered centres stands in the
/// sure grid; the cells whose corners the discs reach are cut.
#[test]
fn a_sub_cell_ridge_stands_and_its_neighbours_are_cut() {
    let m = [feed((-3.18, -10.0, 5.0), (-3.18, 10.0, 5.0)), feed((3.18, -10.0, 5.0), (3.18, 10.0, 5.0))];
    let d = sure(block(-3.0, -3.0, 3.0, 3.0, 10.0), &[flat(&m, 3.0)]);
    assert_eq!(top(&d, -0.1, 0.0), 10.0);
    assert_eq!(top(&d, 0.1, 0.0), 10.0);
    assert_eq!(top(&d, -0.5, 0.0), 5.0);
    assert_eq!(top(&d, 0.5, 0.0), 5.0);
}

/// The height law: on ramps and an arc, each lowered column stands at or
/// over the height the disc leaves at every sampled point of its cell.
#[test]
fn every_lowered_column_bounds_its_whole_cell() {
    let r = 3.0;
    for (a, b) in [((-10.0, 0.3, 0.0), (10.0, 0.3, 20.0)), ((10.0, -10.0, 0.0), (-10.0, 10.0, 15.0)), ((0.2, 0.1, 18.0), (0.2, 0.1, 2.0))] {
        let m = [feed(a, b)];
        let d = sure(block(-4.0, -4.0, 4.0, 4.0, 30.0), &[flat(&m, r)]);
        let (pa, pb) = (m[0].from, m[0].to);
        let mut lowered = 0;
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let z = d.top_at(ix + iy * d.nx);
                if z >= 30.0 {
                    continue;
                }
                lowered += 1;
                for (x, y) in samples(&d, ix, iy) {
                    let Some((t0, t1)) = reach(x - pa.x, y - pa.y, pb.x - pa.x, pb.y - pa.y, r) else {
                        panic!("{a:?}: cell ({ix}, {iy}) is lowered, but ({x}, {y}) is out of the disc's reach");
                    };
                    let cut = (pa.z + (pb.z - pa.z) * t0).min(pa.z + (pb.z - pa.z) * t1);
                    assert!(z >= cut - 1e-9, "{a:?}: cell ({ix}, {iy}) at {z} under the cut {cut} at ({x}, {y})");
                }
            }
        }
        assert!(lowered > 0, "{a:?} lowers nothing");
    }
    // A half circle of radius 5 round the origin, at Z 5: each lowered
    // cell lies whole within the radius of the arc.
    let mut arc = feed((5.0, 0.0, 5.0), (-5.0, 0.0, 5.0));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let d = sure(block(-9.0, -9.0, 9.0, 9.0, 30.0), &[flat(std::slice::from_ref(&arc), r)]);
    let dist = |x: f64, y: f64| if y >= 0.0 { (x.hypot(y) - 5.0).abs() } else { (x - 5.0).hypot(y).min((x + 5.0).hypot(y)) };
    let mut lowered = 0;
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            if d.top_at(ix + iy * d.nx) >= 30.0 {
                continue;
            }
            lowered += 1;
            assert_eq!(d.top_at(ix + iy * d.nx), 5.0);
            for (x, y) in samples(&d, ix, iy) {
                assert!(dist(x, y) <= r + 1e-9, "cell ({ix}, {iy}) lowered, ({x}, {y}) at {} from the arc", dist(x, y));
            }
        }
    }
    assert!(lowered > 100, "the arc lowers {lowered} cells");
    assert_eq!(top(&d, 0.1, 5.1), 5.0, "the arc's own trace is cut");
    assert_eq!(top(&d, 0.1, 0.1), 30.0, "the arc's centre is 5 from it");
}

/// A ball, a bull nose and a cone are each read as a disc at the tip and
/// a disc at the rim, lifted by their profile.
#[test]
fn each_tool_cuts_an_inner_and_a_rim_disc() {
    let m = [feed((0.0, -10.0, 5.0), (0.0, 10.0, 5.0))];
    let b = || block(-6.0, -6.0, 6.0, 6.0, 20.0);
    let ball = sure(b(), &[SimOp { ball: true, ..flat(&m, 3.0) }]);
    let bull = sure(b(), &[SimOp { corner: Some(1.0), ..flat(&m, 3.0) }]);
    let cone = sure(b(), &[SimOp { cone: Some(2.0), ..flat(&m, 3.0) }]);
    for (name, d, inner, x_inner, rim) in [("ball", &ball, 5.6, 1.3, 8.0), ("bull", &bull, 5.0, 1.7, 6.0), ("cone", &cone, 8.0, 1.2, 11.0)] {
        assert!((top(d, x_inner, 0.0) - inner).abs() < 1e-9, "{name} inner disc: {}", top(d, x_inner, 0.0));
        assert!((top(d, 2.5, 0.0) - rim).abs() < 1e-9, "{name} rim disc: {}", top(d, 2.5, 0.0));
        assert_eq!(top(d, 3.1, 0.0), 20.0, "{name}: past the radius");
    }
}

/// A rapid and a vertical-plane arc cut nothing; a posed move and a bad
/// number are refused before any column is lowered.
#[test]
fn rapids_and_vertical_arcs_cut_nothing_and_bad_input_is_refused() {
    let mut rapid = feed((0.0, -10.0, 5.0), (0.0, 10.0, 5.0));
    rapid.kind = MoveKind::Rapid;
    let mut xz = feed((-2.0, 0.0, 5.0), (2.0, 0.0, 5.0));
    xz.arc = Some(ArcMove { center: Point2::new(0.0, 5.0), ccw: true, plane: ArcPlane::Xz });
    let d = sure(block(-6.0, -6.0, 6.0, 6.0, 20.0), &[flat(&[rapid, xz], 3.0)]);
    assert!((0..d.nx * d.ny).all(|k| d.top_at(k) == 20.0));

    let mut posed = feed((0.0, -10.0, 5.0), (0.0, 10.0, 5.0));
    posed.axis = Some([0.0, 1.0, 1.0]);
    let mut d = block(-6.0, -6.0, 6.0, 6.0, 20.0);
    assert!(simulate_sure(&mut d, &[flat(std::slice::from_ref(&posed), 3.0)]).is_err());
    let m = [feed((0.0, -10.0, 5.0), (0.0, 10.0, 5.0))];
    assert!(simulate_sure(&mut d, &[flat(&m, f64::NAN)]).is_err());
    assert!(simulate_sure(&mut d, &[SimOp { cone: Some(f64::INFINITY), ..flat(&m, 3.0) }]).is_err());
    assert!((0..d.nx * d.ny).all(|k| d.top_at(k) == 20.0));
}

#[test]
fn sure_top_requires_full_coverage_and_includes_partial_edge_cells() {
    let mut d = Dexel::block(-5.05, -5.05, 5.05, 5.05, 10.0, 0.5).expect("block");
    assert_eq!(sure_top(&d, None), Some(10.0));
    assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 5.05))), Some(10.0));
    // Bounds extending past the grid must return None (never clamp).
    assert_eq!(sure_top(&d, Some((-6.0, 5.05, -5.05, 5.05))), None);
    assert_eq!(sure_top(&d, Some((-5.05, 6.0, -5.05, 5.05))), None);
    assert_eq!(sure_top(&d, Some((-5.05, 5.05, -6.0, 5.05))), None);
    assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 6.0))), None);
    // Lower all in-box centres while leaving the partial overhang row uncut;
    // sure_top still includes that overlapping edge cell and reports 10.0.
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.y <= 5.05 {
                d.set(ix + iy * d.nx, 8.0);
            }
        }
    }
    assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 5.05))), Some(10.0));
    // Unknown (NaN) or laid cylinder refuses.
    d.set(0, f64::NAN);
    assert_eq!(sure_top(&d, None), None);
    let laid = Dexel::laid_cylinder(10.0, 20.0, true, 0.5).expect("laid");
    assert_eq!(sure_top(&laid, None), None);
}

#[test]
fn sure_box_top_credits_full_tangent_face_and_refuses_slivers_and_border_ridges() {
    let h_pass = |y: f64, z: f64| Move {
        rotary: None,
        kind: MoveKind::Feed,
        from: Point3::new(-16.0, y, z),
        to: Point3::new(16.0, y, z),
        feed: Some(500.0),
        arc: None,
        axis: None,
    };
    let bounds = (-10.0, 10.0, -5.05, 5.05);
    // Two tangent passes of R=3.0 (at y=-2.05 and y=+2.05, overlap 1.9 mm) cover [-5.05, 5.05].
    let full = [h_pass(-2.05, 0.0), h_pass(2.05, 0.0)];
    let full_op = [SimOp { moves: &full, radius: 3.0, ball: false, cone: None, corner: None }];
    assert_eq!(sure_box_top(&full_op, bounds, 1.0), Some(0.0));
    // Partial-edge sliver (0.05 mm short of +5.05) refuses.
    let sliver = [h_pass(-2.05, 0.0), h_pass(2.00, 0.0)];
    let sliver_op = [SimOp { moves: &sliver, radius: 3.0, ball: false, cone: None, corner: None }];
    assert_eq!(sure_box_top(&sliver_op, bounds, 1.0), None);
    // Border-cell inter-lane ridge (0.05 mm gap near +Y edge) refuses.
    let ridge = [h_pass(-2.05, 0.0), h_pass(1.0, 0.0), h_pass(7.05, 0.0)];
    let ridge_op = [SimOp { moves: &ridge, radius: 3.0, ball: false, cone: None, corner: None }];
    assert_eq!(sure_box_top(&ridge_op, bounds, 1.0), None);
    // Clipped row (short of X bounds) refuses.
    let clipped = [
        Move { from: Point3::new(-16.0, -2.05, 0.0), to: Point3::new(9.5, -2.05, 0.0), ..h_pass(-2.05, 0.0) },
        h_pass(2.05, 0.0),
    ];
    let clipped_op = [SimOp { moves: &clipped, radius: 3.0, ball: false, cone: None, corner: None }];
    assert_eq!(sure_box_top(&clipped_op, bounds, 1.0), None);
}

/// #10200: a box clips a column that it cuts into; a box that is inverted or not a number clips nothing.
#[test]
fn a_box_clips_the_columns_of_its_edge_and_a_bad_box_clips_none() {
    let m = [feed((5.0, -10.0, 10.0), (5.0, 20.0, 10.0))];
    let ops = [flat(&m, 5.0)];
    let start = block(-1.0, -1.0, 11.0, 11.0, 30.0);
    let cut = |within: [f64; 4]| {
        let mut d = start.clone();
        if let Err(e) = simulate_sure_within(&mut d, &ops, Some(within)) {
            panic!("sure cut: {e:?}");
        }
        d
    };
    // The column over x 9.875..10.25 is cut only where the box ends at the side of the path.
    assert_eq!(top(&cut([0.0, 0.0, 10.0, 10.0]), 10.0, 5.0), 10.0);
    // One column over all of it: an inverted box would clamp its corners to where the path is.
    let start = match Dexel::block(-1.0, -1.0, 11.0, 11.0, 30.0, 12.0) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for bad in [[10.0, 0.0, 0.0, 10.0], [f64::NAN, 0.0, 10.0, 10.0]] {
        let mut d = start.clone();
        if let Err(e) = simulate_sure_within(&mut d, &ops, Some(bad)) {
            panic!("sure cut: {e:?}");
        }
        assert_eq!(d.top_at(0), 30.0, "{bad:?}");
    }
}
