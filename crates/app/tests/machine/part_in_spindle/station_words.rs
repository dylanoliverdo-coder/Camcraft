//! The readers of a part-in-spindle program's work offset word (#5199):
//! the turned-WCS refusal and the NC simulation frame name the word of
//! the table station that the post writes (#4486), never the setup's own
//! slot; a word that no station states is still refused by name; a setup
//! that does not state the mode keeps its own slot.
//! Gate map (M4.4): covers app::part_in_spindle, app::posting (the turned-WCS clause), app::nc_sim (frame_for).
use super::post_section::{bench, face};
use super::*;
use camcraft_app::commands::SetWcsOrigin;
use camcraft_app::geometry::quat_from_euler;
use camcraft_app::nc_sim::{NcSimOptions, frame_for};

const LEFT: &str = "TURN-LEFT";

/// The bench with the `-X` insert on work offset 2 (`G55`) and one
/// facing cut at it; the setup's own slot stays `G54`.
fn one_station() -> (World, History) {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    (world, h)
}

fn setup1() -> NcSimOptions {
    NcSimOptions { setup: Some("Setup1".into()), ..Default::default() }
}

#[test]
fn a_turned_wcs_of_a_part_in_spindle_setup_names_the_station_word() {
    let (world, mut h) = one_station();
    let turned = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(30f64.to_radians(), 0.0, 0.0) };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup1"), turned).expect("turn the setup's WCS"));
    let lines = gate(&world);
    assert!(
        lines.iter().any(|l| l.contains("setup Setup1: its WCS (G55) is rotated 30.000 deg about X") && l.contains("F1")),
        "the refusal names the station's word G55, which the program writes: {lines:?}"
    );
    assert!(!lines.iter().any(|l| l.contains("its WCS (G54)")), "never the setup's own slot word: {lines:?}");
    assert!(lines.iter().any(|l| l.contains("it carries no WCS rotation")), "the refusal shows the reason (#5216): {lines:?}");
}

#[test]
fn the_nc_frame_of_a_turned_wcs_shows_the_reason() {
    let (world, mut h) = mill_bar();
    let turned = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(30f64.to_radians(), 0.0, 0.0) };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup1"), turned).expect("turn the setup's WCS"));
    let err = frame_for(&world, &setup1(), None, 0).expect_err("a turned WCS is refused");
    assert!(err.contains("is turned") && err.contains("no rotation"), "{err}");
}

#[test]
fn the_nc_frame_names_the_station_word_of_a_part_in_spindle_program() {
    let (world, _h) = one_station();
    let err = frame_for(&world, &setup1(), None, 1).expect_err("a table station section is not a tool path in the world");
    assert!(err.contains("the program uses G55, the work offset of table tool TURN-LEFT in setup 'Setup1'"), "{err}");
    assert!(err.contains("part-in-spindle mode"), "{err}");
    assert!(!err.contains("G54") && !err.contains("give an origin"), "no advice for the wrong word: {err}");

    // A caller origin cannot make the map right: the section is mirrored
    // and laid on the meridian, so the station word stays refused.
    let mut opts = setup1();
    opts.wcs_origins[1] = Some([10.0, 0.0, 0.0]);
    let err = frame_for(&world, &opts, None, 1).expect_err("still refused with an origin");
    assert!(err.contains("table tool TURN-LEFT"), "{err}");
}

#[test]
fn a_word_that_no_table_station_states_is_still_refused_by_name() {
    let (world, _h) = one_station();
    // G57 is no station's word.
    let err = frame_for(&world, &setup1(), None, 3).expect_err("a true mismatch refuses");
    assert!(err.contains("the program uses G57"), "{err}");
    assert!(err.contains("the work offsets of its table stations (G55)"), "names the station word: {err}");
    assert!(err.contains("give an origin for G57 to simulate it"), "{err}");
    // The setup's own slot is not a word that its program writes.
    let err = frame_for(&world, &setup1(), None, 0).expect_err("the setup's own slot is not posted");
    assert!(err.contains("the program uses G54") && err.contains("never at its own work offset"), "{err}");
    // The caller's origin maps a word that is not a station's, as before.
    let mut opts = setup1();
    opts.wcs_origins[3] = Some([10.0, 0.0, 0.0]);
    let frame = frame_for(&world, &opts, None, 3).expect("the caller's origin for G57");
    assert_eq!(frame.origin, [10.0, 0.0, 0.0]);
}

#[test]
fn a_setup_that_does_not_state_the_mode_keeps_its_own_slot() {
    let (world, _h) = mill_bar();
    let frame = frame_for(&world, &setup1(), None, 0).expect("the setup states G54");
    assert!(frame.origin.iter().all(|v| v.is_finite()));
    let err = frame_for(&world, &setup1(), None, 1).expect_err("G55 is not the setup's offset");
    assert!(err.contains("the program uses G55, the setup states G54 - give an origin for G55 to simulate it"), "{err}");
}
