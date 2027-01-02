//! #9464: what the PathPilot reader makes of a tap row and of a tap drill
//! row, and what it says of the pitch and the hand.
//! Provenance: our own tests over made-up descriptions.

use super::pathpilot_rows::{export, row, row_of};
use camcraft_tools::tools::{Tool, ToolKind};

#[test]
fn a_tap_row_says_that_its_pitch_is_not_set_and_goes_back_out() {
    let tap = row("M12 tap");
    assert_eq!((tap.tool.kind, tap.tool.pitch), (ToolKind::Tap, 0.0));
    assert!(tap.notes.len() == 1 && tap.notes[0].contains("pitch"), "{:?}", tap.notes);
    assert!(export("M12 tap", &tap.tool).is_ok(), "the table states no pitch, and the tool has none");
    assert!(export("M12 tap", &Tool { pitch: 1.75, ..tap.tool }).is_err(), "a stated pitch does not fit the table");
    for desc in ["12 mm endmill", "12 mm drill", "thread mill M16"] {
        assert_eq!(row(desc).notes, Vec::<String>::new(), "{desc}");
    }
}

#[test]
fn the_name_of_a_tap_gives_its_hand_or_says_that_it_does_not() {
    use camcraft_tools::thread_hand::ThreadHand::{Left, Right};
    let (left, unread) = ("it is a left-hand tap", "states no thread hand that the reader knows: it is taken as right-hand");
    for (hand, said, names) in [
        (
            Right,
            "",
            vec![
                "M6 RH tap", "M6x1RH tap", "M6 R.H. tap", "M6 right hand tap", "M6 right-handed tap", "tap M6 righthand", "M6 R-hand tap",
            ],
        ),
        (
            Left,
            left,
            vec![
                "M6 LH tap", "LH M6 tap", "tap M6x1-LH", "tap M6x1LH", "1/4-20 L.H. tap", "M6 left hand tap", "tap, Left-Hand, M6",
                "M6 left handed tap", "M6 lefthand tap", "M9 tap L-hand", "M9 tap l.hand", "M9 tap lhand", "M9 tap lft hand",
                "M9 tap LEFTH",
            ],
        ),
        (
            Right,
            unread,
            vec![
                // Nothing of a hand, or words that the reader does not know.
                "M6 tap", "M9 tap links", "M9 tap linksdraaiend", "M9 tap a gauche", "M9 tap izquierda", "M9 tap sinistro",
                "M6 reverse tap", "M6 tap CCW", "M6 tap left", "M6 tap lft",
                // The hand of the flutes, both hands, or a "not".
                "M6 tap LH spiral", "M6 left hand helix tap", "M6 spiral LH tap", "M6 left hand flutes tap", "M6 RH spiral flute tap",
                "M6 tap RH or LH", "M6 tap LH, right hand spindle", "M6 tap LH, right", "M6 tap RH, left", "M6 tap, not LH",
                "M6 LH tap, not RH", "M6LHtap RH tap",
            ],
        ),
    ] {
        for desc in names {
            let e = row(desc);
            assert_eq!((e.tool.kind, e.tool.thread_hand), (ToolKind::Tap, hand), "{desc}");
            assert!(e.notes.len() == 1 && e.notes[0].contains("set the pitch"), "{desc}: {:?}", e.notes);
            assert!(e.notes[0].contains(said) && (!said.is_empty() || !e.notes[0].contains("hand")), "{desc}: {:?}", e.notes);
            assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
        }
    }
    // A thread mill keeps the hand that the reader always gave it.
    assert_eq!(row("M16 LH thread mill").tool.thread_hand, Right);
}

/// Each name with the diameter of its row in mm. A drill read as a tap cuts
/// nothing, and a tap read as a drill breaks in the hole.
#[test]
fn a_tap_drill_is_a_drill_and_a_tap_is_a_tap() {
    use ToolKind::{Drill, EndMill, Tap, Taper};
    for (desc, diameter, kind) in [
        ("3.3 tap drill", 3.3, Drill),
        ("tap drill M4", 3.3, Drill),
        ("M4 tap drill", 3.3, Drill),
        ("M24x1 tap drill", 23.0, Drill),
        ("M4 form tap drill", 3.7, Drill),
        ("tap-drill 3.3", 3.3, Drill),
        ("tap size drill 5.0", 5.0, Drill),
        ("tap pilot drill", 5.0, Drill),
        ("drill for M4 tap", 3.3, Drill),
        ("pilot drill for tap", 3.3, Drill),
        ("#7 drill for 1/4-20 tap", 5.105, Drill),
        ("10-24 tap drill", 3.797, Drill),
        ("#10-24 tap drill", 3.797, Drill),
        ("drill before M4 tap", 3.3, Drill),
        ("tapping drill", 3.3, Drill),
        ("tapping drill M4", 3.3, Drill),
        ("tapered drill", 3.3, Drill),
        ("M4 tap", 4.0, Tap),
        ("tap 10-24", 4.826, Tap),
        ("1/4-20 tap", 6.35, Tap),
        ("tap M4, drill 3.3", 4.0, Tap),
        ("M4 tap (drill 3.3)", 4.0, Tap),
        ("M4 tap for drill press", 4.0, Tap),
        // As wide as its thread, or a tool that drills and taps.
        ("M4 tap drill 3.3", 4.0, Tap),
        ("drill tap M4", 4.0, Tap),
        ("drill/tap 1/4-20", 6.35, Tap),
        ("tap, drill 5.0", 6.0, Tap),
        ("10-24 tap drill", 4.826, Tap),
        ("1/4-20 tap drill", 6.35, Tap),
        ("combination drill tap M4", 3.3, Tap),
        ("combi drill tap M6", 5.0, Tap),
        ("combi tap drill M6", 5.0, Tap),
        ("kombi tap drill M6", 5.0, Tap),
        ("M6 drill & tap", 5.0, Tap),
        ("M6 drill-tap", 5.0, Tap),
        ("M6 drill tap", 5.0, Tap),
        ("M6 tap & drill", 5.0, Tap),
        ("5.1 drill (1/4-20 tap)", 5.105, Tap),
        ("3.3 drill M4 tap", 3.3, Tap),
        ("helicoil tap drill M6", 6.3, Tap),
        ("tap/drill combo", 4.0, Tap),
        ("drill tap", 4.0, Tap),
        ("taper", 6.0, EndMill),
        ("tapered end mill", 6.0, EndMill),
        ("tapered engraver", 6.0, Taper),
    ] {
        let e = row_of(desc, diameter);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert_eq!(!e.notes.is_empty(), kind == Tap, "{desc}: {:?}", e.notes);
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
}
