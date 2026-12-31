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
use camcraft_motion::geometry::slice;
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
/// 2 mm, and 6.2 mm at s = 6 mm.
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
                // The review measured 6.2 mm here with the fix; the defect cut 48.8 mm.
                assert!((4.0..8.0).contains(&cut), "{label}: the wall is cut {cut:.3} mm at Z10; notes {:?}", t.notes);
            }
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
