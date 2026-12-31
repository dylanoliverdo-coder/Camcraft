//! #7498: a 3D Pocket that stops its rapid at the plunge height over an
//! entry's start plane (the #3671 margin) feeds the last 2 mm straight
//! down at the plunge feed, not at the ramp or cutting feed. At the
//! cutting feed a machine whose Z is slower than its X and Y refused every
//! such move.
//!
//! Provenance: clean-room regression test over `machining3d::pocket3d` on
//! our own stepped pocket; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};

const FEED: f64 = 4000.0;
const PLUNGE: f64 = 300.0;

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

/// A tight stepped pocket: a slab Z 0..4 with two steps that shift each
/// level's entry, and a stepdown (0.7) under the plunge height (2.0), so
/// the ladder restarts its entries from the prior cut plane.
fn part() -> (Vec<Triangle>, Region) {
    let mut tris = box_facets([-7.2, -5.2, 0.0], [7.2, 5.2, 4.0]);
    tris.extend(box_facets([5.6, -5.2, 4.0], [7.2, 5.2, 8.0]));
    tris.extend(box_facets([-7.2, -5.2, 4.0], [-5.8, 5.2, 6.6]));
    let corners = [(-7.2, -5.2), (7.2, -5.2), (7.2, 5.2), (-7.2, 5.2)].map(|(x, y)| Point2::new(x, y));
    (tris, Region::new(vec![Loop::new(corners.to_vec()).expect("loop")]).expect("region"))
}

/// No ramp feed and no link plunge feed: the operation's own feeds rule.
fn params(strategy: PocketStrategy, entry: Entry3D, ramp_angle: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach { helix_angle: 3.0, helix_pitch: 0.4, ramp_angle, plunge_height: 2.0, ..Approach::DEFAULT };
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.35,
        stepover: 0.6,
        stock_to_leave: 0.15,
        clearance_z: 22.0,
        top_z: 12.0,
        bottom_z: 4.0,
        stepdown: 0.7,
        feed: FEED,
        plunge_feed: PLUNGE,
        climb: true,
        strategy,
        retract_z: Some(17.0),
        entry,
        helix_radius: 1.27,
        optimal_load: 0.15,
        links,
    }
}

/// The margin descents: a rapid that stops over a point, then a feed
/// straight down from there.
fn margin_descents(path: &Toolpath) -> Vec<&Move> {
    let same_xy = |a: Point3, b: Point3| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
    path.moves
        .windows(2)
        .filter(|w| w[0].kind == MoveKind::Rapid && w[1].kind != MoveKind::Rapid && same_xy(w[0].to, w[1].from))
        .map(|w| &w[1])
        .filter(|m| same_xy(m.from, m.to) && m.to.z < m.from.z - 1e-6)
        .collect()
}

#[test]
fn the_margin_descent_onto_an_entry_start_plane_feeds_at_the_plunge_feed() {
    let (tris, fp) = part();
    for (label, strategy, entry, angle) in [
        ("helix waterline", PocketStrategy::Waterline, Entry3D::Helix, 3.0),
        ("zig ramp", PocketStrategy::Waterline, Entry3D::Ramp, 3.0),
        ("diagonal ramp", PocketStrategy::Waterline, Entry3D::Ramp, 0.0),
        ("arc", PocketStrategy::Waterline, Entry3D::Arc, 3.0),
    ] {
        let path = pocket3d(&tris, &fp, &params(strategy, entry, angle)).unwrap_or_else(|e| panic!("{label}: {e}"));
        let downs = margin_descents(&path);
        assert!(!downs.is_empty(), "{label}: the fixture must reach the margin descent");
        for m in downs {
            assert_eq!(m.kind, MoveKind::Plunge, "{label}: a vertical feed is a plunge: {m:?}");
            assert_eq!(m.feed, Some(PLUNGE), "{label}: the vertical feed from Z {:.3} to {:.3} runs at the plunge feed", m.from.z, m.to.z);
        }
    }
}
