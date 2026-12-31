//! #3463: the generator sites that can state an arc with a chord under one
//! micrometre. Each site emits through `PathBuilder::push_arc` or
//! `push_arc_in`, and the builder's arc floor (`cl::arc_floor`, #4675)
//! gives such an arc as the straight move to its end. Each test takes the
//! site's own output on a fixture that states a sub-micrometre arc today,
//! and hands it to the builder the way the site's emitter does (a copy of
//! the emitter's builder calls): the pins hold the site's geometry plus the
//! builder, not the emitter itself.
//!
//! Provenance: our own invariants; the sites are the ones #3463 names
//! (the corner fillet at its radius floor, the sweep-capped vertical arc
//! lead).
//!
//! Gate map: covers camcraft_motion::machining2d (fillet, arcs),
//! camcraft_motion::entry_arc, camcraft_cl::cl::path, camcraft_cl::cl::arc_floor.

use camcraft_motion::cl::{ArcPlane, MoveKind, PathBuilder, Toolpath};
use camcraft_motion::entry_arc::arc_lead_swept;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::{fillet_corners, Legal, Seg, MIN_BLEND_RADIUS};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The in-plane chord (mm) of each arc move of `t`.
fn arc_chords(t: &Toolpath) -> Vec<f64> {
    t.moves
        .iter()
        .filter_map(|m| {
            let a = m.arc?;
            let (u0, v0, _) = a.plane.uvw(m.from);
            let (u1, v1, _) = a.plane.uvw(m.to);
            Some((u1 - u0).hypot(v1 - v0))
        })
        .collect()
}

/// The walk at `z`, as `push_segs` hands it to the builder (a copy): lines through their points,
/// one `push_arc` for each arc.
fn posted(walk: &[Seg], start: Point2, z: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(start.x, start.y, z));
    for s in walk {
        match s {
            Seg::Line(qs) => qs.iter().for_each(|q| b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), Some(500.0))),
            Seg::Arc { center, ccw, to } => b.push_arc(MoveKind::Feed, Point3::new(to.x, to.y, z), Some(500.0), *center, *ccw),
        }
    }
    b.finish()
}

/// The fillet at its floor: a corner that turns 0.6 degrees (the floor sweep is 0.5), rounded at
/// `MIN_BLEND_RADIUS`, is an arc of about 0.1 um of chord (#3463).
#[test]
fn a_fillet_at_its_radius_floor_leaves_the_builder_no_sub_micrometre_arc() {
    let room = Region::new(vec![Loop::new(vec![p(-100.0, -100.0), p(100.0, -100.0), p(100.0, 100.0), p(-100.0, 100.0)]).expect("loop")])
        .expect("region");
    let legal = Legal { region: &room, inside: true, air_left: None };
    let turn = 0.6_f64.to_radians();
    let start = p(0.0, 0.0);
    let walk = vec![Seg::Line(vec![p(10.0, 0.0), p(10.0 + 10.0 * turn.cos(), 10.0 * turn.sin())])];
    let (out, _) = fillet_corners(&walk, start, MIN_BLEND_RADIUS, 0.001, &legal);
    assert!(out.iter().any(|s| matches!(s, Seg::Arc { .. })), "the fixture rounds the corner: {out:?}");
    let t = posted(&out, start, -1.0);
    let short: Vec<f64> = arc_chords(&t).into_iter().filter(|c| *c < 0.001).collect();
    assert!(short.is_empty(), "#3463: the fillet posts arcs under one micrometre: {short:?}");
    assert!(t.is_chained());
    assert_eq!(t.end().map(|e| (e.x, e.y)), Some((10.0 + 10.0 * turn.cos(), 10.0 * turn.sin())), "the walk still ends where it did");
}

/// The vertical arc lead under a tiny sweep cap: R0.5 through 1.8e-3 rad
/// is an arc of 0.9 um of chord in XZ (#3463: no floor on the sweep; the
/// lead refuses only a rise or a run that rounds to nothing).
#[test]
fn a_sweep_capped_arc_lead_under_one_micrometre_leaves_the_builder_no_arc() {
    let (e, r, cap) = (p(0.0, 0.0), 0.5, 1.8e-3);
    let lead = arc_lead_swept(e, p(1.0, 0.0), 1.0, 0.0, r, cap, 0.01, |_, _| true).expect("a lead");
    let end = *lead.fan.last().expect("a fan");
    let start = Point3::new(lead.start.x, lead.start.y, lead.top);
    // The circle is tangent to the cut at its bottom: the centre is R over
    // the end, in the XZ word order (X, Z). The short sense of the two.
    let (cx, cz) = (end.x, end.z + lead.radius);
    let ang = |q: Point3| (q.x - cx).atan2(q.z - cz);
    let ccw = (ang(end) - ang(start)).rem_euclid(std::f64::consts::TAU) < std::f64::consts::PI;
    let chord = (end.x - start.x).hypot(end.z - start.z);
    assert!(chord > 0.0 && chord < 0.001, "the fixture states a sub-micrometre lead: {chord} mm");
    let mut b = PathBuilder::new(start);
    b.push_arc_in(MoveKind::Feed, end, Some(500.0), p(cx, cz), ccw, ArcPlane::Xz);
    let t = b.finish();
    assert!(arc_chords(&t).is_empty(), "#3463: the lead posts an arc of {chord} mm: {:?}", t.moves);
    assert_eq!(t.end(), Some(end), "the lead still ends on the pass entry");
}
