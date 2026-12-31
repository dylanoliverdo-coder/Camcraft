//! #6265: the open tube of `ruling.rs` POSTS under the swept flank guard
//! of #6232 and the rapid guard of #6264, with no guard weakened. Before
//! #6265 swarf refused it by name: its link retracts and re-entries ran
//! along the contact normal through the wall across the bore, its rapids
//! past the tube ends stood the column in the part, and a few cuts near
//! the rims turned their pose a few degrees and stood the flank microns
//! past the tolerance between their ends. Now the links leave and come
//! back along the tool's own axis (`stamp_slide`) and such a cut gets a
//! proved station (`stamp_split`).
//!
//! The posted path is read here by an independent reader, against the
//! tube's exact distance: the column of each leaning cut at 17 points of
//! the move (tip on its line, axis on the great circle of its two poses),
//! and the column of each leaning held-pose rapid on its straight line and
//! on the six dogleg orders. A pose turn on a rapid stands the tool's
//! whole reach off the tube.
//!
//! Provenance: our own fixtures (the tube of `ruling.rs`) and design
//! notes. No vendor material consulted.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (swarf, stamp_slide, stamp_split, stamp_between, stamp_rapid).
//! Lane shape (M4.4): seconds.

use camcraft_motion::cl::{is_vertical, MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::multiaxis::{swarf5d, swarf5d_advanced};

use super::ruling::{control, finish, tube_about, STACK};
use super::swarf_rapids::{column_low, tips, tube_gap};

const R: f64 = 3.0;
const TOL: f64 = 0.05;
const RADIUS: f64 = 12.0;
const HALF: f64 = 30.0;
/// The 32-gon's faces stand inside the circle by at most 0.058 mm.
const CHORD: f64 = 0.06;
/// The reach of `STACK`.
const REACH: f64 = 67.0;

fn slerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let th = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos();
    if th < 1e-9 {
        return a;
    }
    let (w0, w1) = (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin());
    [w0 * a[0] + w1 * b[0], w0 * a[1] + w1 * b[1], w0 * a[2] + w1 * b[2]]
}

/// The least gap of the flute's column of a leaning cut, 17 points along it.
fn cut_low(from: Point3, a0: [f64; 3], to: Point3, a1: [f64; 3]) -> f64 {
    let mut low = f64::INFINITY;
    for k in 0..=16 {
        let t = k as f64 / 16.0;
        let tip = Point3::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t, from.z + (to.z - from.z) * t);
        low = low.min(column_low(&[tip], slerp(a0, a1, t)));
    }
    low
}

/// Every leaning move of `path` read against the tube (module doc).
fn read(path: &Toolpath, what: &str) {
    let floor = R - TOL;
    let mut held = [0.0, 0.0, 1.0];
    let mut leaned = 0usize;
    for (i, m) in path.moves.iter().enumerate() {
        let (a0, a1) = (held, m.axis.unwrap_or(held));
        held = a1;
        if is_vertical(&a0) && is_vertical(&a1) {
            continue;
        }
        leaned += 1;
        assert!(m.arc.is_none(), "{what}: move {i} is a leaning arc");
        if m.kind != MoveKind::Rapid {
            let low = cut_low(m.from, a0, m.to, a1);
            assert!(low >= floor - CHORD, "{what}: cut {i} ({:?}) stands {:.4} in", m.kind, floor - low);
        } else if a0 == a1 {
            let low = column_low(&tips(m.from, m.to), a0);
            assert!(low >= floor - CHORD, "{what}: rapid {i} stands {:.4} in", floor - low);
        } else {
            let low = tips(m.from, m.to).into_iter().map(tube_gap).fold(f64::INFINITY, f64::min);
            assert!(low >= REACH - TOL - CHORD, "{what}: turn {i} stands {low:.3} off the tube, within the reach");
        }
    }
    assert!(leaned > 100, "{what}: only {leaned} leaning moves");
}

#[test]
fn the_open_tube_posts_under_the_swept_flank_guard() {
    let tube = tube_about(32, 8, RADIUS, HALF);
    let p = finish(11.0, -11.0);
    for (lead, lag, clamp) in [(15.0, 0.0, None), (15.0, 10.0, Some(45.0)), (0.0, 0.0, None)] {
        let what = format!("lead {lead} lag {lag} clamp {clamp:?}");
        let path = match swarf5d(&tube, &p, &control(lead, lag, clamp), &STACK) {
            Ok(path) => path,
            Err(e) => panic!("{what}: the open tube is refused: {e:?}"),
        };
        assert!(path.notes.iter().any(|n| n.contains("along the tool's own axis")), "{what}: no axial link said");
        assert!(path.notes.iter().any(|n| n.contains("given a station")), "{what}: no station split said");
        read(&path, &what);
    }
}

#[test]
fn the_open_tube_posts_on_the_coarse_first_ladder() {
    let tube = tube_about(32, 8, RADIUS, HALF);
    let p = finish(11.0, -11.0);
    for passes in [1u32, 2] {
        match swarf5d_advanced(&tube, &p, &control(0.0, 0.0, None), &STACK, passes) {
            Ok(path) => read(&path, &format!("{passes} pass(es)")),
            Err(e) => panic!("{passes} pass(es): the open tube is refused: {e:?}"),
        }
    }
}
