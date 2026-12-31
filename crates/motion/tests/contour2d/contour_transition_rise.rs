//! #8496 pins (the #8469 rule under carried stock): where no level above
//! cut a chord across the core, carried stock can stand over a level
//! link's plane between the tool and the next lead-in. Each crossing rises
//! first to the carried top plus the plunge height (capped at clearance).
//! Here: an island pocket's ring-to-ring traverse (round 3's B4), and rises
//! of under 1 mm, where the retract plane stands just under that plane
//! (round 3's SF2). Read on the height grid of `contour_transition_core`.
//! The traverse never drops under the level link's plane (round 4, SF5),
//! and a carried top at clearance, or over it by no more than the
//! first-traverse law's tolerance, keeps the #8469 rule (SF6, B6). A top
//! more than that over clearance is held at the post: `contour_dxf_sketch`
//! in the application pins it.
//! Provenance: the #8496 review's probe cases (2794, 100, 8407, seed 5151
//! case 1562); no vendor material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_transition_core::{grid_read, grid_read_in, params, poly, seg_dist};

/// The tolerance of the first-traverse law (`operation::material::Z_TOL`
/// in the application): a top no more than this over clearance is at it.
const Z_TOL: f64 = 1e-6;

/// The carried top of [`island`] (plunge height 0: the rise's plane).
const MT: f64 = 12.269;

fn lp(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")
}

/// The #8496 review's case 2794: a square pocket of half-width 22.403
/// round a 48-sided island of radius 7.841, D6, Helix entry, Ramp
/// transition at 15 degrees, Clearance level link (the pass link
/// Retract), Perpendicular lead 1.48, stock to leave 0.3, carried stock
/// to 12.269 over a retract plane at 10.422.
fn island() -> (Region, ContourParams) {
    let h = 22.403;
    let ring: Vec<(f64, f64)> = (0..48).map(|k| (f64::from(k) * std::f64::consts::TAU / 48.0).sin_cos()).map(|(s, c)| (7.841 * c, 7.841 * s)).collect();
    let region = Region::new(vec![lp(&[(-h, -h), (h, -h), (h, h), (-h, h)]), lp(&ring)]).expect("island");
    let mut p = params(Entry3D::Helix, 15.0, 0.0, Link::Clearance);
    (p.tool_diameter, p.stock_to_leave, p.top_z, p.bottom_z, p.stepdown) = (6.0, 0.3, 8.867, -3.791, 2.836);
    (p.retract_z, p.clearance_z, p.lead, p.helix_radius) = (10.422, 22.740, Lead::Perpendicular { length: 1.48 }, 2.614);
    let a = &mut p.links.approach;
    (a.material_top, a.ramp_to_depth) = (Some(MT), true);
    (region, p)
}

/// The deepest any rapid of `p`'s path on `region` reaches into the
/// carried stock (`half`: the grid's half-width).
fn rapid_into_stock(name: &str, region: &Region, p: &ContourParams, half: f64) -> f64 {
    let tp = contour(region, p).unwrap_or_else(|e| panic!("{name}: {e}"));
    let low = tp.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(low < p.top_z - 2.0 * p.stepdown, "{name}: the path never reaches a lower level");
    let top = p.links.approach.material_top.expect("carried");
    grid_read_in(&tp, p.tool_diameter / 2.0, top, half).1
}

/// The level traverses (level rapids that move in XY) at `z`.
fn traverses_at(tp: &Toolpath, z: f64) -> usize {
    tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.z - z).abs() < 1e-6 && (m.from.z - z).abs() < 1e-6 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6).count()
}

#[test]
fn an_island_pockets_ring_to_ring_traverse_never_rapids_into_carried_stock() {
    // #8496 review (B4): after the outer ring, the island's ring crosses to
    // its lead-in at the pass link's plane (the retract plane). On main
    // the outer ring's lower-level Ramp chord fed across that corridor;
    // under #8469 it zig-zags on its own path, so the corridor stands at
    // the carried top and each lower level's crossing ran 1.847 mm into it
    // (4 rapids). It rises to the carried top
    // first.
    let (region, p) = island();
    let tp = contour(&region, &p).expect("island path");
    let (_, rapid) = grid_read(&tp, 3.0, MT);
    assert!(rapid <= 0.02, "a rapid reaches {rapid:.3} mm into the carried stock");
    assert!(tp.moves.iter().any(|m| (m.to.z - p.bottom_z).abs() < 1e-6), "the path never reaches the bottom level");
    assert!(traverses_at(&tp, MT) > 0, "no ring-to-ring traverse crosses at the carried top {MT}");
}

#[test]
fn each_entry_and_transition_clears_the_carried_stock_between_the_rings() {
    // The rise is that of `ContourParams::carried_hop` (#8810): it does not
    // depend on the entry or on the transition.
    let (region, base) = island();
    let mut ramp = base.clone();
    ramp.entry = Entry3D::Ramp;
    let mut helix = base.clone();
    helix.links.transition = Some(Entry3D::Helix);
    let mut zig = base.clone();
    zig.links.approach.ramp_angle = 3.0;
    for (name, p) in [("Ramp entry", ramp), ("Helix transition", helix), ("zig-zag entry ramp", zig)] {
        let rapid = rapid_into_stock(name, &region, &p, 25.0);
        assert!(rapid <= 0.02, "{name}: a rapid reaches {rapid:.3} mm into the carried stock");
    }
    // The rise only lifts: with no carried stock the crossing stays at the
    // pass link's plane.
    let mut under = base;
    under.links.approach.material_top = None;
    let tp = contour(&region, &under).expect("island path, no carried stock");
    assert_eq!(traverses_at(&tp, under.top_z), 0, "a traverse crosses at the top of the cut");
    assert!(traverses_at(&tp, under.retract_z) > 0, "no traverse crosses at the pass link's plane {}", under.retract_z);
}

#[test]
fn a_rise_of_under_a_millimetre_is_still_taken() {
    // #8496 review (SF2): the retract plane stands 0.2 to 0.9 mm under the
    // carried top plus the plunge height. A rise skipped there (say, a
    // guard `plane > z + 1.0`) posts rapids that far into carried stock.
    // Untabbed: the review's case 100, a triangle, D8, Plunge entry, Arc
    // lead, Ramp transition at 8 degrees, Retract (the bore arm's `hop`).
    let s = 26.99;
    let mut tri = params(Entry3D::Plunge, 8.0, 0.0, Link::Retract);
    (tri.tool_diameter, tri.top_z, tri.bottom_z, tri.stepdown, tri.climb) = (8.0, 32.289, 18.114, 2.040, false);
    (tri.retract_z, tri.clearance_z, tri.lead, tri.helix_radius) = (35.082, 42.059, Lead::Arc { radius: 3.5 }, 4.133);
    tri.links.approach.material_top = Some(35.920);
    // Tabbed: the review's case 8407, an L, D4, Helix entry, 2 tabs, Ramp
    // transition at 8 degrees, Retract (the tabbed level's rise); its
    // retract plane raised to stand 0.7 mm under the carried top.
    let l = 17.453;
    let mut ell = params(Entry3D::Helix, 8.0, 0.5, Link::Retract);
    (ell.tool_diameter, ell.top_z, ell.bottom_z, ell.stepdown) = (4.0, 9.843, 5.002, 2.347);
    (ell.retract_z, ell.clearance_z, ell.lead, ell.helix_radius) = (10.615, 18.150, Lead::Perpendicular { length: 4.734 }, 2.588);
    (ell.tab_count, ell.tab_width, ell.tab_height) = (2, 4.0, 1.5);
    (ell.links.approach.material_top, ell.links.approach.ramp_max_len) = (Some(11.315), 5.0);
    let cases = [
        ("triangle, Plunge", poly(&[(0.0, s), (-s, -s), (s, -s)]), tri, 32.0),
        ("L, Helix, tabbed", poly(&[(-l, -l), (l, -l), (l, -0.2 * l), (-0.2 * l, -0.2 * l), (-0.2 * l, l), (-l, l)]), ell, 25.0),
    ];
    for (name, region, p, half) in cases {
        assert_eq!(p.side, Side::Inside);
        let margin = p.links.approach.material_top.expect("carried") + p.links.approach.plunge_height - p.retract_z;
        assert!((0.2..=0.9).contains(&margin), "{name}: the retract plane stands {margin:.3} mm under the rise's plane");
        let rapid = rapid_into_stock(name, &region, &p, half);
        assert!(rapid <= 0.02, "{name}: a rapid reaches {rapid:.3} mm into the carried stock");
    }
}

#[test]
fn the_zig_zags_traverse_never_drops_under_the_level_links_plane() {
    // #8496 review round 4 (SF5): the bore arm's traverse plane is the
    // level link's plane or the carried top plus the plunge height,
    // whichever is higher. Carried stock under the retract plane must not
    // pull the traverse down under it (clamps stand under that plane).
    // Untabbed square pocket, Retract, carried top 2 mm under retract.
    let s = 20.0;
    for entry in [Entry3D::Helix, Entry3D::Plunge] {
        let mut p = params(entry, 15.0, 2.0, Link::Retract);
        p.links.approach.material_top = Some(p.retract_z - 2.0);
        let tp = contour(&poly(&[(-s, -s), (s, -s), (s, s), (-s, s)]), &p).unwrap_or_else(|e| panic!("{entry:?}: {e}"));
        assert!(tp.moves.iter().any(|m| (m.to.z - p.bottom_z).abs() < 1e-6), "{entry:?}: the path never reaches the bottom level");
        let low = tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6).map(|m| m.to.z.min(m.from.z)).fold(f64::INFINITY, f64::min);
        assert!(low >= p.retract_z - 1e-6, "{entry:?}: a lateral rapid runs at {low:.3}, under the retract plane {}", p.retract_z);
    }
}

/// The worst distance (mm) of any descending feed below `p`'s first level
/// from that level's feeds: 0 where every lower level descends on the
/// path the first level cut, the stepdown's core away on a chord across it.
fn descent_off_path(name: &str, tp: &Toolpath, p: &ContourParams) -> f64 {
    let flat = |m: &&Move| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9 && m.to.z < p.top_z - 1e-6;
    let first = tp.moves.iter().filter(flat).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    let cut: Vec<(Point2, Point2)> =
        tp.moves.iter().filter(flat).filter(|m| (m.to.z - first).abs() < 1e-6).flat_map(|m| m.segments3(0.01)).map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y))).collect();
    let off = |q: Point2| cut.iter().map(|&(a, b)| seg_dist(a, b, q)).fold(f64::INFINITY, f64::min);
    let lower: Vec<_> = tp.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9 && m.to.z < first - 1e-6).collect();
    assert!(!lower.is_empty(), "{name}: no descent under the first level {first:.3} was read");
    let at = |a: Point3, b: Point3, t: f64| Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    lower.iter().flat_map(|m| m.segments3(0.01)).flat_map(|(a, b)| (0..=4).map(move |k| at(a, b, f64::from(k) / 4.0))).map(off).fold(0.0, f64::max)
}

#[test]
fn carried_stock_at_or_under_clearance_keeps_the_8469_rule() {
    // #8496 review round 5 (SF6): with the carried top at clearance, and
    // under it by less than the plunge height, each lower level descends on
    // the cut path. The review's seed 5151 case 1562: a rotated rectangle,
    // D6, Plunge entry, Ramp transition at 60 degrees, Retract, Arc lead,
    // carried top 2.95 mm under clearance, plunge height 5 (the straight
    // chord was a 10.67 mm feed).
    let rect = poly(&[(-21.072861, 11.221444), (-0.375030, -31.378481), (31.429994, -15.925519), (10.732162, 26.674406)]);
    let mut c1562 = params(Entry3D::Plunge, 60.0, 2.0, Link::Retract);
    (c1562.top_z, c1562.bottom_z, c1562.stepdown, c1562.climb) = (-3.635829, -17.746574, 2.383781, false);
    (c1562.retract_z, c1562.clearance_z, c1562.lead, c1562.helix_radius) = (2.016651, 5.246123, Lead::Arc { radius: 2.856395 }, 5.905708);
    (c1562.links.approach.material_top, c1562.links.approach.plunge_height) = (Some(2.291277), 5.0);
    let mut at = c1562.clone();
    at.links.approach.material_top = Some(at.clearance_z);
    let mut issue = params(Entry3D::Helix, 15.0, 2.0, Link::Clearance);
    (issue.links.approach.material_top, issue.links.approach.plunge_height) = (Some(issue.clearance_z), 2.0);
    let square = poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)]);
    // Round 6 (B6): over clearance by a rounding difference, or by the
    // first-traverse law's tolerance exactly, is at clearance.
    let over = |d: f64| {
        let mut q = issue.clone();
        q.links.approach.material_top = Some(q.clearance_z + d);
        q
    };
    let rows = [
        ("the issue's square, top at clearance", &square, issue.clone()),
        ("case 1562, top at clearance", &rect, at),
        ("case 1562", &rect, c1562),
        ("the issue's square, top 1e-9 over clearance", &square, over(1e-9)),
        ("the issue's square, top the tolerance over clearance", &square, over(Z_TOL)),
    ];
    for (name, region, p) in rows {
        let top = p.links.approach.material_top.expect("carried");
        assert!(top <= p.clearance_z + Z_TOL && top + p.links.approach.plunge_height > p.clearance_z, "{name}: not on the boundary");
        let mut stated = p.clone();
        stated.links.approach.stock_top = Some(top);
        for (mode, p) in [("material top", p), ("stock top stated", stated)] {
            let tp = contour(region, &p).unwrap_or_else(|e| panic!("{name}, {mode}: {e}"));
            assert!(tp.moves.iter().any(|m| (m.to.z - p.bottom_z).abs() < 1e-6), "{name}, {mode}: the path never reaches the bottom level");
            let off = descent_off_path(name, &tp, &p);
            assert!(off <= 0.02, "{name}, {mode}: a lower level descends {off:.3} mm off the cut path");
            assert!(tp.moves.iter().all(|m| m.to.z <= p.clearance_z + 1e-9), "{name}, {mode}: a move rises over clearance");
        }
    }
}
