//! A Slot as wide as the tool. A Helix has no orbit on the centreline, so
//! it falls back to the axial dive and each dive is named (#5784). A Ramp
//! walks that centreline (#7114).
//! Provenance: our own entry law (#5784, #7114); no outside source.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d.

use super::machining2d::sp;
use camcraft_motion::approach::RAMP_ENTRY_REFUSAL;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::machining2d::{is_stand_in_dive, slot, SlotParams, STAND_IN_DIVE_NOTE};

#[test]
fn slot_full_width_admits_no_arm_and_says_so() {
    // sp() is the full-width channel: h = 0, a line. A helix has no area
    // to orbit in, so the law substitutes the axial dive it always posted
    // and names it (#5784). A ramp is a different law (#7114).
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(40.0, 0.0));
    let base = slot(a, b, &sp()).expect("valid");
    assert!(base.notes.is_empty(), "Plunge default says nothing: {:?}", base.notes);
    let t = slot(a, b, &SlotParams { entry: Entry3D::Helix, ..sp() }).expect("valid");
    assert!(
        t.notes[0].contains("no room the descent could stand in"),
        "refused without naming it: {:?}",
        t.notes
    );
    let dives = t.notes.iter().filter(|n| is_stand_in_dive(n)).count();
    assert!(dives >= 1, "each dive is named: {:?}", t.notes);
    assert!(
        t.notes.iter().any(|n| n == STAND_IN_DIVE_NOTE),
        "marked for the stand-in dive warning: {:?}",
        t.notes
    );
    assert_eq!(t.moves, base.moves, "Helix in a channelless slot must post the old dive");
}

/// #7114: a closed slot as wide as the tool still has a centreline. A Ramp
/// walks that line (one chord, or a zig-zag at the ramp angle). It does not
/// dive, and a shallower angle is the same ramp, not the same refusal.
#[test]
fn slot_full_width_ramp_walks_the_centreline() {
    let (a, b) = (Point2::new(-36.195, -2.54), Point2::new(-17.145, -2.54));
    let mut p = sp();
    p.tool_diameter = 6.35;
    p.width = 6.35;
    p.top_z = 0.0;
    p.bottom_z = -2.54;
    p.stepdown = 1.27;
    p.entry = Entry3D::Ramp;
    assert_centreline_ramp("default angle", a, b, &p);
    p.links.approach.ramp_angle = 1.0;
    assert_centreline_ramp("1 deg", a, b, &p);
}

/// The slot of the test above at an angle to both axes, where a point on
/// the centreline is off it by the rounding of the move lattice (1e-6 mm).
/// That rounding must not turn the ramp into a dive. Both cut directions.
#[test]
fn slot_full_width_ramp_walks_an_oblique_centreline() {
    let (a, b) = (Point2::new(-36.195, -2.54), Point2::new(-20.013, 7.513));
    for climb in [true, false] {
        for ramp_angle in [0.0, 1.0] {
            let mut p = SlotParams { tool_diameter: 6.35, width: 6.35, top_z: 0.0, bottom_z: -2.54, stepdown: 1.27, climb, ..sp() };
            p.entry = Entry3D::Ramp;
            p.links.approach.ramp_angle = ramp_angle;
            assert_centreline_ramp(&format!("oblique, climb {climb}, {ramp_angle} deg"), a, b, &p);
        }
    }
}

/// A centreline too short for the ramp angle in the leg limit: refused by
/// name, as a pocket is (#5612). It is not an axial dive into the stock.
#[test]
fn slot_full_width_too_short_for_its_ramp_is_refused_by_name() {
    let p = SlotParams { entry: Entry3D::Ramp, ..sp() };
    let err = slot(Point2::new(0.0, 0.0), Point2::new(0.1, 0.0), &p).expect_err("0.1 mm of centreline");
    assert!(format!("{err:?}").contains(RAMP_ENTRY_REFUSAL), "{err:?}");
}

fn assert_centreline_ramp(case: &str, a: Point2, b: Point2, p: &SlotParams) {
    let t = slot(a, b, p).unwrap_or_else(|e| panic!("{case}: {e}"));
    assert!(
        t.notes.iter().all(|n| !n.contains("no room") && !is_stand_in_dive(n) && n != STAND_IN_DIVE_NOTE),
        "{case}: a full-width ramp stays a ramp: {:?}",
        t.notes
    );
    let ramp = t.moves.iter().any(|m| {
        m.kind == MoveKind::Feed
            && (m.from.z - m.to.z).abs() > 1e-9
            && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6
    });
    assert!(ramp, "{case}: the entry must descend along the centreline, not straight down");
    assert!(
        t.moves.iter().all(|m| m.kind != MoveKind::Plunge),
        "{case}: no axial plunge: {:?}",
        t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect::<Vec<_>>()
    );
    let len = (b.x - a.x).hypot(b.y - a.y);
    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
    for m in &t.moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for q in [m.from, m.to] {
            let (dx, dy) = (q.x - a.x, q.y - a.y);
            let (along, off) = (dx * ux + dy * uy, dy * ux - dx * uy);
            let inside = off.abs() <= 1e-6 && (-1e-6..=len + 1e-6).contains(&along);
            assert!(inside, "{case}: a cutting move left the centreline: {q:?}");
        }
    }
}
