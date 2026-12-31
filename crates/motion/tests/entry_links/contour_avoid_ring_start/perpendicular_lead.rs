//! #8870: with a Perpendicular lead of 3 mm or more, a wide helix cannot
//! close on the lead-in's start. A Helix transition into a new column then
//! went down to its level at once and fed from the orbit to the lead-in at
//! full depth, across core that no level cut: 8.0 mm with a 4 mm stepdown.
//! There is no "Do not touch" item.
//!
//! Provenance: the input of issue #8870, our own test; no vendor material.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour};

use super::{STEP, assert_safe, deepest, params, square};

/// The first entries that do not open the helix's column.
const FIRST: [Entry3D; 3] = [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc];

fn helix_after(entry: Entry3D, length: f64, radius: f64) -> ContourParams {
    let mut p = params(entry, Lead::Perpendicular { length }, Link::Clearance);
    p.links.transition = Some(Entry3D::Helix);
    p.links.approach.plunge_height = 0.0;
    p.helix_radius = radius;
    p
}

const STEPPED: &str = "the link from the helix";

#[test]
fn the_link_from_a_helix_transition_to_a_perpendicular_lead_cuts_one_stepdown() {
    for entry in FIRST {
        for length in [3.0, 5.0] {
            let t = contour(&square(20.0), &helix_after(entry, length, 10.0)).expect("the input of issue #8870");
            let what = format!("{entry:?}, Perpendicular {length}");
            assert_safe(&t, STEP, &what);
            assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "{what}: the transition is still a helix");
            assert!(t.notes.iter().any(|n| n.contains(STEPPED)), "{what}: the extra cut is named: {:?}", t.notes);
        }
    }
}

/// The matrix of the issue, with each level link, a third level, a stated
/// pitch and conventional milling.
#[test]
fn a_perpendicular_lead_of_any_length_leaves_a_helix_transition_within_one_stepdown() {
    let mut bad = Vec::new();
    for entry in FIRST {
        for length in [1.0, 3.0, 5.0, 8.0] {
            for radius in [1.0, 3.0, 6.0, 10.0, 14.0] {
                for (level, bottom, plunge_height, pitch, climb) in [
                    (Link::Clearance, -8.0, 0.0, 0.0, true),
                    (Link::Clearance, -8.0, 1.0, 0.0, false),
                    (Link::Retract, -12.0, 0.0, 3.0, true),
                    (Link::Retract, -12.0, 1.0, 7.0, true),
                    (Link::Clearance, -10.0, 3.0, 0.0, true),
                ] {
                    let mut p = helix_after(entry, length, radius);
                    p.links.level = level;
                    p.bottom_z = bottom;
                    p.links.approach.plunge_height = plunge_height;
                    p.links.helix_pitch = pitch;
                    p.climb = climb;
                    let t = contour(&square(20.0), &p).expect("no item");
                    let [(feed, k), (rapid, _)] = deepest(&t);
                    if feed > STEP + 1e-6 || rapid > 1e-6 || !t.is_chained() {
                        bad.push(format!(
                            "{entry:?} L{length} r{radius} {level:?} {bottom} ph{plunge_height} pitch{pitch}: feed {feed:.3} (move {k} {:?} -> {:?}), rapid {rapid:.3}",
                            t.moves[k].from, t.moves[k].to
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} of 300:\n{}", bad.len(), bad.join("\n"));
}

/// A helix that closes on the lead-in's start has no link, and a later
/// level's column is open: neither gets a cut that it does not need.
#[test]
fn a_helix_with_no_link_or_in_an_opened_column_gets_no_extra_cut() {
    let small = contour(&square(20.0), &helix_after(Entry3D::Ramp, 3.0, 1.0)).expect("a small helix");
    assert!(!small.notes.iter().any(|n| n.contains(STEPPED)), "{:?}", small.notes);
    let first = contour(&square(20.0), &helix_after(Entry3D::Helix, 3.0, 10.0)).expect("a Helix entry");
    assert_safe(&first, STEP, "a Helix entry");
    assert!(!first.notes.iter().any(|n| n.contains(STEPPED)), "{:?}", first.notes);
}
