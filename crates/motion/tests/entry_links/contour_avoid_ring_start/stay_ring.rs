//! #9096: an inside 2D Contour with Blend turns that stays down between
//! levels (level link Keep down) beside a low "Do not touch" box near a
//! corner. From the level that the box stands in, another blend fits at that
//! corner, so the ring runs over stock that no level above cut. It cut all of
//! it at once: 8 mm at a stepdown of 4 mm, and no note named it.
//!
//! Gate map (#9096): covers camcraft_motion::machining2d
//! (contour_avoid_stay, contour_avoid_emit).
//! Provenance: the inputs of issue #9096, our own test; no vendor material.

use super::*;

const NOTE: &str = "the ring runs beside 'Do not touch' over stock that no level above cut";

fn pocket(entry: Entry3D, climb: bool, blend_turns: bool) -> ContourParams {
    ContourParams { climb, blend_turns, bottom_z: -10.0, ..params(entry, LEAD, Link::KeepDown) }
}

fn cut(p: &ContourParams, (x, y): (f64, f64), top: f64) -> Toolpath {
    contour_avoid(&square(20.0), p, &item(x, y, top)).expect("a path beside the box")
}

fn named(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.contains(NOTE))
}

/// The deepest feed over one point of the plan, with no grid: each feed
/// before it that passes within a tool radius opens the stock there.
fn deepest_at(t: &Toolpath, x: f64, y: f64) -> f64 {
    let (mut floor, mut worst) = (0.0_f64, 0.0_f64);
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let over = samples(m).iter().filter(|q| (q.x - x).hypot(q.y - y) < R).map(|q| q.z).fold(f64::INFINITY, f64::min);
        if over < floor {
            worst = worst.max(floor - over);
            floor = over;
        }
    }
    worst
}

/// The simple job of the issue, at the corner that it cut 5.467 mm deep.
#[test]
fn a_ring_with_another_corner_blend_cuts_one_stepdown() {
    for (climb, x, y) in [(false, 18.055, 18.475), (true, 19.086, 17.586)] {
        for place in [(8.7, 9.4), (8.8, 9.3)] {
            let t = cut(&pocket(Entry3D::Ramp, climb, true), place, -5.0);
            let deep = deepest_at(&t, x, y);
            assert!(deep <= STEP + 0.05, "climb {climb}, box {place:?}: {deep:.3} mm at ({x}, {y})");
            assert!(named(&t), "climb {climb}, box {place:?}: the reason is named: {:?}", t.notes);
            // The retract and the new entry too: no rapid in stock.
            assert_safe(&t, STEP, &format!("climb {climb}, box {place:?}"));
        }
    }
}

/// The first job of the issue: 8 mm at (15.364, 19.849), on the third side
/// of the second level.
#[test]
fn a_ring_after_an_arc_transition_cuts_one_stepdown_at_the_corner() {
    let mut p = pocket(Entry3D::Helix, false, true);
    p.links.transition = Some(Entry3D::Arc);
    p.links.approach.lead_out = Some(Lead::Arc { radius: 6.0 });
    (p.links.approach.overlap, p.links.approach.lead_height, p.links.approach.plunge_height) = (3.0, 2.0, 0.0);
    let t = cut(&p, (9.419, 9.279), -7.0);
    let deep = deepest_at(&t, 15.364, 19.849);
    assert!(deep <= STEP + 0.05, "{deep:.3} mm");
    assert!(named(&t), "the reason is named: {:?}", t.notes);
    assert_safe(&t, STEP, "Arc transition");
}

/// Where each level runs on one line the tool still stays down: with sharp
/// corners, and with blends beside a box that is far from each corner.
#[test]
fn a_ring_that_keeps_its_line_still_stays_down() {
    for entry in ENTRIES {
        for climb in [true, false] {
            for (blend, place) in [(false, (8.7, 9.4)), (true, (-2.0, -2.0))] {
                let t = cut(&pocket(entry, climb, blend), place, -5.0);
                assert!(!named(&t), "{entry:?}, climb {climb}, blend {blend}: {:?}", t.notes);
            }
            // No new lift: as many rapids as with no box.
            let p = pocket(entry, climb, true);
            let rapids = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
            let free = contour(&square(20.0), &p).expect("no item");
            let far = cut(&p, (-2.0, -2.0), -5.0);
            assert_eq!(rapids(&far), rapids(&free), "{entry:?}, climb {climb}: {:?}", far.notes);
        }
    }
}
