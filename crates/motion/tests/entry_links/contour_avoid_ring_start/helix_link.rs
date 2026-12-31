//! #8870: the link from a Helix transition to the lead-in is cut one
//! stepdown at a time with each lead, not only with a Perpendicular one,
//! and from the top of the carried stock. In a pocket that is not a square,
//! a Linear, Arc or Tangential lead also starts off the helix: the link
//! then fed across two stepdowns of core. There is no "Do not touch" item.
//!
//! Provenance: the inputs of issue #8870 and of the pre-reads of its pull
//! request, our own test; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour};

use super::{EPS, deepest_in, params, square};

const STEPPED: &str = "the link from the helix";

/// The L-shaped pocket of the issue.
fn ell() -> Region {
    let points = [(-25.0, -15.0), (25.0, -15.0), (25.0, 3.0), (4.0, 3.0), (4.0, 17.0), (-25.0, 17.0)];
    Region::new(vec![Loop::new(points.map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap()]).unwrap()
}

/// No rapid in stock and no feed deeper than one stepdown from move `since`
/// on, for stock that stands to `top`.
fn assert_one_stepdown(t: &Toolpath, p: &ContourParams, top: f64, since: usize, what: &str) {
    assert!(t.is_chained() && t.all_finite(), "{what}: the motion is kept");
    let [(feed, k), (rapid, j)] = deepest_in(t, top, p.tool_diameter * 0.5, since);
    let at = |k: usize| format!("move {k} {:?} -> {:?}", t.moves[k].from, t.moves[k].to);
    assert!(rapid <= EPS, "{what}: {} is a rapid in {rapid:.3} mm of stock", at(j));
    assert!(feed <= p.stepdown + EPS, "{what}: {} cuts {feed:.3} mm, stepdown {}", at(k), p.stepdown);
}

#[test]
fn a_linear_arc_or_tangential_lead_leaves_a_helix_transition_within_one_stepdown() {
    for (lead, diameter, climb) in [
        (Lead::Linear { length: 3.0 }, 5.0, true),
        (Lead::Arc { radius: 3.0 }, 8.0, false),
        (Lead::Tangential { radius: 1.5 }, 8.0, false),
    ] {
        for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
            let mut p = params(Entry3D::Ramp, lead, level);
            p.links.transition = Some(Entry3D::Helix);
            p.links.approach.plunge_height = 1.5;
            p.helix_radius = 8.0;
            p.tool_diameter = diameter;
            p.climb = climb;
            p.stepdown = 2.0;
            p.bottom_z = -4.0;
            let t = contour(&ell(), &p).expect("the L-shaped pocket of issue #8870");
            let what = format!("{lead:?}, D{diameter}, {level:?}");
            assert_one_stepdown(&t, &p, 0.0, 0, &what);
            // Keep down takes a way that never had the deep link.
            if level != Link::KeepDown {
                assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "{what}: the transition is still a helix");
                assert!(t.notes.iter().any(|n| n.contains(STEPPED)), "{what}: the extra cut is named: {:?}", t.notes);
            }
        }
    }
}

/// The planes of the link start at the top of the carried stock. Read from
/// Top Z, the first cut of the link went in at Z-4 at once: 7 and 11 mm.
/// The first level is not measured: it takes the carried stock and one
/// stepdown in one cut, by the law of `contour_pass_floor`.
#[test]
fn the_link_is_stepped_down_from_the_top_of_the_carried_stock() {
    for (top, bottom) in [(3.0, -8.0), (7.0, -12.0)] {
        let mut p = params(Entry3D::Arc, Lead::Perpendicular { length: 3.0 }, Link::Clearance);
        p.links.transition = Some(Entry3D::Helix);
        p.links.approach.plunge_height = 0.0;
        p.links.approach.material_top = Some(top);
        p.links.approach.helix_min_radius = 2.0;
        p.helix_radius = 10.0;
        p.bottom_z = bottom;
        let t = contour(&square(20.0), &p).expect("carried stock over Top Z");
        let what = format!("stock to Z{top}, bottom Z{bottom}");
        // The first level ends with the retract after its first cut.
        let cut = t.moves.iter().position(|m| m.to.z < 0.0).expect("a cut");
        let since = cut + t.moves[cut..].iter().position(|m| m.kind == MoveKind::Rapid).expect("a retract");
        let first = p.top_z - p.stepdown;
        assert!(t.moves[..since].iter().all(|m| m.to.z >= first - EPS), "{what}: one level before move {since}");
        assert!(t.moves[since..].iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "{what}: the helix comes after it");
        assert_one_stepdown(&t, &p, top, since, &what);
        assert!(t.notes.iter().any(|n| n.contains(STEPPED)), "{what}: the extra cut is named: {:?}", t.notes);
    }
}
