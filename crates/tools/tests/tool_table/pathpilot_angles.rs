//! #9469: the point angle that the PathPilot reader takes from the name of a
//! spot drill, and the note of a name that does not state one clear angle.
//! Provenance: our own tests over made-up descriptions.

use super::pathpilot_rows::{export, row};
use camcraft_tools::tools::{Tool, ToolKind};

#[test]
fn the_words_for_a_spot_drill_give_the_kind_and_the_angle_that_they_state() {
    for (desc, angle) in [
        ("12 mm spotting drill 90 deg", 90.0),
        ("12mm Spot Drill 120°", 120.0),
        ("SPOTDRILL 12x90deg carbide", 90.0),
        ("spot-drill 82-degree", 82.0),
        ("NC spot 142 degrees 2FL", 142.0),
        ("NC Spotting Drill, 90.0 DEG.", 90.0),
        ("spot drill 90 deg, 90° point", 90.0),
        ("spot drill 90 deg 30 deg helix", 90.0),
        // Every other angle leaves the stated one alone.
        ("spot drill 90 deg helix 30 deg", 90.0),
        ("spot drill 90 deg, helix angle 30 deg", 90.0),
        ("spot drill helix 30 deg 90 deg point", 90.0),
        ("30 deg helix 90 deg spot drill", 90.0),
        ("spot drill 70 deg helix 90 deg", 90.0),
        ("spot drill 90deg 15deg rake", 90.0),
        ("spot drill 90 deg 0 deg rake", 90.0),
        ("spot drill 2x45 deg 90deg", 90.0),
        ("spot drill 90 deg high helix", 90.0),
        ("spot drill 90 deg carbide helix 30 deg", 90.0),
        ("spot drill 90 deg, primary relief 12 deg", 90.0),
        ("spot drill 90 deg included", 90.0),
        ("spot drill 140 deg included (70 per side)", 140.0),
        ("spot drill 140 deg incl. angle, 70 deg each side", 140.0),
        ("spot drill 70 deg per side, included angle 140 deg", 140.0),
        // The number decides, and no word for a half angle is looked for.
        ("spot drill 90 deg 45 deg per side", 90.0),
        ("spot drill 90 deg inside coolant", 90.0),
        ("spot drill 90 deg side lock shank", 90.0),
        ("spot drill 90 deg 2 ea", 90.0),
        ("spot drill 75.0001 deg", 75.0001),
        ("spot drill 80 deg", 80.0),
        ("spot drill 70 deg included", 70.0),
        ("spot drill 12 mm carbide 2FL, incl. angle 70 deg", 70.0),
        ("spot drill 75 deg included", 75.0),
        ("spot drill 70° included", 70.0),
        ("spot drill 12-70deg incl", 70.0),
        ("spot drill 90°/45°", 90.0),
        ("spot drill 60.0001 deg included", 60.0001),
        ("spot drill 90 deg helix 70 deg", 90.0),
        ("spot drill 12 deg primary relief 90 deg", 90.0),
        ("spot drill 70 deg primary relief 90 deg", 90.0),
        ("spot drill 1/4-90deg", 90.0),
        ("spot drill 12-90 deg", 90.0),
        ("spot drill 12,90 deg", 90.0),
        ("spot drill 90,0 deg", 90.0),
        ("spot drill 90,5 deg", 90.5),
        ("spot drill 90 Grad", 90.0),
        ("spot drill 90 deg 70 deg rake", 90.0),
        ("spot drill 150 deg", 150.0),
        ("spot drill 90 deg 120 mm long", 90.0),
        ("spot drill 135 deg", 135.0),
        ("spot drill bit 90 deg", 90.0),
        ("spot drill 12 millimeter 90 deg", 90.0),
    ] {
        let e = row(desc);
        assert_eq!((e.tool.kind, e.tool.tip_angle), (ToolKind::SpotDrill, angle), "{desc}");
        assert_eq!(e.notes, Vec::<String>::new(), "{desc}: the angle is stated");
        assert_eq!(e.tool.why_not_sane(), None, "{desc}");
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
}

#[test]
fn an_angle_that_the_words_do_not_state_is_a_named_guess() {
    // The numbers that the note names; none where the name has no angle.
    for (desc, seen) in [
        ("12 mm Spot Drill", ""),
        ("spot drill 30 deg helix", ""),
        ("spot drill helix 70 deg", ""),
        ("spot drill 70 deg spiral", ""),
        ("spot drill 90 mm long", ""),
        ("spot drill 12x90", ""),
        ("spot drill deg", ""),
        ("spot drill 90", "(90)"),
        ("spotting drill 90", "(90)"),
        ("NC spot 90", "(90)"),
        ("spot drill 90 degreased", "(90)"),
        ("spot drill 30 deg", "(30)"),
        ("spot drill 60 deg", "(60)"),
        ("spot drill 45 deg per side", "(45)"),
        ("spot drill 70 deg per side", "(70)"),
        ("spot drill 70 deg each side", "(70)"),
        ("spot drill 70 deg each", "(70)"),
        ("spot drill 70 deg ea", "(70)"),
        ("spot drill 70 deg a side", "(70)"),
        ("spot drill 70 deg/side", "(70)"),
        ("spot drill 70 deg both sides", "(70)"),
        ("spot drill, 70 deg on a carbide side", "(70)"),
        ("spot drill side 70 deg", "(70)"),
        ("spot drill half angle 70 deg", "(70)"),
        ("spot drill 70 deg (half)", "(70)"),
        ("spot drill 70 deg halves", "(70)"),
        ("spot drill 70 deg p/s", "(70)"),
        ("spot drill 70 deg ps", "(70)"),
        ("spot drill 70 Grad je Seite", "(70)"),
        ("spot drill 70 Grad Seite", "(70)"),
        ("spot drill 70 Grad je", "(70)"),
        ("spot drill 70 Grad halber Winkel", "(70)"),
        ("spot drill 70 deg off axis", "(70)"),
        ("spot drill 70 deg per flank", "(70)"),
        // An "included" that does not settle it.
        ("spot drill 70 deg included per side", "(70)"),
        ("spot drill included 70 deg each side", "(70)"),
        ("spot drill per side incl 70 deg", "(70)"),
        ("spot drill 70 deg included, 140 deg each side", "(70, 140)"),
        ("spot drill 70 deg included, 140 deg", "(70, 140)"),
        ("spot drill per side 70 deg included", "(70)"),
        ("spot drill 70 deg included demi", "(70)"),
        ("spot drill +/-70 deg included", "(70)"),
        ("spot drill +/- 70 deg included", "(70)"),
        ("spot drill 2x70 deg included", "(70)"),
        ("spot drill inclination 70 deg", "(70)"),
        ("spot drill 60 deg included", "(60)"),
        ("spot drill 160 deg included, 80 deg per side", "(160, 80)"),
        ("spot drill 160 included, 80 deg per side", "(160, 80)"),
        ("spot drill 90 included", "(90)"),
        // A half angle with no word that says so (pre-read of #9805).
        ("spot drill 2x70 deg", "(70)"),
        ("spot drill +/-70 deg", "(70)"),
        ("spot drill ±70°", "(70)"),
        ("spot drill cutting edge angle 70 deg", "(70)"),
        ("spot drill KAPR 70 deg", "(70)"),
        ("spot drill demi-angle 70 deg", "(70)"),
        ("spot drill 70 deg", "(70)"),
        ("spot drill 75 deg", "(75)"),
        ("spot drill 72,5 deg", "(72.5)"),
        ("spot drill 60.0001 deg", "(60.0001)"),
        ("spot drill 150.0001 deg", "(150.0001)"),
        ("spot drill 1.5708 rad", ""),
        ("spot drill deg 90", "(90)"),
        ("spot drill angle=90", "(90)"),
        ("spot drill angle:90", "(90)"),
        // An angle of another part of the tool.
        ("spot drill 90 deg spiral flute", "(90)"),
        ("spot drill helix 90 deg", "(90)"),
        ("spot drill 90 deg shoulder", "(90)"),
        ("spot drill 90 deg step", "(90)"),
        ("spot drill 90 deg ground corner", "(90)"),
        ("spot drill 90 deg neck", "(90)"),
        ("spot drill 120 deg, 90 deg shoulder", "(120, 90)"),
        ("spot drill 120 deg helix 90 deg", "(120, 90)"),
        // A comma or a dash that can part a length and an angle.
        ("spot drill 12x100,45 deg", "(100, 45)"),
        ("spot drill 100,45 deg", "(100, 45)"),
        ("spot drill 12x100,5 deg", "(100, 5)"),
        ("spot drill 142,50°", "(142, 50)"),
        ("spot drill 100-30 deg", "(100, 30)"),
        ("spot drill 70-90 deg", "(70, 90)"),
        ("spot drill 180/90 deg", "(180, 90)"),
        // Another angle, with its word not next to the number.
        ("spot drill 80 deg of helix", "(80)"),
        ("spot drill 70 deg clearance", ""),
        ("spot drill 70 deg primary relief", "(70)"),
        ("spot drill 90/120 deg", "(90, 120)"),
        ("spot drill 90-120 deg", "(90, 120)"),
        ("spot drill 90 deg 120 deg", "(90, 120)"),
        ("spot drill 180 deg", "(180)"),
        ("spot drill 151 deg", "(151)"),
        ("spot drill 82,90 deg", "(82, 90)"),
        ("spot drill 12/30 deg", "(30)"),
        ("spot drill 70 deg rake", ""),
        ("spot drill relief 70 deg", ""),
        ("spot drill 0 deg", "(0)"),
    ] {
        let e = row(desc);
        assert_eq!((e.tool.kind, e.tool.tip_angle), (ToolKind::SpotDrill, 120.0), "{desc}");
        assert!(e.notes.len() == 1 && e.notes[0].contains("120 degrees is a guess"), "{desc}: {:?}", e.notes);
        assert!(e.notes[0].contains(if seen.is_empty() { "the table states no point angle" } else { seen }), "{desc}: {:?}", e.notes);
    }
    // A tool of a stated angle that the name does not give back is not lost in an export.
    let spot = Tool { tip_angle: 90.0, ..row("12 mm Spot Drill").tool };
    assert!(export("12 mm Spot Drill", &spot).unwrap_err().contains("put its point angle in its name"));
}
