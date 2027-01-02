//! #8881, the bounds of what is read: the clear bow and the allowance in
//! plain numbers, the widest chord, and readings that are not a number.
//! A module of `ring_arc_hold`'s tests, on their level.
//! Provenance: our own fixtures; no vendor material consulted.

use super::super::{beside_edge, bow as bow_off};
use super::{area, bow, finish, footprint, post, pt, put_back, rect};
use crate::geo2d::Region;
use crate::machining2d::Seg;

/// An arc is read by its bow off its own chords, a vertex off the circle
/// counted, and one that bows no more than the clear 0.004 mm is not: its
/// chords stand at most 0.005 mm past the surface, so it is inside the
/// verifier's 0.01 mm. Said here on a pass planted 0.0125 too near.
#[test]
fn an_arc_that_hugs_its_chords_is_not_read() {
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.0125);
    assert!((bow_off(pass[0], &pass[2..], c) - 0.0125).abs() < 1e-9);
    for off in [0.003, -0.003] {
        let run = [0.0, 0.01, 0.02].map(|t: f64| (t, if t == 0.01 { 1.0 + off } else { 1.0 })).map(|(t, r)| pt(r * t.cos(), r * t.sin()));
        assert!((bow_off(run[0], &run[1..], pt(0.0, 0.0)) - 0.003).abs() < 1e-6, "a vertex {off} off the circle");
    }
    let (part, foot) = (post(), footprint());
    for (sag, held) in [(0.0039, 0), (0.0041, 1)] {
        let (pass, c) = bow([4.5, 5.0, 5.5], 3.0125, sag);
        let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
        assert_eq!(put_back(&finish(&part, &foot, 0.0, 0.0), &area(0.0), &[pass], &[run]).1, held, "sag {sag}");
    }
}

/// The bow is the widest chord's, not the first one's: a short chord and
/// then a long one on a unit circle.
#[test]
fn the_widest_chord_sets_the_bow() {
    let run = [0.0f64, 0.01, 0.2].map(|t| pt(t.cos(), t.sin()));
    assert!((bow_off(run[0], &run[1..], pt(0.0, 0.0)) - (1.0 - 0.095f64.cos())).abs() < 1e-9);
}

/// A leave that is not a number holds nothing back from the reading: the
/// arc a leave of 0 would be convicted of is read, and held.
#[test]
fn a_leave_that_is_not_a_number_is_still_read() {
    let (part, foot) = (post(), footprint());
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    assert_eq!(put_back(&finish(&part, &foot, f64::NAN, 0.0), &area(0.0), &[pass], &[run]).1, 1);
}

/// A circle whose centre is not finite is beside an edge, wherever its
/// vertices stand: these are in the middle of the area, far from each edge.
#[test]
fn a_circle_that_is_not_finite_is_beside_an_edge() {
    let wide = Region::new(vec![rect(-10.0, -10.0, 10.0, 10.0)]).unwrap();
    let run = [pt(-0.5, 0.0), pt(0.0, 0.0), pt(0.5, 0.0)];
    assert!(!beside_edge(&wide, run[0], &run[1..], pt(0.0, -9.0)), "a true circle there is not");
    for c in [pt(f64::NAN, 0.0), pt(0.0, f64::INFINITY)] {
        assert!(beside_edge(&wide, run[0], &run[1..], c), "{c:?}");
    }
}

/// The verdict is asked with the verifier's allowance of 0.01 mm and no
/// more. On this arc the verifier reads about 0.001 mm more than the sag:
/// a sag of 0.009 is kept, by the test at leave 0 beside this one, and a
/// little over it is held.
#[test]
fn the_verdict_is_asked_with_the_allowance_of_the_verifier() {
    let (part, foot) = (post(), footprint());
    for (sag, held) in [(0.0086, 0), (0.0096, 1)] {
        for (ccw, xs) in [(false, [4.5, 5.0, 5.5]), (true, [5.5, 5.0, 4.5])] {
            let (pass, c) = bow(xs, 3.0, sag);
            let run = vec![Seg::Arc { center: c, ccw, to: pass[2] }];
            assert_eq!(put_back(&finish(&part, &foot, 0.0, 0.0), &area(0.0), &[pass], &[run]).1, held, "sag {sag} ccw {ccw}");
        }
    }
}
