//! Pins for the bore cycle's doors: a boring tool that will not enter the hole, and a stepped hole a bore would machine through. Split from `tests.rs` along the bore-door seam (#987 source budget); structure only.
//!
//! Provenance: public machine-tool handbook boring practice, as
//! [`super`] cites it; the checks are our own.

use crate::tools::ToolKind;

use super::tests::{drill_tool, hole, params};
use super::*;

#[test]
fn bore_door_refuses_a_tool_that_will_not_enter() {
    let mut tool = drill_tool(8.0); // the slide's full cutting dia.
    tool.kind = ToolKind::Bore;
    let wall = [hole((10.0, 10.0), 3.0, 10.0, 4.0, false)]; // a dia. 6 hole
    let e = drill(&params(&tool, &wall)).unwrap_err();
    assert!(format!("{e:?}").contains("will not enter"), "{e:?}");
    // Inside the FIT_TOL band is snap noise, not a wrong tool: silent.
    let snug = [hole((10.0, 10.0), 3.9995, 10.0, 4.0, false)];
    assert!(drill(&params(&tool, &snug)).is_ok(), "the fit band stays silent");
    // Auto routes a Bore-kind tool to the same cycle, so the door reads
    // the answer, not just the user's word.
    let mut p = params(&tool, &wall);
    p.cycle = CycleChoice::Auto;
    assert!(drill(&p).is_err(), "the Auto answer reads the tool; the door reads the answer");
}

#[test]
fn bore_refuses_a_stepped_hole_a_drill_does_not() {
    // A folded counterbore: the narrow record hides a real ring, and a
    // bore cycle would machine the bore through and miss it - refused
    // by name, per the Prime Directive's unfinished over silently-wrong.
    let mut tool = drill_tool(8.0);
    tool.kind = ToolKind::Bore;
    let counter = [Hole {
        stepped: true,
        ..hole((10.0, 10.0), 4.0, 10.0, 2.0, false)
    }];
    let e = drill(&params(&tool, &counter)).unwrap_err();
    assert!(format!("{e:?}").contains("counterbore"), "{e:?}");
    // The very same hole list drills honest: the ring is another
    // operation's promise (recognize.rs's merge law, M5.0 words).
    let emt = drill_tool(8.0);
    assert!(drill(&params(&emt, &counter)).is_ok(), "a drill cycle owes nothing to the ring");
}
