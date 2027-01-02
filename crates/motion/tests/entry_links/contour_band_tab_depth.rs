//! #8995: a whole-model 2D Contour with two depth bands and tabs that are
//! higher than the band boundary cuts no deeper than one stepdown: no lead
//! stands in the stock that the first band left, and no cut of the second
//! band goes through a tab of the first one.
//!
//! Provenance: our own meshes and axial engagement check; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (tab_above, tab_band, tab_leads, contour, contour_avoid_emit, contour_avoid_whole).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::Point2;
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, TAB_LEAD_IN, TAB_LEAD_OUT, contour_whole_bodies, contour_whole_bodies_with_avoid};
use camcraft_motion::path_picks::{PathPick, PathPicks};

use super::contour_band_order_ridge::{EACH_ARM, assert_safe, bodies, far_item, params, paths, stepped};

const ARC: Lead = Lead::Arc { radius: 4.0 };
const LINE: Lead = Lead::Linear { length: 6.0 };

/// The contour of the issue: the band boundary at Z 10 stands under a tab
/// top at Z 12 (`tab_height`).
fn tabbed(lead: Lead, tab_height: f64) -> ContourParams {
    ContourParams { lead, tab_count: 2, tab_width: 5.0, tab_height, ..params(0.0, Link::Retract, None) }
}

/// The length of the feeds around the tower at height `z`.
fn cut_at(t: &Toolpath, tower_x: f64, z: f64) -> f64 {
    t.moves
        .windows(2)
        .filter(|w| w[1].kind != MoveKind::Rapid && (w[1].to.z - z).abs() < 1e-9 && (w[0].to.z - z).abs() < 1e-9)
        .filter(|w| (w[1].to.x - tower_x).abs() < 25.0)
        .map(|w| (w[1].to.x - w[0].to.x).hypot(w[1].to.y - w[0].to.y))
        .sum()
}

/// The table of the issue: 20.000 mm with the arc, 7.000 mm with the line
/// and with no lead, at a stepdown of 5 mm. The tower is still cut to the
/// bottom beside its tabs.
#[test]
fn a_second_band_under_the_tab_top_cuts_one_stepdown() {
    for tower_x in [-50.0, -70.0] {
        for lead in [ARC, LINE, Lead::None] {
            for (word, t) in paths(tower_x, 0.0, &tabbed(lead, 12.0)) {
                let label = format!("{word} tower X{tower_x} {lead:?}");
                assert_safe(&label, &t);
                // The two bands leave the same two tabs: about 108 mm of ring,
                // less two windows of the tab width and the tool (15 mm).
                for z in [10.0, 5.0, 0.0] {
                    let cut = cut_at(&t, tower_x, z);
                    assert!((60.0..80.0).contains(&cut), "{label}: the tower is cut {cut:.3} mm long at Z{z}; notes {:?}", t.notes);
                }
            }
        }
    }
}

/// The leads that the second band drops are named.
#[test]
fn the_dropped_leads_of_a_second_band_are_named() {
    for (word, t) in paths(-50.0, 0.0, &tabbed(ARC, 12.0)) {
        for note in [TAB_LEAD_IN, TAB_LEAD_OUT] {
            assert!(t.notes.iter().any(|n| n == note), "{word}: {:?}", t.notes);
        }
    }
}

/// Three bands on one tower: the base has a step at Z 10 and one at Z 15,
/// the two under the tab top at Z 18.
#[test]
fn a_third_band_under_the_tab_top_cuts_one_stepdown() {
    let mut f = stepped(-55.0, 0.0, &[(10.0, 25.0)]);
    let n = f.len();
    f.extend(stepped(0.0, 0.0, &[(20.0, 10.0), (15.0, 15.0), (10.0, 25.0)]));
    let b = [0..n, n..f.len()];
    let top = slice::slice(&f, 25.0 - 1e-3).unwrap();
    for lead in [ARC, LINE, Lead::None] {
        let p = tabbed(lead, 18.0);
        assert_safe(&format!("plain {lead:?}"), &contour_whole_bodies(&top, &f, &b, &p).unwrap());
        let (t, _) = contour_whole_bodies_with_avoid(&top, &f, &b, &p, &far_item(), &mut Ok).unwrap();
        assert_safe(&format!("avoid {lead:?}"), &t);
    }
}

/// A start point on the tower: no deep cut at any place of the start, and
/// each tabbed level starts at the point or a note names the move.
#[test]
fn a_picked_start_on_the_tower_cuts_one_stepdown() {
    for (x, y) in [(-35.0, 0.0), (-50.0, 15.0), (-65.0, 5.0), (-45.0, -15.0)] {
        // An arc or a line lead at a picked start beside tabs is refused by name.
        for lead in [Lead::Perpendicular { length: 4.0 }, Lead::None] {
            let start = vec![PathPick::xy(Point2::new(x, y))];
            let p = ContourParams { picks: PathPicks { start, exit: Vec::new(), tabs: Vec::new() }, ..tabbed(lead, 12.0) };
            for (word, t) in paths(-50.0, 0.0, &p) {
                let label = format!("{word} start ({x}, {y}) {lead:?}");
                assert_safe(&label, &t);
                let moved = t.notes.iter().any(|n| n.starts_with("tabs: the start point"));
                for z in [10.0, 5.0, 0.0] {
                    let at = t.moves.iter().any(|m| (m.to.z - z).abs() < 1e-9 && (m.to.x - x).hypot(m.to.y - y) < 1e-6);
                    assert!(at || moved, "{label}: Z{z} does not start at the point: {:?}", t.notes);
                }
            }
        }
    }
}

/// Stated tab positions (the plain emitter takes them): one tab stands at
/// each, in the two bands, or the operation is refused by name.
#[test]
fn stated_tabs_stand_at_their_positions_in_the_two_bands() {
    let at = [(-50.0, 15.0), (-50.0, -15.0), (0.0, 25.0), (0.0, -25.0), (0.0, 15.0), (0.0, -15.0)];
    let (f, b) = bodies(-50.0, 0.0);
    let top = slice::slice(&f, 25.0 - 1e-3).unwrap();
    for lead in [ARC, Lead::None] {
        for n in [4_usize, 6] {
            let tabs = at[..n].iter().map(|&(x, y)| PathPick::xy(Point2::new(x, y))).collect();
            let picks = PathPicks { start: Vec::new(), exit: Vec::new(), tabs };
            let p = ContourParams { tab_count: n as u32, picks, ..tabbed(lead, 12.0) };
            match contour_whole_bodies(&top, &f, &b, &p) {
                Ok(t) => {
                    assert_safe(&format!("{n} stated {lead:?}"), &t);
                    for &(x, y) in &at[..4] {
                        let near = |m: &&camcraft_motion::cl::Move| m.kind != MoveKind::Rapid && m.to.z < 12.0 - 1e-9 && (m.to.x - x).hypot(m.to.y - y) < 5.0;
                        assert!(!t.moves.iter().any(|m| near(&m)), "{n} stated {lead:?}: a cut ends in the tab at ({x}, {y})");
                    }
                }
                Err(e) => assert!(e.to_string().contains("tab"), "{n} stated {lead:?}: {e}"),
            }
        }
    }
}

/// The sweep of the issue: 4 distances, each transition, 2 lead-in heights,
/// 2 pass links, each with the leads and with none.
fn sweep(lead: Lead) {
    for tower_x in [-45.0, -50.0, -60.0, -70.0] {
        for transition in EACH_ARM {
            for height in [0.0, 4.0] {
                for pass in [Link::Retract, Link::KeepDown] {
                    let p = ContourParams { links: params(height, pass, transition).links, ..tabbed(lead, 12.0) };
                    for (word, t) in paths(tower_x, 0.0, &p) {
                        assert_safe(&format!("{word} X{tower_x} {lead:?} {transition:?} height {height} {pass:?}"), &t);
                    }
                }
            }
        }
    }
}

#[test]
fn no_arc_lead_of_the_sweep_is_deeper_than_one_stepdown() {
    sweep(ARC);
}

#[test]
fn no_linear_lead_of_the_sweep_is_deeper_than_one_stepdown() {
    sweep(LINE);
}

#[test]
fn no_cut_of_the_sweep_without_a_lead_is_deeper_than_one_stepdown() {
    sweep(Lead::None);
}

/// #9257: the lower ring that the second band holds whole stands whole
/// under the tab top: the band above cuts nothing on the same wall, and the
/// note names it. The input is the pre-read of #9007: tower X-45, 4 tabs of
/// 5 mm, tab height 12, no lead. The baseline cut the wall 48.846 mm at
/// Z10 (the band boundary) and named no note that the wall stands there.
#[test]
fn a_lower_ring_held_whole_stands_whole_under_the_tab_top() {
    let p = ContourParams { tab_count: 4, ..tabbed(Lead::None, 12.0) };
    for (word, t) in paths(-45.0, 0.0, &p) {
        let label = format!("{word} X-45 4 tabs");
        assert_safe(&label, &t);
        for z in [10.0, 5.0, 0.0] {
            let cut = cut_at(&t, -45.0, z);
            assert!(cut < 1e-6, "{label}: the tower is cut {cut:.3} mm at Z{z}; notes {:?}", t.notes);
        }
        assert!(t.notes.iter().any(|n| n.contains("leave no cut between them")), "{label}: {:?}", t.notes);
    }
}

/// #9944 review, the near ring: the same tower with a step at Z10, the lower
/// part wider by `s` on each side, so the ring that the band holds whole lies
/// near the upper ring's line but not on it. The held ring went off without a
/// core, `keep_off` never ran, and the upper ring cut the wall down to the
/// band boundary (48.8 mm at Z10 for s = 0.2, 2 and 6). The held ring now
/// gives its whole line as a core; the review measured 0 mm at s = 0.2 and
/// 2 mm, and 6.2 mm at s = 6 mm. #10140 (answer 8251470455, point 2 of the
/// issue as changed): no row gets a low-wall note. At s = 6 the one kept cut
/// is the +X arc, 10.008 mm off the held ring's line with the 10 mm tool: the
/// two tool discs do not touch, so nothing that stands whole is cut there.
#[test]
fn an_upper_ring_near_a_held_ring_does_not_cut_the_wall_to_the_band_boundary() {
    let p = ContourParams { tab_count: 4, ..tabbed(Lead::None, 12.0) };
    for s in [0.2_f64, 2.0, 6.0] {
        let mut f = stepped(-45.0, 0.0, &[(10.0 + s, 10.0), (10.0, 25.0)]);
        let n = f.len();
        f.extend(stepped(0.0, 0.0, &[(20.0, 10.0), (10.0, 25.0)]));
        let b = [0..n, n..f.len()];
        let top = slice::slice(&f, 25.0 - 1e-3).unwrap();
        let rows = [
            ("plain", contour_whole_bodies(&top, &f, &b, &p).unwrap()),
            ("avoid", contour_whole_bodies_with_avoid(&top, &f, &b, &p, &far_item(), &mut Ok).unwrap().0),
        ];
        for (word, t) in rows {
            let label = format!("{word} step {s} X-45 4 tabs");
            assert_safe(&label, &t);
            let cut = cut_at(&t, -45.0, 10.0);
            if s < 6.0 {
                assert!(cut < 1e-6, "{label}: the wall is cut {cut:.3} mm at Z10; notes {:?}", t.notes);
            } else {
                // The review measured 6.2 mm here with the fix (6.24 mm, the +X arc);
                // the defect cut 48.8 mm.
                assert!(cut > 4.0 && cut <= 6.3, "{label}: the wall is cut {cut:.3} mm at Z10; notes {:?}", t.notes);
            }
            assert!(!low_wall(&t), "{label}: a low-wall note; notes {:?}", t.notes);
        }
    }
}

/// True when a note of `t` says that a wall beside a ring held whole is cut
/// low (the #10140 note of round 1 and 2, taken out in round 3).
fn low_wall(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.contains("beside a loop below that stands whole"))
}

/// #10140 pre-read, the far pin: a held ring 77 mm away from the upper ring
/// of the stepped body gives that ring no low-wall note. Its lower ring has
/// its ordinary tabs; the pin's ring (55 mm, less than 4 windows) is held.
/// The second row has the lower ring 3 mm off the upper ring's line, with its
/// ordinary tabs: a ring below that is not held gives no note either.
#[test]
fn a_held_ring_far_away_gives_no_low_wall_note() {
    let p = ContourParams { tab_count: 4, ..tabbed(Lead::None, 12.0) };
    for lower in [30.0, 13.0] {
        let mut f = stepped(0.0, 0.0, &[(lower, 10.0), (10.0, 25.0)]);
        let n = f.len();
        f.extend(stepped(100.0, 0.0, &[(3.0, 25.0)]));
        let b = [0..n, n..f.len()];
        let top = slice::slice(&f, 25.0 - 1e-3).unwrap();
        let rows = [
            ("plain", contour_whole_bodies(&top, &f, &b, &p).unwrap()),
            ("avoid", contour_whole_bodies_with_avoid(&top, &f, &b, &p, &far_item(), &mut Ok).unwrap().0),
        ];
        for (word, t) in rows {
            let label = format!("{word} far pin, lower half {lower}");
            assert_safe(&label, &t);
            assert!(!low_wall(&t), "{label}: a low-wall note; notes {:?}", t.notes);
        }
    }
}

/// A box from Z0 to `top` over `x0..x1` by `y0..y1`.
fn slab([x0, x1, y0, y1]: [f64; 4], top: f64) -> Vec<Triangle> {
    let c = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (lo, hi) = ([c(x0, y0, 0.0), c(x1, y0, 0.0), c(x1, y1, 0.0), c(x0, y1, 0.0)], [c(x0, y0, top), c(x1, y0, top), c(x1, y1, top), c(x0, y1, top)]);
    let mut f = Vec::new();
    let mut quad = |q: [Point3; 4]| f.extend([Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])]);
    quad([lo[0], lo[3], lo[2], lo[1]]);
    quad(hi);
    for i in 0..4 {
        quad([lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]]);
    }
    f
}

/// #10140 second pre-read: a 100 x 30 mm loop whose corner at (-50, -15) lies
/// 2.7 mm (tool-centre lines) off a 6 mm pin that is held whole below the band
/// boundary at Z10 (a stepped body at X150 makes it). `keep_off` holds the arc
/// at the corner off: no feed at the tabbed level Z10 comes within a tool
/// diameter of the pin's line (a tool diameter and a radius of the pin, 15 mm),
/// so the pin's metal stands whole. The round-2 note measured the whole ring
/// and named the corner (-53.506, -18.561), which is not cut.
#[test]
fn a_held_off_corner_beside_a_held_pin_keeps_off_the_pin() {
    let p = ContourParams { tab_count: 4, ..tabbed(Lead::None, 12.0) };
    let mut f = slab([-50.0, 50.0, -15.0, 15.0], 25.0);
    let n = f.len();
    f.extend(slab([-65.0, -59.0, -30.0, -24.0], 25.0));
    let m = f.len();
    f.extend(stepped(150.0, 0.0, &[(20.0, 10.0), (10.0, 25.0)]));
    let b = [0..n, n..m, m..f.len()];
    let top = slice::slice(&f, 25.0 - 1e-3).unwrap();
    let rows = [
        ("plain", contour_whole_bodies(&top, &f, &b, &p).unwrap()),
        ("avoid", contour_whole_bodies_with_avoid(&top, &f, &b, &p, &far_item(), &mut Ok).unwrap().0),
    ];
    for (word, t) in rows {
        let label = format!("{word} held-off corner beside a held pin");
        assert_safe(&label, &t);
        assert!(!low_wall(&t), "{label}: a low-wall note; notes {:?}", t.notes);
        // The distance to the pin's box; the tool-centre line of the pin is 5 mm out.
        let off_pin = |x: f64, y: f64| (-65.0 - x).max(x + 59.0).max(0.0).hypot((-30.0 - y).max(y + 24.0).max(0.0));
        let at_z10 = t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && (m.to.z - 10.0).abs() < 1e-9);
        let near = at_z10.map(|m| (off_pin(m.to.x, m.to.y), m.to.x, m.to.y)).min_by(|a, b| a.0.total_cmp(&b.0));
        assert!(near.is_some(), "{label}: no cut at Z10");
        if let Some((g, x, y)) = near {
            assert!(g >= 15.0 - 0.02, "{label}: a cut at Z10 comes {g:.3} mm near the pin at ({x:.3}, {y:.3})");
        }
    }
}

/// Tab tops on, over and under the levels around the boundary, more tabs,
/// wider tabs, and the other direction.
#[test]
fn no_tab_top_or_tab_count_lets_a_second_band_cut_deeper() {
    for tab_height in [6.0, 10.0, 10.5, 15.0, 18.0, 24.0] {
        for (tab_count, tab_width) in [(1, 5.0), (3, 2.0), (4, 8.0)] {
            for climb in [true, false] {
                for lead in [ARC, Lead::None] {
                    let p = ContourParams { tab_count, tab_width, climb, ..tabbed(lead, tab_height) };
                    for (word, t) in paths(-50.0, 0.0, &p) {
                        assert_safe(&format!("{word} height {tab_height} {tab_count} x {tab_width} climb {climb} {lead:?}"), &t);
                    }
                }
            }
        }
    }
}
