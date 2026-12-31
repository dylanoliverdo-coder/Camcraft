//! #8835: a Helix transition under a different first entry goes down in a
//! column that no level opened. Its helix dropped two stepdowns in one
//! turn, with a "Do not touch" item and without one, and beside an item
//! its link to the lead-in fed across the uncut core at depth.
//!
//! The sweep over all places has plunge height 0. The two pins of the review
//! of #8859 have a plunge height too.
//!
//! Provenance: the input of issue #8835, our own test; no vendor material.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour, contour_avoid};

use super::{STEP, assert_safe, fault, item, params, places, square};

const LINEAR: Lead = Lead::Linear { length: 3.0 };
const LEADS: [Lead; 3] = [Lead::None, LINEAR, Lead::Arc { radius: 2.0 }];
/// The first entries that do not open the helix's column.
const FIRST: [Entry3D; 3] = [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc];

fn helix_after(entry: Entry3D, lead: Lead, level: Link, radius: f64) -> ContourParams {
    let mut p = params(entry, lead, level);
    p.links.transition = Some(Entry3D::Helix);
    p.links.approach.plunge_height = 0.0;
    p.helix_radius = radius;
    p
}

/// The arcs that go down, each half a turn: their drops.
fn half_turns(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.arc.is_some_and(|a| a.plane.is_xy()) && m.to.z < m.from.z).map(|m| m.from.z - m.to.z).collect()
}

#[test]
fn a_helix_transition_beside_an_item_cuts_one_stepdown() {
    for entry in FIRST {
        for lead in LEADS {
            let p = helix_after(entry, lead, Link::Clearance, 10.0);
            let t = contour_avoid(&square(20.0), &p, &item(-8.0, -10.0, -5.0)).expect("the input of issue #8835");
            assert_safe(&t, STEP, &format!("{entry:?}, {lead:?}"));
            assert!(!half_turns(&t).is_empty(), "{entry:?}, {lead:?}: the transition is still a helix");
        }
    }
}

/// The same fault with no item: each radius, each level link, a third
/// level, a plunge height, and a stated pitch over the stepdown.
#[test]
fn a_helix_transition_with_no_item_cuts_one_stepdown() {
    for entry in FIRST {
        for lead in LEADS {
            for radius in [3.0, 6.0, 10.0, 14.0] {
                for (level, bottom, plunge_height, pitch) in [
                    (Link::Clearance, -8.0, 0.0, 0.0),
                    (Link::Retract, -12.0, 3.0, 0.0),
                    (Link::Clearance, -10.0, 1.0, 7.0),
                ] {
                    let mut p = helix_after(entry, lead, level, radius);
                    p.bottom_z = bottom;
                    p.links.approach.plunge_height = plunge_height;
                    p.links.helix_pitch = pitch;
                    let t = contour(&square(20.0), &p).expect("no item");
                    let what = format!("{entry:?}, {lead:?}, radius {radius}, {level:?}, bottom {bottom}");
                    assert_safe(&t, STEP, &what);
                    assert!(!half_turns(&t).is_empty(), "{what}: the transition is still a helix");
                }
            }
        }
    }
}

/// A pitch that is less than the stepdown is flown as it is stated.
#[test]
fn a_stated_pitch_under_the_stepdown_is_kept() {
    let mut p = helix_after(Entry3D::Ramp, LINEAR, Link::Clearance, 10.0);
    p.links.helix_pitch = 2.0;
    let t = contour(&square(20.0), &p).expect("no item");
    // From the top of the material to Z-8: four turns of 2 mm.
    let drops = half_turns(&t);
    assert_eq!(drops.len(), 8, "{drops:?}");
    assert!(drops.iter().all(|d| (d - 1.0).abs() < 1e-6), "{drops:?}");
}

/// The box at (-2, -13) moves a small orbit off the lead-in: the link at
/// depth cut 8 mm though the helix is steep enough by itself.
#[test]
fn the_link_from_a_new_orbit_to_the_lead_in_cuts_one_stepdown() {
    for radius in [1.0, 3.0] {
        let p = helix_after(Entry3D::Ramp, LINEAR, Link::Clearance, radius);
        let t = contour_avoid(&square(20.0), &p, &item(-2.0, -13.0, -5.0)).expect("a small orbit beside the box");
        assert_safe(&t, STEP, &format!("radius {radius}"));
    }
}

/// The review of #8859: with the box at these places the plain helix leaves
/// its link within one stepdown. Extra passes there cut deeper than `main`
/// (4.625 and 4.800 mm, the sloped floor of #8658) or only added moves
/// beside the box.
#[test]
fn a_helix_transition_with_a_shallow_link_gets_no_extra_pass() {
    let arc = Lead::Arc { radius: 2.0 };
    for entry in FIRST {
        for level in [Link::Clearance, Link::Retract] {
            for (lead, plunge_height, bottom, top, x, y) in
                [(arc, 1.0, -8.0, -5.0, -5.0, -7.0), (arc, 1.0, -8.0, -5.0, -2.0, -7.0), (LINEAR, 0.0, -12.0, -9.0, -8.0, -19.0)]
            {
                let mut p = helix_after(entry, lead, level, 3.0);
                p.bottom_z = bottom;
                p.links.approach.plunge_height = plunge_height;
                let t = contour_avoid(&square(20.0), &p, &item(x, y, top)).expect("a small orbit beside the box");
                let what = format!("{entry:?}, {level:?}, box ({x}, {y})");
                assert_safe(&t, STEP, &what);
                assert!(!t.notes.iter().any(|n| n.contains("the helix onto Z -8.000")), "{what}: {:?}", t.notes);
            }
        }
    }
}

/// An extra pass dropped up to 7 mm in one turn with a plunge height, and the
/// next turn cut over its steep floor: 5.3 mm on the second level, where the
/// link is deep, and 5.8 mm on the third, where the ring starts at a new
/// place.
#[test]
fn an_extra_pass_of_a_helix_transition_leaves_no_steep_floor() {
    for entry in FIRST {
        for (climb, bottom, top, level) in [(false, -8.0, -2.0, "Z -8.000"), (true, -12.0, -9.0, "Z -12.000")] {
            let mut p = helix_after(entry, Lead::Arc { radius: 2.0 }, Link::Clearance, 10.0);
            p.climb = climb;
            p.bottom_z = bottom;
            p.links.approach.plunge_height = 2.0;
            p.links.approach.lead_height = 2.0;
            p.links.helix_pitch = 7.0;
            let t = contour_avoid(&square(20.0), &p, &item(-8.0, -13.0, top)).expect("a moved orbit");
            assert_safe(&t, STEP, &format!("{entry:?}, bottom {bottom}"));
            let stepped = t.notes.iter().any(|n| n.contains(level) && n.contains("one stepdown at a time"));
            assert!(stepped, "{entry:?}: extra passes onto {level}: {:?}", t.notes);
        }
    }
}

#[test]
fn an_item_anywhere_leaves_a_helix_transition_within_one_stepdown() {
    let run = |entry, radius, level| {
        let p = helix_after(entry, LINEAR, level, radius);
        let bad = |(x, y)| fault(&contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place"), STEP).map(|why| format!("({x}, {y}): {why}"));
        places().filter_map(bad).collect::<Vec<_>>()
    };
    std::thread::scope(|s| {
        let cases = [(1.0, Link::Clearance), (10.0, Link::Clearance), (6.0, Link::Retract)];
        let runs: Vec<_> = FIRST
            .into_iter()
            .flat_map(|e| cases.map(|(r, l)| (e, r, l)))
            .map(|(e, r, l)| (e, r, l, s.spawn(move || run(e, r, l))))
            .collect();
        for (e, r, l, h) in runs {
            let bad = h.join().expect("the sweep ran");
            assert!(bad.is_empty(), "{e:?}, radius {r}, {l:?}: {bad:?}");
        }
    });
}
