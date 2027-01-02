//! Tests of the wording in `warning_text`. Provenance: our own names for the verify laws.

use super::*;
use crate::verify::InTheWay;

/// #9847: a way up that cannot be read does not ask for a larger clearance
/// height, which does not help. It names what does.
#[test]
fn a_way_up_that_is_not_read_names_its_own_way_out() {
    let read = |what, raise_clears| Warning::TiltedRetract { at: 7, what, tilt_deg: 120.0, raise_clears }.to_string();
    let text = |what| read(what, false);
    for what in [InTheWay::Part, InTheWay::Stock, InTheWay::Fixture] {
        assert!(read(what, true).ends_with(": raise the clearance height, so that the tool goes further out along its axis first"), "{what:?}");
        let no_way = ": a clearance height that is larger by the size of the work does not clear it, so end the operation at a smaller head angle, or turn the part with a table";
        assert!(text(what).ends_with(no_way), "{what:?}");
    }
    assert_eq!(
        text(InTheWay::NotJudged),
        "the Z retract after move 7 goes straight up with the head still at 120.0 degrees, and it cannot be judged, because the \
         tool, the part, the stock or a fixture cannot be read: check them, then generate again"
    );
    assert_eq!(
        text(InTheWay::PoseNotRead),
        "the Z retract after move 7 goes straight up while the head still leans, and it cannot be judged, because the machine \
         does not say in full what its rotaries turn: load the machine again, or correct its machine file"
    );
    assert_eq!(
        text(InTheWay::LineNotRead),
        "the Z retract after move 7 goes straight up while the head still leans, and it cannot be judged, because this check does \
         not read the line that the table of this machine turns about: give the operation a direction that the head reaches with the \
         table at 0"
    );
}

/// #6716: where a law reads the spot and the shortfall, the finding
/// names them - the point on the standing material, the depth the
/// flute's reach ends short, and the fix. Where it does not (an axial
/// law, a cache saved before #6716), the text is the bare one, byte
/// for byte - the pane's and the post's exact-string pins rest on it.
#[test]
fn the_named_finding_names_the_spot_the_cause_and_the_fix() {
    let bare = Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }.to_string();
    assert_eq!(bare, "shank/holder at move 1 collides with the uncut stock");
    let bare_part = Warning::ShankHit { at: 1, part: true, point: None, short_mm: 0.0 }.to_string();
    assert_eq!(bare_part, "shank/holder at move 1 collides with the part or an island");
    let named = Warning::ShankHit { at: 4, part: false, point: Some([1.0, 2.0, 3.0]), short_mm: 0.132 }.to_string();
    assert!(named.contains("at X1.000 Y2.000 Z3.000"), "{named}");
    assert!(named.contains("0.132 mm short of the standing stock"), "{named}");
    assert!(named.contains("rough it below flute reach first, or use a tool with a longer flute"), "{named}");
    let on_part = Warning::ShankHit { at: 4, part: true, point: Some([0.0, 0.0, 0.0]), short_mm: 2.5 }.to_string();
    assert!(on_part.contains("part or an island"), "{on_part}");
    assert!(on_part.contains("2.500 mm short of the part"), "{on_part}");
    assert!(on_part.contains("use a tool with a longer flute, or cut less deep"), "{on_part}");
}
