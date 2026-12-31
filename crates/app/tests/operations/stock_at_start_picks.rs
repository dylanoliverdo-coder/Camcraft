//! #8698 (follow-up of #8237): the picks of a Circular reach the replan
//! of the level read. With a Face ahead, the Auto Circular plans again on
//! a lower top; that plan keeps the start and the exit pick of the user.
//! Provenance: original synthetic block (the fixture of
//! `stock_at_start_levels`).
//! Gate map: covers app::operation (generate, the Circular arm),
//! motion::machining2d (circular_picks).

use super::*;

/// The polar angle of a point about the origin, degrees.
fn angle(p: Point3) -> f64 {
    p.y.atan2(p.x).to_degrees().rem_euclid(360.0)
}

fn near(a: f64, b: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) < 0.5
}

/// A Circular of radius 10 about the origin with `PassStart::Auto`, a
/// start pick on the ray at 90 degrees and an exit pick on the ray at 200
/// degrees. With the 36 mm block faced to Z36.5, its only level is Z36.
/// The first ring starts, and the last ring ends, on the picked rays. The
/// replan of the level read takes the picks: with none, they would stand
/// at 0 and 180 degrees.
#[test]
fn a_circular_replanned_after_a_face_keeps_its_picks() {
    let mut picked = circular(PassStart::Auto);
    if let OpParams::Circular { picks, .. } = &mut picked {
        let at = |deg: f64, r: f64| Point2::new(r * deg.to_radians().cos(), r * deg.to_radians().sin());
        picks.start.push(camcraft_app::path_picks::PathPick::xy(at(90.0, 5.0)));
        picks.exit.push(camcraft_app::path_picks::PathPick::xy(at(200.0, 4.0)));
    }
    for (ahead, want) in [(None, vec![36.5, 36.0]), (Some(36.5), vec![36.0])] {
        let (world, mut history) = prepared(block(), ahead);
        let path = run(&world, &mut history, "Disc", SrcRef::Entity("part".into()), picked.clone());
        assert_eq!(levels(&path), want, "{ahead:?}: {:?}", path.notes);
        let rings: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).collect();
        let (first, last) = (rings.first().expect("a ring"), rings.last().expect("a ring"));
        assert!(near(angle(first.from), 90.0), "{ahead:?}: the first ring starts at {}", angle(first.from));
        assert!(near(angle(last.to), 200.0), "{ahead:?}: the last ring ends at {}", angle(last.to));
    }
}
