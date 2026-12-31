//! Unit pin for the peck of `bore_plunge` and the point it dives at (#8800),
//! on a hand-built level: no input of the public generators reaches the peck.
//!
//! Provenance: our own fixtures.

use super::*;
use crate::approach::Approach;
use crate::geo2d::{Loop, Region};
use crate::links::Links;
use crate::machining2d::contour_params::{ContourParams, Side};
use crate::machining2d::descent::Lvl;
use crate::machining2d::fillet::Legal;
use crate::machining2d::levels::{Cert, Motion};

/// #8800: no input of the public generators reaches this peck (see
/// `bore_plunge`); the guard itself pecks a lower level's dive over uncut
/// stock one stepdown at a time. It dives at `e2` in the middle of the
/// region, and also at an `e2` too near the edge for the disc margin: no
/// earlier move opened the floor's room, so the dive does not go there.
#[test]
fn bore_plunge_pecks_over_uncut_stock() {
    let p = ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: 36.5,
        bottom_z: 24.5,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links { level: Link::Retract, transition: Some(Entry3D::Plunge), approach: Approach::DEFAULT, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    };
    let h = 10.0;
    let corners = vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)];
    let center = Region::new(vec![Loop::new(corners).unwrap()]).unwrap();
    let cert = Cert::Region(&center);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[] };
    for e2 in [Point2::new(0.0, 0.0), Point2::new(-9.9, 0.0)] {
        // `bore_plunge` does not read the fields that keep their default.
        let s = BoreStep { arm: Entry3D::Plunge, e2, z: 24.5, prev_z: 28.5, tz: p.retract_z, first: false, uncut: Some(p.top_z), rzi: 3, ..Default::default() };
        let lvl = Lvl { cen: &cert, passes: &[], pass: &[], walk: None, mat_top: 28.5, lift_mat_top: 28.5 };
        let mut b = PathBuilder::approached(Point3::new(e2.x, e2.y, p.retract_z));
        bore_plunge(&mut b, &eng, &s, &lvl, e2, p.top_z, p.plunge_feed).expect("a dive");
        let t = b.finish();
        assert!(t.notes.iter().any(|n| n.contains("is pecked one stepdown at a time")), "{e2:?}: {:?}", t.notes);
        let plunges: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.to.x, m.to.y, m.to.z)).collect();
        assert_eq!(plunges, [32.5, 28.5, 24.5].map(|z| (e2.x, e2.y, z)), "the dive at {e2:?}");
    }
}
