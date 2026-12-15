//! A Slot as wide as the tool (#5784): no certified area, so a Ramp or
//! Helix entry falls back to the axial dive, and each dive is named.
//! Provenance: our own entry law design notes (#5784); no outside source.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d.

use super::machining2d::sp;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::machining2d::{is_stand_in_dive, slot, SlotParams, STAND_IN_DIVE_NOTE};

#[test]
fn slot_full_width_admits_no_arm_and_says_so() {
    // sp() is the full-width channel: h = 0, a line, no area a descent
    // could stand in. The law substitutes the axial dive it always
    // posted - byte for byte - and names it: each dive, and (#5784) the
    // stand-in dive marker that Verify turns into one warning.
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(40.0, 0.0));
    let base = slot(a, b, &sp()).expect("valid");
    assert!(base.notes.is_empty(), "Plunge default says nothing: {:?}", base.notes);
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        let t = slot(a, b, &SlotParams { entry, ..sp() }).expect("valid");
        assert!(
            t.notes[0].contains("no room the descent could stand in"),
            "refused without naming it: {:?}",
            t.notes
        );
        let dives = t.notes.iter().filter(|n| is_stand_in_dive(n)).count();
        assert!(dives >= 1, "{entry:?}: each dive is named: {:?}", t.notes);
        assert!(
            t.notes.iter().any(|n| n == STAND_IN_DIVE_NOTE),
            "{entry:?}: marked for the stand-in dive warning: {:?}",
            t.notes
        );
        assert_eq!(t.moves, base.moves, "{entry:?} in a channelless slot must post the old dive");
    }
}
