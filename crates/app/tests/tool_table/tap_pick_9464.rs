//! #9464: a tap whose pitch is not set is no pick for a tapped hole, also
//! beside a tap that can cut it.
//! Provenance: our own test over a made-up table.

use camcraft_app::commands::{History, ImportTools};
use camcraft_app::drilling::{HoleGroup, HoleType};
use camcraft_app::operation::{HoleOpKind, pick_tool_for_hole_group};
use camcraft_app::tool_table::parse_import_for;
use camcraft_app::world::new_world;
use std::path::Path;

#[test]
fn a_tap_without_a_pitch_is_not_picked_for_a_tapped_hole() {
    let world = new_world();
    let mut history = History::default();
    let csv = "Mill Tool Table,x - v1,This must be the first row - do not edit\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\n\
1,A M6 tap,0,6,0,0,0\n";
    let mut import = |set_pitch: bool| {
        let (_, mut rows) = parse_import_for(&world, csv, Path::new("t.csv"), None, None).expect("the table");
        if set_pitch {
            rows[0].name = "B M6 tap".into();
            rows[0].tool.pitch = 1.0;
            rows[0].number = None;
        }
        history.execute(&world, ImportTools::new(&world, rows).expect("import"));
    };
    // As wide as the tap itself: with no pitch, its core is its diameter.
    let group = |diameter: f64| HoleGroup { diameter, hole_type: HoleType::Tapped, holes: Vec::new() };
    let pick = |diameter: f64| pick_tool_for_hole_group(&world, &group(diameter), HoleOpKind::Tap);
    import(false);
    assert_eq!(pick(6.0), None);
    import(true);
    assert_eq!(pick(5.0).as_deref(), Some("B M6 tap"));
}
