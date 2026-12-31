//! Tests of `prior_traverse` (#2121, #5766, #5873, #6224): lateral rapid convictions re-read against the prior grid; our own fixtures.

use super::*;
use crate::cl::Move;
use crate::geometry::{Point3, cube};
use crate::stock_sim::{simulate, simulate_sure, Dexel, SimOp};

/// One lateral rapid from x = `x0` to x = `x1` on y = 0 at height `z`.
fn traverse(x0: f64, x1: f64, z: f64) -> Toolpath {
    Toolpath::new(vec![Move {
        rotary: None,
        kind: MoveKind::Rapid,
        from: Point3::new(x0, 0.0, z),
        to: Point3::new(x1, 0.0, z),
        feed: None,
        arc: None,
        axis: None,
    }])
}

/// A 40 x 40 block, top Z 10, faced down to Z `faced` where x < `upto`.
fn faced(faced: f64, upto: f64) -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 10.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x < upto
                && let Some(k) = d.col(c)
            {
                d.lower(k, faced);
            }
        }
    }
    d
}

fn cx(part: &[Triangle], clearance_z: f64) -> Traverse<'_> {
    Traverse { part, tool_r: 3.0, clearance_z, z_tol: 1e-3, excess: 0.0, under_plane: false, bands: &[] }
}

fn judged(path: &Toolpath, dex: &Dexel, cx: &Traverse<'_>) -> Vec<Warning> {
    let mut w = vec![Warning::RapidInStock { at: 0 }];
    acquit_traverses_by_prior(path, Mode::Area, &Columns::of_grid(dex), cx, &mut w);
    w
}

#[test]
fn a_traverse_over_stock_the_program_ahead_faced_is_acquitted() {
    // Clearance Z 8 under the raw top Z 10, the whole block faced to Z 5.
    let w = judged(&traverse(-30.0, 30.0, 8.0), &faced(5.0, 100.0), &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_traverse_through_raw_stock_stands() {
    let w = judged(&traverse(-30.0, 30.0, 8.0), &faced(10.0, 100.0), &cx(&[], 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
}

#[test]
fn a_traverse_whose_rim_meets_the_unfaced_part_of_the_block_stands() {
    // Faced only where x < 0: the rapid ends at x = -2.9, its 3 mm
    // rim 0.1 mm over the raw columns.
    let w = judged(&traverse(-30.0, -2.9, 8.0), &faced(5.0, 0.0), &cx(&[], 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
    // Pulled back clear of the raw columns, it is air.
    let w = judged(&traverse(-30.0, -4.0, 8.0), &faced(5.0, 0.0), &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_rapid_under_the_clearance_plane_is_never_re_read() {
    // The same faced block, but the rapid rides Z 8 under a
    // clearance plane of Z 9: the pre-#2121 conviction, kept whole.
    let w = judged(&traverse(-30.0, 30.0, 8.0), &faced(5.0, 100.0), &cx(&[], 9.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
}

#[test]
fn under_the_plane_a_rapid_is_re_read_only_when_asked() {
    // #5766: the same rapid at Z 8 under a plane of Z 9.
    let (dex, path) = (faced(5.0, 100.0), traverse(-30.0, 30.0, 8.0));
    let ask = Traverse { under_plane: true, ..cx(&[], 9.0) };
    assert!(judged(&path, &dex, &ask).is_empty());
    // Raw stock under it, a faced strip that does not cover its rim,
    // and a part standing over it still hold it.
    assert_eq!(judged(&path, &faced(10.0, 100.0), &ask).len(), 1);
    assert_eq!(judged(&traverse(-30.0, -2.9, 8.0), &faced(5.0, 0.0), &ask).len(), 1);
    let part = cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 9.0)).facets;
    assert_eq!(judged(&path, &dex, &Traverse { part: &part, ..ask }).len(), 1);
    // A rapid under the faced top (Z 4 under Z 5) is in stock.
    assert_eq!(judged(&traverse(-30.0, 30.0, 4.0), &dex, &ask).len(), 1);
}

#[test]
fn a_traverse_off_the_grid_is_outside_the_stock() {
    let mut p = traverse(-30.0, 30.0, 8.0);
    if let Some(m) = p.moves.get_mut(0) {
        m.from.y = 40.0;
        m.to.y = 40.0;
    }
    let w = judged(&p, &faced(10.0, 100.0), &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_part_standing_out_of_the_faced_stock_keeps_the_conviction() {
    // The grid says Z 5 everywhere; the part's cube stands to Z 9
    // across the trace - the grid's silence is not air.
    let part = cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 9.0)).facets;
    let w = judged(&traverse(-30.0, 30.0, 8.0), &faced(5.0, 100.0), &cx(&part, 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
    // A part under the tip does not hold it.
    let low = cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 5.0)).facets;
    let w = judged(&traverse(-30.0, 30.0, 8.0), &faced(5.0, 100.0), &cx(&low, 8.0));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn off_grid_part_keeps_conviction_in_every_prior_traverse_mode() {
    // #2153: the grid spans -20..20 in X and Y; the part stands wholly
    // off it, at Y 38..42 up to Z 9, and the rapid rides over it at
    // Y 40, Z 8 on the clearance plane. The capsule's lattice box
    // clamps to no column (off the grid is air for the columns), so
    // only the part's own facets can hold the conviction - in every
    // mode the re-read judges.
    let part = cube(Point3::new(-2.0, 38.0, 0.0), Point3::new(2.0, 42.0, 9.0)).facets;
    let mut path = traverse(-30.0, 30.0, 8.0);
    if let Some(m) = path.moves.get_mut(0) {
        m.from.y = 40.0;
        m.to.y = 40.0;
    }
    let dex = faced(10.0, 100.0);
    let modes =
        [Mode::Area, Mode::Boundary, Mode::Engrave, Mode::Mark, Mode::Carve, Mode::Cone, Mode::Envelope, Mode::Undercut];
    for mode in modes {
        let mut w = vec![Warning::RapidInStock { at: 0 }];
        acquit_traverses_by_prior(&path, mode, &Columns::of_grid(&dex), &cx(&part, 8.0), &mut w);
        assert_eq!(w, vec![Warning::RapidInStock { at: 0 }], "{mode:?}: the off-grid part is not air");
        // Control: the same rapid over no part is air off the grid.
        let mut w = vec![Warning::RapidInStock { at: 0 }];
        acquit_traverses_by_prior(&path, mode, &Columns::of_grid(&dex), &cx(&[], 8.0), &mut w);
        assert!(w.is_empty(), "{mode:?}: {w:?}");
    }
}

#[test]
fn unknown_numbers_posed_rapids_and_other_modes_keep_the_conviction() {
    let dex = faced(5.0, 100.0);
    let path = traverse(-30.0, 30.0, 8.0);
    let w = judged(&path, &dex, &Traverse { z_tol: f64::NAN, ..cx(&[], 8.0) });
    assert_eq!(w.len(), 1);
    let w = judged(&path, &dex, &Traverse { tool_r: f64::INFINITY, ..cx(&[], 8.0) });
    assert_eq!(w.len(), 1);
    let mut posed = path.clone();
    if let Some(m) = posed.moves.get_mut(0) {
        m.axis = Some([0.5, 0.0, 0.866]);
    }
    assert_eq!(judged(&posed, &dex, &cx(&[], 8.0)).len(), 1);
    for mode in [Mode::Radial, Mode::Revolve, Mode::Rotary] {
        let mut w = vec![Warning::RapidInStock { at: 0 }];
        acquit_traverses_by_prior(&path, mode, &Columns::of_grid(&dex), &cx(&[], 8.0), &mut w);
        assert_eq!(w.len(), 1, "{mode:?}");
    }
}

/// #5873: `cut_chord` lowers a cell when the disc covers its centre.
/// The face edge sits 0.02 past the centre at x = -0.5, so that cell
/// reads as cut while stock still stands toward x = 0. The rapid rim
/// enters that stock. A pad of half a cell diagonal does not reach the
/// next centre. A pad of one cell diagonal does.
#[test]
fn a_rapid_rim_into_a_centre_cut_cell_stands() {
    let dex = faced_edge();
    // Rim at x = -0.30, 0.18 into the standing part of the cut cell.
    let w = judged(&traverse(-10.0, -3.30, 8.0), &dex, &cx(&[], 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
    // Path ends 5.10 from the next uncut centre, past one cell diagonal.
    let w = judged(&traverse(-10.0, -4.58, 8.0), &dex, &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

/// #5873: on y = 0 the nearest uncut centres sit half a cell off the
/// row, so one cell of pad still acquits a rim 0.01 into the standing
/// face. One cell diagonal reaches them.
#[test]
fn a_rapid_rim_between_cell_rows_stands() {
    let dex = faced_edge();
    let w = judged(&traverse(-10.0, -3.47, 8.0), &dex, &cx(&[], 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
}

/// #5873: a 90-degree outside corner of uncut stock. The nearest
/// uncut centre is one cell diagonal from the corner, so a one-cell
/// pad acquits a rim that has entered the boss.
#[test]
fn a_rapid_rim_into_an_outside_corner_stands() {
    let mut dex = faced_edge();
    dex.cut_chord(
        Point3::new(-2.0, -10.0, 5.0),
        Point3::new(2.0, -10.0, 5.0),
        9.52,
    );
    let mut into = traverse(-10.0, -2.35, 8.0);
    if let Some(m) = into.moves.get_mut(0) {
        m.from.y = -10.0;
        m.to.y = -2.35;
    }
    let w = judged(&into, &dex, &cx(&[], 8.0));
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
    let mut clear = traverse(-10.0, -3.20, 8.0);
    if let Some(m) = clear.moves.get_mut(0) {
        m.from.y = -10.0;
        m.to.y = -3.20;
    }
    let w = judged(&clear, &dex, &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

/// Face at x = -0.48. Centres at x = -0.5 are cut; centres at x = 0.5 stay.
fn faced_edge() -> Dexel {
    let mut dex = match Dexel::block(-2.0, -2.0, 2.0, 2.0, 10.0, 1.0) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    dex.cut_chord(
        Point3::new(-10.0, -2.0, 5.0),
        Point3::new(-10.0, 2.0, 5.0),
        9.52,
    );
    dex
}

/// One lateral rapid from (`x0`, `y0`) to (`x1`, `y1`) at height `z`.
fn rapid(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Toolpath {
    let mut p = traverse(x0, x1, z);
    if let Some(m) = p.moves.get_mut(0) {
        m.from.y = y0;
        m.to.y = y1;
    }
    p
}

/// One feed at Z 5 from plan point `a` to `b`.
fn feed(a: (f64, f64), b: (f64, f64)) -> Move {
    Move {
        rotary: None,
        kind: MoveKind::Feed,
        from: Point3::new(a.0, a.1, 5.0),
        to: Point3::new(b.0, b.1, 5.0),
        feed: Some(500.0),
        arc: None,
        axis: None,
    }
}

/// The block -3..3 (top Z 10, cell 0.375, a lattice line on x = 0 and
/// y = 0) cut along `moves` by a 3 mm flat end: the centre grid, and the
/// sure grid that Verify's traverse law reads (#6224).
fn centre_and_sure(moves: &[Move]) -> (Dexel, Dexel) {
    let block = match Dexel::block(-3.0, -3.0, 3.0, 3.0, 10.0, 0.375) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    let op = SimOp { moves, radius: 3.0, ball: false, cone: None, corner: None };
    let (mut centre, mut kept) = (block.clone(), block);
    if let Err(e) = simulate(&mut centre, &[op]).and_then(|()| simulate_sure(&mut kept, &[op])) {
        panic!("simulate: {e:?}");
    }
    (centre, kept)
}

/// #6224 (named in #5873): a ridge 0.36 wide and 5 tall at a cell of
/// 0.375. The ridge x = -0.18..0.18 stands between the centres at
/// x = -0.1875 and 0.1875. A 3 mm flat end faces each side to Z 5 up to
/// the ridge, and its disc covers both flanking centres: every centre of
/// the grid reads Z 5. A rapid at Z 7 crosses the ridge 3 mm under its
/// top. Read on the sure grid, it keeps its conviction.
#[test]
fn a_rapid_through_a_sub_cell_ridge_stands() {
    let (centre, sure) = centre_and_sure(&[feed((-3.18, -10.0), (-3.18, 10.0)), feed((3.18, -10.0), (3.18, 10.0))]);
    let through = traverse(-10.0, 10.0, 7.0);
    // The gap: the centre grid alone reads the ridge as air.
    assert!(judged(&through, &centre, &cx(&[], 7.0)).is_empty(), "the centre grid hides the ridge");
    assert_eq!(judged(&through, &sure, &cx(&[], 7.0)), vec![Warning::RapidInStock { at: 0 }]);
    // Beside the ridge, past the tool radius plus one cell diagonal of
    // the cells that the sure cut keeps, the faced floor is air.
    let w = judged(&rapid(-3.8, -10.0, -3.8, 10.0, 7.0), &sure, &cx(&[], 7.0));
    assert!(w.is_empty(), "{w:?}");
}

/// #6224: control. A floor faced whole leaves no ridge, so the same
/// rapid over its sure grid is acquitted.
#[test]
fn a_rapid_over_a_floor_faced_whole_is_acquitted_on_the_sure_grid() {
    let passes: Vec<Move> = [-3.0, -1.0, 1.0, 3.0].iter().map(|&x| feed((x, -10.0), (x, 10.0))).collect();
    let (_, sure) = centre_and_sure(&passes);
    let w = judged(&traverse(-10.0, 10.0, 7.0), &sure, &cx(&[], 7.0));
    assert!(w.is_empty(), "{w:?}");
}

/// #6224 (second review of #5893): a 90-degree outside corner of uncut
/// stock turned 45 degrees to the grid, its tip 0.004 over the lattice
/// point (0, 0), so the centres on the diagonals read as cut. The boss is
/// the wedge y > |x| + 0.004; a 3 mm flat end faces each side to Z 5. A
/// rapid on x = 0 from below at Z 8 stops with its rim 0.05 and 0.02
/// cell inside the boss. Read on the sure grid, each one keeps its
/// conviction; a rapid that stops 2 mm short of the tip is air.
#[test]
fn a_rapid_rim_into_a_turned_corner_stands() {
    let s = 3.0 * std::f64::consts::FRAC_1_SQRT_2 - 0.002;
    let (centre, sure) = centre_and_sure(&[
        feed((-10.0 + s, -10.0 - s), (10.0 + s, 10.0 - s)),
        feed((10.0 - s, -10.0 - s), (-10.0 - s, 10.0 - s)),
    ]);
    let (cell, tip) = (0.375, 0.004);
    for inside in [0.05, 0.02] {
        let into = rapid(0.0, -10.0, 0.0, tip + inside * cell - 3.0, 8.0);
        assert!(judged(&into, &centre, &cx(&[], 8.0)).is_empty(), "the centre grid hides the tip at {inside}");
        let w = judged(&into, &sure, &cx(&[], 8.0));
        assert_eq!(w, vec![Warning::RapidInStock { at: 0 }], "rim {inside} cell inside");
    }
    let short = rapid(0.0, -10.0, 0.0, -0.2 * cell - 3.0 - 2.0, 8.0);
    let w = judged(&short, &sure, &cx(&[], 8.0));
    assert!(w.is_empty(), "{w:?}");
}

/// #5837 (review 6289838464): the capsule top reads every column under
/// the swept footprint - one standing column anywhere along a long
/// segment is its top - and is the bound the traverse law judges on.
#[test]
fn the_capsule_top_reads_one_standing_column_anywhere_on_the_segment() {
    let (a, b) = (Point2::new(-19.0, 0.0), Point2::new(19.0, 0.0));
    for x in [-7.375, 0.125, 3.125, 11.625] {
        let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 9.0, 0.25) {
            Ok(d) => d,
            Err(e) => panic!("block: {e:?}"),
        };
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                if ((c.x - x).abs() > 0.1 || (c.y - 0.125).abs() > 0.1)
                    && let Some(k) = d.col(c)
                {
                    d.lower(k, 2.0);
                }
            }
        }
        let cols = Columns::of_grid(&d);
        assert_eq!(prior_capsule_top(&cols, (a, b), 1.0), Some(9.0), "column at {x}");
        assert!(!prior_clear(&cols, (a, b), 1.0, 8.5, 1e-3));
        assert!(prior_clear(&cols, (a, b), 1.0, 9.0, 1e-3));
    }
    let air = faced(2.0, 30.0);
    let off = (Point2::new(40.0, 40.0), Point2::new(50.0, 40.0));
    assert_eq!(prior_capsule_top(&Columns::of_grid(&air), off, 1.0), Some(f64::NEG_INFINITY));
    assert_eq!(prior_capsule_top(&Columns::of_grid(&air), (a, Point2::new(f64::NAN, 0.0)), 1.0), None);
}
