//! The arc floor (#4675: #3463, #3491): the builder and the `.cl` writer
//! give an arc under one micrometre of chord, of half a turn or less, as
//! the straight move to its end. A near-full turn, a stated full turn and
//! an arc that the lattice shows keep their arc.
//!
//! Provenance: our own invariants; the full-circle reading of an arc
//! record whose end is its start is RS-274 / ISO 6983 circular
//! interpolation.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The end of an arc of chord `chord` on radius `r`, from (0, 0, z) CCW
/// about (0, r): the fillet size of #3463 is R50 with a 0.09 um chord.
fn end(r: f64, chord: f64, z: f64) -> Point3 {
    let t = chord / r;
    p(r * t.sin(), r - r * t.cos(), z)
}

fn built(to: Point3, ccw: bool) -> Toolpath {
    let mut b = PathBuilder::new(p(0.0, 0.0, 0.0));
    b.push_arc(MoveKind::Feed, to, Some(500.0), Point2::new(0.0, 50.0), ccw);
    b.push(MoveKind::Feed, p(20.0, 0.0, to.z), Some(500.0));
    b.finish()
}

#[test]
fn the_builder_gives_an_arc_under_one_micrometre_of_chord_as_its_straight_move() {
    let t = built(end(50.0, 0.00009, 0.0), true);
    assert_eq!(t.arc_count(), 0, "#3463: a 0.09 um arc of R50 is no arc: {:?}", t.moves);
    assert_eq!(t.moves[0].to, end(50.0, 0.00009, 0.0), "the end stays exact");
    assert!(t.is_chained());
    // A chord of 0.9 um that rounds to two different micrometres.
    let t = built(end(50.0, 0.0009, 0.0), true);
    assert_eq!(t.arc_count(), 0, "a 0.9 um arc of R50 is no arc");
    // A short helix keeps its Z.
    let t = built(end(50.0, 0.00009, -1.0), true);
    assert_eq!(t.arc_count(), 0);
    assert_eq!(t.moves[0].to.z, -1.0);
}

#[test]
fn the_builder_gives_a_vertical_arc_under_one_micrometre_as_its_straight_move() {
    // G18: CW about (X 0, Z 50) from the origin is the short way, in XZ.
    let mut b = PathBuilder::new(p(0.0, 0.0, 0.0));
    b.push_arc_in(MoveKind::Feed, p(0.00009, 0.0, 0.0), Some(500.0), Point2::new(0.0, 50.0), false, ArcPlane::Xz);
    let t = b.finish();
    assert_eq!(t.arc_count(), 0, "#3463: a 0.09 um XZ arc is no arc: {:?}", t.moves);
}

#[test]
fn the_builder_keeps_a_near_full_turn_and_an_arc_the_lattice_shows() {
    let near = built(end(50.0, 0.00009, 0.0), false);
    assert_eq!(near.arc_count(), 1, "the same ends the long way round: a turn");
    let seen = built(end(50.0, 0.002, 0.0), true);
    assert_eq!(seen.arc_count(), 1, "a 2 um chord is an arc");
    let one = built(p(0.001, 0.0, 0.0), true);
    assert_eq!(one.arc_count(), 1, "a chord of exactly one micrometre is an arc");
}

/// A path that holds the short arc as a move, not through the builder:
/// a recorded or read path (#3491).
fn recorded(to: Point3, ccw: bool) -> Toolpath {
    let a = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), to, Some(500.0)).with_arc(Point2::new(0.0, 50.0), ccw);
    let b = Move::new(MoveKind::Feed, to, p(20.0, 0.0, to.z), Some(500.0));
    Toolpath::new(vec![a, b])
}

#[test]
fn the_cl_writer_gives_an_arc_under_one_micrometre_as_a_feed() {
    let s = text::to_text(&recorded(end(50.0, 0.00009, 0.0), true)).expect("finite");
    let lines: Vec<&str> = s.lines().collect();
    assert_eq!(lines[2], "Feed 0 0 0 F500000", "#3491: the record must be a feed: {s}");
    let back = text::from_text(&s).expect("reads back");
    assert_eq!(back.arc_count(), 0, "read back as no full turn: {s}");
    // A short helix keeps its Z.
    let s = text::to_text(&recorded(end(50.0, 0.00009, -1.0), true)).expect("finite");
    assert_eq!(s.lines().nth(2), Some("Feed 0 0 -1000 F500000"), "{s}");
}

#[test]
fn the_cl_writer_keeps_a_near_full_turn_a_stated_full_turn_and_a_visible_arc() {
    let near = text::to_text(&recorded(end(50.0, 0.00009, 0.0), false)).expect("finite");
    assert_eq!(near.lines().nth(2), Some("Arc 0 0 0 F500000 I0 J50000 S-1"), "{near}");
    let full = text::to_text(&recorded(p(0.0, 0.0, 0.0), true)).expect("finite");
    assert_eq!(full.lines().nth(2), Some("Arc 0 0 0 F500000 I0 J50000 S1"), "{full}");
    let seen = text::to_text(&recorded(end(50.0, 0.002, 0.0), true)).expect("finite");
    assert_eq!(seen.lines().nth(2), Some("Arc 2 0 0 F500000 I0 J50000 S1"), "{seen}");
}

#[test]
fn the_floor_is_one_micrometre_of_chord_on_half_a_turn_or_less() {
    let (o, c) = (p(0.0, 0.0, 0.0), Point2::new(0.0, 50.0));
    assert_eq!(ARC_FLOOR_CHORD, 0.001);
    assert!(arc_under_floor(o, end(50.0, 0.0009, 0.0), c, true, ArcPlane::Xy), "0.9 um");
    assert!(!arc_under_floor(o, end(50.0, 0.001, 0.0), c, true, ArcPlane::Xy), "1 um is an arc");
    assert!(!arc_under_floor(o, end(50.0, 0.0009, 0.0), c, false, ArcPlane::Xy), "the long way round");
    assert!(!arc_under_floor(o, o, c, true, ArcPlane::Xy), "a full turn stated as one record");
    assert!(!arc_under_floor(o, end(50.0, 0.0009, 0.0), Point2::new(f64::NAN, 50.0), true, ArcPlane::Xy));
    // The writers' lattice law alone (the post's input law, #3442) keeps
    // the 0.9 um arc whose ends round to two micrometres off one ray.
    let q = |v: Point3| [v.x, v.y, v.z];
    assert!(!short_arc_on_lattice(q(o), q(end(50.0, 0.0009, 0.0)), (0.0, 50.0), true, ArcPlane::Xy));
    assert!(short_arc_on_lattice(q(o), q(end(50.0, 0.00009, 0.0)), (0.0, 50.0), true, ArcPlane::Xy));
    // #3474 on the floor: a 0.49 um chord whose rounded ends share one ray.
    let (s, e) = (p(10.01051, 5.0, 0.0), p(10.010498, 5.000494, 0.0));
    assert!(arc_under_floor(s, e, Point2::new(10.0, 5.0), true, ArcPlane::Xy), "same angle on the lattice");
    let m = Move::new(MoveKind::Feed, s, e, Some(500.0)).with_arc(Point2::new(10.0, 5.0), true);
    assert!(move_under_floor(&m));
    assert!(!move_under_floor(&Move::new(MoveKind::Feed, s, e, Some(500.0))), "no arc, no floor");
}
