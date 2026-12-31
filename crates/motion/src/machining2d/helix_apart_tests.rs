//! Unit pins of #3397: the overlap test of two helices at one depth, and
//! the restart's helix site search that skips a site whose helix would
//! bore an earlier helix's column.
//!
//! Provenance: our own fixtures.

use super::super::descent::Lvl;
use super::super::levels::{Cert, Motion};
use super::{find_helix_site, overlaps_prior_helix};
use crate::cl::{Move, PathBuilder};
use crate::entry::{Entry3D, helix_about};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Approach, Links};

/// One helix of radius 1.5 about `c`, from Z 2 down to `z`.
fn helix(c: Point2, z: f64) -> Vec<Move> {
    let start = Point2::new(c.x - 1.5, c.y);
    let mut b = PathBuilder::new(Point3::new(start.x, start.y, 2.0));
    helix_about(&mut b, start, c, 2.0, z, 2.0, 300.0, true);
    b.moves().to_vec()
}

#[test]
fn helices_at_one_depth_overlap_where_their_orbits_meet() {
    let prior = helix(Point2::new(0.0, 0.0), -2.0);
    assert!(overlaps_prior_helix(&prior, Point2::new(0.5, 0.0), 1.5, -2.0), "0.5 apart");
    assert!(overlaps_prior_helix(&prior, Point2::new(0.0, 0.0), 1.0, -2.0), "nested");
    assert!(overlaps_prior_helix(&prior, Point2::new(2.9, 0.0), 1.5, -2.0), "2.9 apart");
    assert!(!overlaps_prior_helix(&prior, Point2::new(3.0, 0.0), 1.5, -2.0), "touching orbits are apart");
    assert!(!overlaps_prior_helix(&prior, Point2::new(5.0, 1.0), 1.5, -2.0), "far");
    assert!(!overlaps_prior_helix(&prior, Point2::new(0.5, 0.0), 1.5, -4.0), "another level");
    assert!(!overlaps_prior_helix(&[], Point2::new(0.5, 0.0), 1.5, -2.0), "no prior helix");
}

#[test]
fn the_site_search_moves_a_helix_off_an_earlier_helix_column() {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 30.0), Point2::new(0.0, 30.0)];
    let Ok(region) = Loop::new(pts).and_then(|l| Region::new(vec![l])) else {
        panic!("region");
    };
    let cen = Cert::Region(&region);
    let e = Point2::new(10.0, 15.0);
    let passes = vec![vec![e, Point2::new(35.0, 15.0)]];
    let l = Lvl { cen: &cen, passes: &passes, pass: &passes[0], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let m = Motion::new(25.0, Some(2.0), 500.0, 100.0)
        .with_links(Links { approach: Approach { center_cutting: true, ..Approach::DEFAULT }, ..Links::PLANAR }, 2.0)
        .with_entry(Entry3D::Helix, 1.5)
        .with_solid_restart();
    // An earlier helix whose orbit holds the pass start's first site.
    let prior = helix(Point2::new(10.5, 15.0), -2.0);
    let Some((_, near, _, r0)) = find_helix_site(&prior, &l, 2.0, -2.0, false, &m, true, false) else {
        panic!("a site without the overlap test");
    };
    assert!(overlaps_prior_helix(&prior, near, r0, -2.0), "the first site bores the earlier column: {near:?}");
    let Some((q, c, _, r)) = find_helix_site(&prior, &l, 2.0, -2.0, false, &m, true, true) else {
        panic!("a site apart");
    };
    assert!(!overlaps_prior_helix(&prior, c, r, -2.0), "moved apart: {c:?} r {r}");
    assert!(q.y == e.y && q.x >= e.x && q.x <= 35.0, "the helix starts on the pass: {q:?}");
}
