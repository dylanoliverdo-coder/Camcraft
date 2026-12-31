//! #10002: a short cut that turns far, and a raw stock that is round. Our own synthetic
//! jobs; no vendor material consulted.

use super::{TOP, go, lean, named_by, named_by_law_d, named_in, tool};
use crate::cl::MoveKind;
use crate::verify::probe::Cutter;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Mesh, Point3, Triangle};

/// The depth of the point `p` in a bull nose of radius `r` with the corner `c`, its tip at `t`
/// along `a`: negative outside. It reads no code of the laws.
fn in_bull((r, c): (f64, f64), p: [f64; 3], t: [f64; 3], a: [f64; 3]) -> f64 {
    let d = [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
    let s = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let out = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - s * s).max(0.0).sqrt();
    if s < c && out > r - c { c - (out - r + c).hypot(c - s) } else { (r - out).min(s).min(60.0 - s) }
}

/// The deepest metal (mm) that the rapid at `t` leaning `deg` meets after a cut that turns in
/// place at `c` from `from` to `to` degrees.
fn metal(tool: (f64, f64), t: [f64; 3], deg: f64, c: [f64; 3], (from, to): (f64, f64)) -> f64 {
    let turned: Vec<[f64; 3]> = (0..=140).map(|k| lean(from + (to - from) * f64::from(k) / 140.0)).collect();
    let a = lean(deg);
    let mut deepest = f64::NEG_INFINITY;
    for (ix, iy, iz) in (-14..=14).flat_map(|x| (-60..=60).flat_map(move |y| (0..=80).map(move |z| (x, y, z)))) {
        let p = [f64::from(ix) * 0.5, t[1] + f64::from(iy) * 0.15, TOP - f64::from(iz) * 0.15];
        let here = in_bull(tool, p, t, a).min(TOP - p[2]);
        if here > deepest {
            deepest = deepest.max(turned.iter().map(|&b| -in_bull(tool, p, c, b)).fold(here, f64::min));
        }
    }
    deepest
}

/// A cut that turns far on a short way is read at poses that are near each other for the whole
/// width of the cutter. Read by the height of a thin slice of the tip alone, such a cut was one
/// piece, millimetres larger than the tool, and it hid the metal on the way of the rapid.
#[test]
fn a_short_cut_that_turns_far_hides_no_metal() {
    let t = tool(6.0);
    let bull = Cutter { corner_r: 1.0, ..Cutter::flat(&t) };
    for (turn, tip, deg, cz) in [((-40.0, 40.0), (0.0, -4.0, 48.5), 50.0, 48.0), ((15.0, 85.0), (0.0, 3.0, 45.2), -20.0, 45.0), ((15.0, 85.0), (0.0, -2.0, 48.5), 70.0, 48.0)] {
        let c = (0.0, 0.0, cz);
        let deep = metal((6.0, 1.0), [tip.0, tip.1, tip.2], deg, [c.0, c.1, c.2], turn);
        assert!(deep > 0.4, "the job has metal on the way: {deep:.3} mm");
        let high = (tip.0, tip.1, 200.0);
        let moves = vec![
            go(MoveKind::Feed, c, c, Some(lean(turn.0))),
            go(MoveKind::Feed, c, c, Some(lean(turn.1))),
            go(MoveKind::Rapid, high, high, Some(lean(deg))),
            go(MoveKind::Rapid, high, tip, Some(lean(deg))),
        ];
        assert!(named_by(moves, &t, Some(bull)).contains(&3), "{deep:.3} mm of metal and no finding: turn {turn:?}, tip {tip:?}");
    }
}

/// A bar of radius 50 that lies along X, its axis at Z0.
pub(super) fn bar() -> (Mesh, Region) {
    const N: usize = 256;
    let at = |x: f64, k: usize| {
        let w = std::f64::consts::TAU * (k % N) as f64 / N as f64;
        Point3::new(x, 50.0 * w.cos(), 50.0 * w.sin())
    };
    let mid = |x: f64| Point3::new(x, 0.0, 0.0);
    let facets: Vec<Triangle> = (0..N)
        .flat_map(|k| {
            let (a, b, c, d) = (at(-40.0, k), at(-40.0, k + 1), at(40.0, k), at(40.0, k + 1));
            [Triangle::new(a, d, c), Triangle::new(a, b, d), Triangle::new(mid(40.0), c, d), Triangle::new(mid(-40.0), b, a)]
        })
        .collect();
    let ring = [(-40.0, -50.0), (40.0, -50.0), (40.0, 50.0), (-40.0, 50.0)].map(|(x, y)| Point2::new(x, y));
    (Mesh { facets: facets.into(), ..Mesh::new() }, Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region"))
}

/// An upright rapid close over the side of a lying bar is clear, and one in the metal over the
/// leaning cut is named. The heights of a sloping raw stock are the highest of each cell, and
/// round a corner of the lattice the highest of four: so the air over the slope reads as metal
/// there. Law (d) reads that slope exactly, and this law leaves it to that one.
#[test]
fn a_rapid_close_over_the_side_of_a_lying_bar_is_clear_and_one_over_the_cut_is_named() {
    let t = tool(3.0);
    let up = Some([0.0, 0.0, 1.0]);
    let over = |y: f64, gap: f64| {
        // The side of the cutter that is nearest to the middle of the bar is the first to touch.
        let z = (50.0f64.powi(2) - (y - 3.0).powi(2)).sqrt() + gap;
        vec![
            go(MoveKind::Feed, (-20.0, -30.0, 45.0), (20.0, -30.0, 45.0), Some(lean(20.0))),
            go(MoveKind::Rapid, (20.0, -30.0, 200.0), (30.0, y, 200.0), up),
            go(MoveKind::Rapid, (30.0, y, z), (-30.0, y, z), up),
        ]
    };
    // Down the slope: the line of the rapid touches the bar at one place alone.
    let along = |e: f64, gap: f64| {
        let h = |y: f64| (50.0f64.powi(2) - y * y).sqrt();
        let z = |y: f64| h(e) - e / h(e) * (y - e) + gap;
        vec![
            go(MoveKind::Feed, (-20.0, -30.0, 45.0), (20.0, -30.0, 45.0), Some(lean(20.0))),
            go(MoveKind::Rapid, (20.0, -30.0, 200.0), (0.0, e - 7.0, 200.0), up),
            go(MoveKind::Rapid, (0.0, e - 7.0, 200.0), (0.0, e - 7.0, z(e - 10.0)), up),
            go(MoveKind::Rapid, (0.0, e - 7.0, z(e - 10.0)), (0.0, e + 13.0, z(e + 10.0)), up),
        ]
    };
    for e in [15.0, 25.0, 33.0] {
        let named = |gap: f64| named_in(along(e, gap), &t, Some(Cutter::flat(&t)), bar());
        assert_eq!(named(0.05), Vec::<usize>::new(), "down the slope, clear by 0.05 mm at Y{e}");
    }
    for y in [10.0, 25.0, 35.0, 42.0] {
        let named = |gap: f64| named_in(over(y, gap), &t, Some(Cutter::flat(&t)), bar());
        assert_eq!(named(0.05), Vec::<usize>::new(), "clear by 0.05 mm at Y{y}");
    }
    // The top of the bar is at Z 40 there, and the flutes of a cut at Z 20 lean away under it.
    let over = |z: f64| {
        vec![
            go(MoveKind::Feed, (-20.0, -30.0, 20.0), (20.0, -30.0, 20.0), Some(lean(60.0))),
            go(MoveKind::Rapid, (20.0, -30.0, 200.0), (30.0, -30.0, 200.0), up),
            go(MoveKind::Rapid, (50.0, -30.0, z), (-10.0, -30.0, z), up),
        ]
    };
    let named = |z: f64| named_in(over(z), &t, Some(Cutter::flat(&t)), bar());
    assert_eq!(named(35.0), vec![2], "in the metal over the cut");
    assert_eq!(named(43.0), Vec::<usize>::new(), "over the bar");
}

/// An upright rapid in the slot of two cuts that lean 5 degrees to each side, moved to its side by
/// less than a cell of the lattice. No upright disc hides that metal, so law (d) has it.
#[test]
fn a_rapid_that_scrapes_the_side_of_a_slot_is_named() {
    let t = tool(3.0);
    let up = Some([0.0, 0.0, 1.0]);
    let named = |y: f64| {
        let over = |axis: Option<[f64; 3]>| go(MoveKind::Rapid, (0.0, 0.0, 200.0), (0.0, 0.0, 200.0), axis);
        let slot = |deg: f64| go(MoveKind::Feed, (-20.0, 0.0, 47.0), (20.0, 0.0, 47.0), Some(lean(deg)));
        let moves = vec![over(Some(lean(5.0))), slot(5.0), over(Some(lean(-5.0))), slot(-5.0), over(up), go(MoveKind::Rapid, (15.0, y, 47.6), (-15.0, y, 47.6), up)];
        let mut all = named_by(moves.clone(), &t, Some(Cutter::flat(&t)));
        all.extend(named_by_law_d(moves, &t, Some(Cutter::flat(&t))));
        all
    };
    assert_eq!(named(0.0), Vec::<usize>::new(), "in the slot");
    for side in [-0.3, 0.3] {
        assert_eq!(named(side), vec![5], "{side} mm in the wall");
    }
}
