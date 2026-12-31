//! #7077: the setup sheet names a stated tool-change call and stays
//! byte-quiet when the machine states none.
//! Provenance: our own sheet text.
//!
//! Gate map (M4.4): covers app::setup_sheet, app::machine (change_call).

use camcraft_app::machine::{self, ChangeCall, Machine};
use camcraft_app::setup_sheet;
use camcraft_app::world::new_world;

#[test]
fn the_sheet_names_a_stated_tool_change_call_and_stays_quiet_when_unstated() {
    let world = new_world();
    machine::set(
        &world,
        "builder.mch",
        Some(&Machine {
            model: "BUILDER 840D".into(),
            change_call: Some(ChangeCall {
                call: "L6".into(),
                d_after: true,
            }),
            ..Default::default()
        }),
    );
    let sheet = setup_sheet::render(&world, None).expect("sheet");
    assert!(
        sheet.contains("  Tool change call L6, then D - stated by the machine\n"),
        "{sheet}"
    );

    machine::set(
        &world,
        "builder.mch",
        Some(&Machine {
            model: "BUILDER 840D".into(),
            change_call: Some(ChangeCall {
                call: "Sub_1".into(),
                d_after: false,
            }),
            ..Default::default()
        }),
    );
    let after = setup_sheet::render(&world, None).expect("sheet");
    assert!(
        after.contains("  Tool change call Sub_1 after T and D - stated by the machine\n"),
        "{after}"
    );

    machine::set(
        &world,
        "builder.mch",
        Some(&Machine {
            model: "BUILDER 840D".into(),
            ..Default::default()
        }),
    );
    let bare = setup_sheet::render(&world, None).expect("sheet");
    assert!(
        !bare.contains("Tool change call") && !bare.contains("MACHINE AXES"),
        "{bare}"
    );
}
