//! #9464, #9469: what the PathPilot reader makes of a tap row and of a spot
//! drill row, and what it says of a number that the table does not state.
//! Provenance: our own tests over made-up descriptions.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableExportRow, ToolTableFormat, export_controller_table, export_notes, import_notes, parse_controller_table,
};
use camcraft_tools::tools::{Tool, ToolKind};

/// The tool of one row, and what the import says of it.
pub(super) struct Row {
    pub(super) tool: Tool,
    pub(super) notes: Vec<String>,
}

pub(super) fn row(desc: &str) -> Row {
    row_of(desc, 12.0)
}

pub(super) fn row_of(desc: &str, diameter: f64) -> Row {
    let csv = format!(
        "Mill Tool Table,x - v1,This must be the first row - do not edit\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\n\
4,\"{desc}\",0,{diameter},0,0,0\n"
    );
    let mut rows = parse_controller_table(ToolTableFormat::PathPilot, &csv, Unit::Millimeters)
        .unwrap_or_else(|e| panic!("'{desc}': {e}"));
    assert_eq!(rows.len(), 1);
    let entry = rows.remove(0);
    Row { notes: import_notes(ToolTableFormat::PathPilot, &entry.name, &entry.tool), tool: entry.tool }
}

pub(super) fn export(name: &str, tool: &Tool) -> Result<String, String> {
    export_controller_table(
        ToolTableFormat::PathPilot,
        &[ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored }],
        Unit::Millimeters,
    )
}

#[test]
fn words_that_only_look_like_a_spot_drill_keep_their_kind() {
    for (desc, kind) in [
        ("5 mm drill", ToolKind::Drill),
        ("spotface drill", ToolKind::Drill),
        ("spot face 12", ToolKind::EndMill),
        ("spotfacer", ToolKind::EndMill),
        ("spot weld drill", ToolKind::Drill),
        ("NC spot weld cutter", ToolKind::EndMill),
        ("drill for spot welds", ToolKind::Drill),
        ("drill for spot drilled holes", ToolKind::Drill),
        ("drill after spot drill", ToolKind::Drill),
        ("5 mm drill, no spot drill", ToolKind::Drill),
        ("drill without spot drill", ToolKind::Drill),
        ("5 mm drill 135 deg", ToolKind::Drill),
        ("center drill", ToolKind::Drill),
        ("spotless finisher", ToolKind::EndMill),
    ] {
        let e = row(desc);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert_eq!(e.tool.tip_angle, if kind == ToolKind::Drill { 118.0 } else { 0.0 }, "{desc}");
        let two = (desc.contains("spot drill") && !desc.contains("drilled")) || desc.contains("NC spot");
        assert_eq!(e.notes.len(), usize::from(two), "{desc}: {:?}", e.notes);
        assert!(!two || e.notes[0].contains("check the kind"), "{desc}: {:?}", e.notes);
    }
}

/// The rule of #9469: with another tool or a job in the name, the row is
/// what `main` made of it; where `main` refused a tap, it is a held tap.
#[test]
fn the_words_for_a_spot_drill_beside_another_tool_change_nothing() {
    use ToolKind::{BallNose, Bore, BullNose, Drill, EndMill, Tap, Taper, ThreadMill, ThreadMillSingle};
    let rows = [
        ("M6 tap (spot drill first)", Tap),
        ("M6 tap, spot drill first", Tap),
        ("M6 tap + spot drill", Tap),
        ("1/4-20 tap - spot drill first", Tap),
        ("spot drill first, then M6 tap", Tap),
        ("spot drill / M6 tap", Tap),
        ("90 deg spot drill for M6 tap", Tap),
        ("spot drill for tap drill", Tap),
        ("drill (spot drill first)", Drill),
        ("5mm drill - spot drill first", Drill),
        ("5mm drill, spot drill", Drill),
        ("5mm drill w/ spot drill", Drill),
        ("spot drill, 5mm drill", Drill),
        ("spot drill before 5mm drill", Drill),
        ("reamer (spot drill first)", Drill),
        ("spot drill then ream", Drill),
        ("thread mill, spot drill first", ThreadMill),
        ("spot drill, thread mill single", ThreadMillSingle),
        ("ball end mill to spot drill", BallNose),
        ("spot drill ballnose", BallNose),
        ("bull nose, spot drill", BullNose),
        ("boring bar spot drill", Bore),
        ("spot drill, bore", Bore),
        ("spot drill/chamfer mill 90", Taper),
        ("chamfer mill / spot drill", Taper),
        ("spot drill 90deg 45deg chamfer", Taper),
        ("spot drill v-bit", Taper),
        ("spot drill engraver", Taper),
        ("face mill, NC spot", EndMill),
        ("NC spot, 12 em", EndMill),
        ("spot drill endmill", Drill),
        ("spot drill drl", Drill),
        ("spot drill chamf.", Drill),
        ("spot drill threads", Drill),
        ("countersink spot drill", Drill),
        ("spot drill csk", Drill),
        ("c'sink spot drill", Drill),
        ("spot drill reamer", Drill),
        ("cbore spot drill", Drill),
        ("spot drill endmil", Drill),
        ("spot drill E/M", Drill),
        ("counter spot drill", Drill),
        ("center spot drill", Drill),
        ("spot drill centre", Drill),
        ("spot drill cutter", Drill),
        ("spot drill spotface", Drill),
        ("spot drill facing", Drill),
        ("spot drill welds", Drill),
        ("spot drill deburr", Drill),
        ("spot drill saw", Drill),
        ("spot drill broach", Drill),
        ("spot drill tapping", Drill),
    ];
    for (desc, kind) in rows {
        let e = row(desc);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert!(e.notes.iter().any(|n| n.contains("check the kind")), "{desc}: {:?}", e.notes);
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
    for word in ["first", "after", "before", "then", "for", "to", "no", "not", "without", "needs", "need", "use", "or", "and"] {
        assert_eq!(row(&format!("spot drill {word} it")).tool.kind, Drill, "{word}");
        assert_eq!(row(&format!("{word} spot drill")).tool.kind, Drill, "{word}");
    }
}

/// #9469: a Hurco library has no spot drill. A table with one exported from
/// `main`, as a drill, so it does here, and the export says it.
#[test]
fn a_hurco_library_takes_a_spot_drill_as_a_drill_and_no_tap_without_a_pitch() {
    let hurco = |name: &str, tool: &Tool| {
        let rows = [ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored }];
        export_controller_table(ToolTableFormat::Hurco, &rows, Unit::Millimeters)
            .map(|text| (text, export_notes(ToolTableFormat::Hurco, &rows, Unit::Millimeters)))
    };
    for (desc, angle) in [("12 mm Spot Drill", 120.0), ("spot drill 90 deg", 90.0)] {
        let (text, notes) = hurco(desc, &row(desc).tool).unwrap_or_else(|e| panic!("{desc}: {e}"));
        let back = parse_controller_table(ToolTableFormat::Hurco, &text, Unit::Millimeters).expect("reads back");
        assert_eq!((back[0].tool.kind, back[0].tool.tip_angle), (ToolKind::Drill, angle), "{desc}");
        assert!(notes.len() == 1 && notes[0].contains(desc) && notes[0].contains("written as a drill"), "{notes:?}");
    }
    assert_eq!(hurco("12 mm drill", &row("12 mm drill").tool).expect("a drill").1, Vec::<String>::new());
    let blunt = Tool { tip_angle: 0.0, ..row("12 mm Spot Drill").tool };
    assert!(hurco("12 mm Spot Drill", &blunt).is_err(), "an angle that the file does not give back");
    let why = hurco("M12 tap", &row("M12 tap").tool).unwrap_err();
    assert!(why.contains("'M12 tap'") && why.contains("set the pitch on the tool"), "{why}");
    assert!(hurco("M12 tap", &Tool { pitch: 1.75, ..row("M12 tap").tool }).is_ok());
}

/// #9469: what `main` made of a name with "spot drill" still exports, as the
/// same file; other numbers are refused as before.
#[test]
fn a_tool_of_the_kind_that_an_older_import_gave_still_exports() {
    let drill = row("12 mm drill").tool;
    let taper = row("90 deg chamfer mill").tool;
    let mill = row("12 mm cutter").tool;
    for (name, tool) in [("12 mm Spot Drill", &drill), ("spot drill 90 deg", &drill), ("spot drill / chamfer", &taper), ("NC spot 90", &mill)] {
        let text = export(name, tool).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.ends_with(&format!("\r\n4,{name},0.0000000,12.0000000,0.0000000,0.0000000,0.0\r\n")), "{text}");
    }
    // Only the tool that reads back as another kind has a note.
    let spot = row("spot drill 90 deg").tool;
    let rows = [("12 mm drill", &drill), ("12 mm Spot Drill", &drill), ("spot drill 90 deg", &spot)]
        .map(|(name, tool)| ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored });
    let notes = export_notes(ToolTableFormat::PathPilot, &rows, Unit::Millimeters);
    assert!(notes.len() == 1 && notes[0].contains("'12 mm Spot Drill'"), "{notes:?}");
    assert!(export("12 mm Spot Drill", &Tool { tip_angle: 135.0, ..drill.clone() }).is_err());
    assert!(export("12 mm endmill", &drill).is_err(), "another kind than the name");
}
