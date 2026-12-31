//! Pins #7461: the thread-wall grant (`thread_bore::excused`) is the
//! cutting edge's on a cutting arc only, like the opening and mouth grants
//! beside it. A shank, a holder, a rapid or a straight feed that stands in
//! the band between the minor and the major circle is a finding.
//! Our own verify law over the blind-bore fixture of `thread_opening`;
//! no outside source.

use super::probe::Cutter;
use super::solid::{SolidLaw, solid_hits_threaded};
use super::thread_opening::tests::{mouth_bore, mouth_plate};
use super::types::{ToolGeom, Warning};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The bore wall is radius 5.0 from Z 10 to Z 20, its major circle
/// 5.5413. The tip runs at 3.24 from the axis, so the 2.25 edge reaches
/// 5.49: inside the band, as a thread mill's teeth do. Everything is
/// judged at Z 12..20, under the mouth, so only the wall can excuse it.
fn run(flute: f64, shank: (f64, f64), holder: (f64, f64), m: Move) -> Vec<Warning> {
    let (faces, _) = mouth_plate();
    let law = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
    let geom = ToolGeom {
        radius: 2.25,
        nose_radius: 0.0,
        flute_len: flute,
        shank_radius: shank.0,
        shank_len: shank.1,
        holder_radius: holder.0,
        holder_len: holder.1,
    };
    let path = Toolpath { moves: vec![m], ..Toolpath::default() };
    solid_hits_threaded(&path, &faces, &Cutter::flat(&geom), &law, &[], &[mouth_bore()])
}

fn ends() -> (Point3, Point3) {
    (Point3::new(3.24, 0.0, 12.0), Point3::new(0.0, 3.24, 12.25))
}

fn arc() -> Move {
    let (from, to) = ends();
    Move::new(MoveKind::Feed, from, to, Some(400.0)).with_arc(Point2::new(0.0, 0.0), true)
}

fn shank_hit() -> Warning {
    Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 }
}

#[test]
fn the_edge_on_its_cutting_arc_cuts_the_thread_clean() {
    // Short teeth (Z 12..13) under a slim shank and holder (radius 1.5
    // and 1.0, reaching 4.74 and 4.24: inside the 5.0 minor circle).
    assert_eq!(run(1.0, (1.5, 4.0), (1.0, 2.0), arc()), Vec::new());
    // Long teeth (Z 12..17) on the same arc.
    assert_eq!(run(5.0, (1.5, 2.0), (1.0, 1.0), arc()), Vec::new());
}

#[test]
fn a_shank_between_the_crests_is_a_finding() {
    // Shank radius 2.0 at Z 13..17 reaches 5.24: 0.24 into the wall,
    // under the major circle. The #7461 case (a 4.8 or 5.0 mm shank
    // behind 3.75 mm of teeth) at this fixture's scale.
    let got = run(1.0, (2.0, 4.0), (1.0, 2.0), arc());
    assert!(got.contains(&shank_hit()), "shank: {got:?}");
}

#[test]
fn a_holder_between_the_crests_is_a_finding() {
    // A slim shank (Z 13..14), then a holder of radius 2.0 at Z 14..18.
    let got = run(1.0, (1.0, 1.0), (2.0, 4.0), arc());
    assert!(got.contains(&shank_hit()), "holder: {got:?}");
}

#[test]
fn the_edge_on_a_rapid_at_the_wall_is_a_finding() {
    let (from, _) = ends();
    let m = Move::new(MoveKind::Rapid, from, Point3::new(3.24, 0.0, 12.2), None);
    let got = run(5.0, (1.5, 2.0), (1.0, 1.0), m);
    assert!(got.contains(&Warning::RapidInPart { at: 0 }), "rapid: {got:?}");
}

#[test]
fn the_edge_on_a_straight_feed_at_the_wall_is_a_finding() {
    // The chord between the same two ends: no cutting arc.
    let (from, to) = ends();
    let got = run(5.0, (1.5, 2.0), (1.0, 1.0), Move::new(MoveKind::Feed, from, to, Some(400.0)));
    assert!(got.contains(&Warning::Gouge { at: 0 }), "straight feed: {got:?}");
}
