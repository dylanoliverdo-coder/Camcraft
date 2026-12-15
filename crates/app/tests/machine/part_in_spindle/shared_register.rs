//! Two part-in-spindle setups that post one `G43 H` register (#5198): the
//! control holds one length for the register, so different stick-outs are
//! refused by name at the gate and at the post; the same stick-out and
//! distinct registers stay legal.
//! Gate map (M4.4): covers app::part_in_spindle, app::posting.
use super::post_section::{bench, face, post, LEFT};
use super::*;

/// `bench()` plus a second part-in-spindle setup, `Setup2`, at its own
/// work offset (so only the register can clash), holding the bar with
/// `second`; each setup faces one bar.
fn two_setups(second: Holding) -> (World, History) {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("Setup2 bar stock"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup2", Some(second)).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup2", Some(4000.0)).expect("collet rating"));
    h.execute(&world, SetTableStation::put(&world, "Setup2", station(LEFT, 3)).expect("own work offset"));
    h.execute(&world, camcraft_app::commands::SetSetupWorkOffset::new(&world, "Setup2", Some(2)).expect("own word"));
    face(&world, &mut h, "F2", LEFT);
    (world, h)
}

fn names_the_register(lines: &[String]) -> bool {
    lines.iter().any(|l| l.contains("G43 H255") && l.contains("Setup1") && l.contains("Setup2") && l.contains("stick-out"))
}

#[test]
fn one_register_with_different_stick_outs_is_refused_at_the_gate_and_the_post() {
    let (world, _h) = two_setups(Holding { stick_out: 55.0, ..holding() });
    let lines = gate(&world);
    assert!(names_the_register(&lines), "the gate names the register and the two setups: {lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains("G43 H255")).count(), 1, "one message for the pair: {lines:?}");
    let why = post(&world, "stick-out").err().unwrap_or_default();
    assert!(names_the_register(std::slice::from_ref(&why)), "the post refuses: {why}");
}

#[test]
fn one_register_with_the_same_stick_out_stays_legal() {
    // A different collet diameter does not change the length that the
    // register holds: it is not compared (decision 5198).
    let (world, _h) = two_setups(Holding { collet_od: 20.0, ..holding() });
    let lines = gate(&world);
    assert!(!lines.iter().any(|l| l.contains("G43 H")), "same register, same stick-out: {lines:?}");
}

#[test]
fn distinct_registers_with_different_stick_outs_stay_legal() {
    let (world, _h) = two_setups(Holding { h_register: 256, stick_out: 55.0, ..holding() });
    let lines = gate(&world);
    assert!(!lines.iter().any(|l| l.contains("G43 H")), "each setup has its own register: {lines:?}");
}
