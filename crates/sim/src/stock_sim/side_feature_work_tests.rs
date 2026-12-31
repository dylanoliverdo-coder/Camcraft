//! Pins of #10188: how much the search for thin metal and the box in Z read, as a count of
//! questions and not of seconds, and that no cut that they leave out changes an answer.
//! Provenance: our own synthetic fixtures; the heights are plane geometry.

use super::*;

fn arc(from: [f64; 3], to: [f64; 3], (x, y): (f64, f64)) -> Move {
    let arc = crate::cl::ArcMove { center: crate::geo2d::Point2::new(x, y), ccw: true, plane: crate::cl::ArcPlane::Xy };
    Move { arc: Some(arc), ..feed(from, to) }
}

/// The job of #10188: a Face, rows above a recess, `n` round passes of an adaptive in it and a
/// finish of its walls. Then the part is turned by 180 degrees over X.
fn round_recess(n: u32) -> Body {
    let mut stock = block(16.0);
    let rows = |z: f64, far: f64| -> Vec<Move> { (0..8).map(|i| far * (f64::from(i) / 3.5 - 1.0)).map(|y| feed([-far, y, z], [far, y, z])).collect() };
    cut(&mut stock, &rows(18.0, 17.0), 3.0, FLAT);
    cut(&mut stock, &rows(14.0, 7.0), 3.0, FLAT);
    let passes = (0..n).map(|i| {
        let at = f64::from(i) / f64::from(n);
        let (x, rad) = (-5.0 + 11.0 * at, 7.0 + 9.0 * at);
        let (u, v) = (x - rad * (1.0 - 0.45_f64.cos()), rad * 0.45_f64.sin());
        arc([u, -v, 8.0], [u, v, 8.0], (x - rad, 0.0))
    });
    cut(&mut stock, &passes.collect::<Vec<Move>>(), 3.0, FLAT);
    let round = [[-7.0, -7.0], [7.0, -7.0], [7.0, 7.0], [-7.0, 7.0], [-7.0, -7.0]];
    cut(&mut stock, &round.windows(2).map(|w| feed([w[0][0], w[0][1], 8.0], [w[1][0], w[1][1], 8.0])).collect::<Vec<Move>>(), 3.0, FLAT);
    body(stock.carry_through(&turn(0, 180.0)).expect("carry"))
}

/// The lines of the search, and how many floors it reads for them.
fn lines_and_floors(h: &History, all: bool) -> (Vec<Feature>, usize) {
    ASK_ALL.with(|a| a.set(all));
    let start = FLOORS.with(std::cell::Cell::get);
    let lines = features(h, CELL, PAIRS);
    ASK_ALL.with(|a| a.set(false));
    (lines, FLOORS.with(std::cell::Cell::get) - start)
}

/// #10188: the search took 130 s for a recess of 12 000 round passes, because each crossing
/// asked nearly all cuts at 64 places. This counts the questions and not the seconds.
#[test]
fn the_work_of_the_search_grows_with_the_passes_and_not_with_their_square() {
    let floors = |n| lines_and_floors(round_recess(n).dex.history.as_ref().expect("record"), false).1;
    let (one, two, four) = (floors(150), floors(300), floors(600));
    println!("{one} {two} {four} floors");
    assert!(four < 600_000, "600 passes: {four} floors");
    assert!(two < 5 * one / 2 && four < 5 * two / 2, "150, 300 and 600 passes: {one}, {two} and {four} floors");
}

/// A cut that the search leaves out cannot change a line: the same lines, in the same order,
/// with the same heights, as from a search that asks all cuts.
#[test]
fn the_cuts_that_the_search_leaves_out_change_no_line() {
    let same = |what: &str, stock: Body| {
        let h = stock.dex.history.as_ref().expect("record");
        let (few, all) = (lines_and_floors(h, false).0, lines_and_floors(h, true).0);
        assert_eq!(format!("{few:?}"), format!("{all:?}"), "{what}");
        few.len()
    };
    assert!(same("the recess", round_recess(60)) > 0);
    let mut lines = 0;
    // Two slots cross at (0, 0), and a third cut ends close to there: on it, on the two rings
    // where the search looks (0.005 and 0.02 mm), and beside them.
    for (k, off) in [-0.03, -0.0201, -0.02, -0.0199, -0.012, -0.0051, -0.005, -0.002, 0.0, 0.002, 0.005, 0.0051, 0.012, 0.0199, 0.02, 0.0201, 0.03].into_iter().enumerate() {
        for turned in [0.0, 0.4, 0.785] {
            for (tip, slope) in [(FLAT, 0.0), (BALL, 0.0), ((false, Some(1.0), None), 0.0), ((false, None, Some(1.0)), 0.0), (FLAT, 0.4), (FLAT, -0.4)] {
                let mut stock = block(8.0);
                cut(&mut stock, &[feed([-3.0, -20.0, 10.0], [-3.0, 20.0, 10.0]), feed([-20.0, -3.0, 10.0], [20.0, -3.0, 10.0])], 3.0, FLAT);
                // It goes past the metal corner at +X +Y, from the side of the corner.
                let (s, c) = f64::sin_cos(turned);
                let at = |along: f64, z: f64| [(4.0 + off) * c - along * s, (4.0 + off) * s + along * c, z];
                // A sloped floor is under the edges of the slots (Z10) at the crossing, and over
                // them 0.02 mm beside it.
                let z = if slope == 0.0 { 9.0 } else { 9.998 };
                cut(&mut stock, &[feed(at(-20.0, z - 20.0 * slope), at(20.0, z + 20.0 * slope))], 4.0, tip);
                let round = arc([4.0 + off, 6.0, 9.5], [6.0, 4.0 + off, 9.5], (4.0 + off, 4.0 + off));
                if k % 2 == 0 {
                    cut(&mut stock, &[round], 2.0, FLAT);
                }
                lines += same(&format!("a cut {off} mm off at {turned}, {tip:?}, slope {slope}"), body(stock));
            }
        }
    }
    assert!(lines > 100, "{lines} lines");
}

/// A side that no cut touched is at the rim of the blank. It needs no search for thin metal.
#[test]
fn an_uncut_side_needs_no_search_for_thin_metal() {
    let made = round_recess(60);
    let start = FLOORS.with(std::cell::Cell::get);
    let (lo, hi) = made.side_reach().expect("a side");
    assert_eq!([lo.x, lo.y, hi.x, hi.y], [-16.0, -16.0, 16.0, 16.0]);
    assert_eq!(FLOORS.with(std::cell::Cell::get), start, "the search for thin metal ran");
}

/// The box in Z took 8 s for each regenerate and each Verify: each cell of the stock read the
/// limit of nearly all cuts, also after the first cut that gives the answer.
#[test]
fn the_box_in_z_stops_at_the_cut_that_gives_the_answer() {
    let limits = |n| {
        let made = round_recess(n);
        let read = || crate::stock_sim::carry_bounds_z::LIMITS.with(std::cell::Cell::get);
        let start = read();
        let (lo, hi) = made.holding_bounds().expect("metal");
        assert_eq!((lo.z, hi.z), (-18.0, 0.0), "the Face is at Z18, and the turned bottom at Z0");
        read() - start
    };
    let (one, four) = (limits(150), limits(600));
    println!("{one} {four} limits");
    assert!(one < 100_000 && four < 5 * one, "150 and 600 passes: {one} and {four} limits");
}
