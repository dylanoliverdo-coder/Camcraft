//! #9950: the first traverse of a drill in a part-in-spindle setup. The mill
//! post goes to the clearance height before X and Y, so a fixture between the
//! R plane and the clearance is in the way of no move, and the law of the
//! turning posts (a rapid straight to R) does not hold the program.
//! Gate map (M4.4): covers app::operation (first_traverse_turning, first_traverse_live), app::part_in_spindle, app::posting.
use camcraft_app::commands::TagFixture;
use camcraft_app::geometry::cube;
use camcraft_app::verify::Warning;

use super::post_section::post;
use super::*;

const R: f64 = 16.0;

/// A bar with a centre hole from Z16 to Z6, held in the spindle of a mill,
/// the drill at a table station, and a clamp with its top at `top`.
fn drilled_bar(top: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("bar stock"));
    let part = revolve(&[(0.0, -16.0), (6.0, -16.0), (6.0, R), (2.05, R), (2.05, 6.0), (0.0, 6.0)], 64, 0.0);
    h.execute(&world, ImportModel::from_mesh("bar", part));
    let mill = Machine {
        model: "TestBench mill".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("mill".into()),
        spindle_min: Some(100.0),
        spindle_max: Some(10000.0),
        safe_retract_z: Some(0.0),
        ..Default::default()
    };
    h.execute(&world, LoadMachine::new(&world, "mill.mch".into(), Some(mill)).expect("mill with a safe Z"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding())).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup1", Some(4000.0)).expect("collet rating"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == DRILL).map(|(_, t)| t).expect("drill");
    tool.rpm = 3000.0;
    h.execute(&world, AddTool::new(&world, DRILL, tool).expect("drill"));
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(DRILL, 2)).expect("-X station"));
    let clamp = model::spawn(&world, "Clamp1");
    model::set_facets(&world, &clamp, cube(Point3::new(30.0, -5.0, 0.0), Point3::new(40.0, 5.0, top)).facets.to_vec().into());
    model::set_rev(&world, &clamp, 1);
    h.execute(&world, TagFixture::new(&world, "Clamp1", None).expect("tagged"));
    h.execute(&world, create(&world, "D1", DRILL, drill(vec![])).expect("an on-centre drill is admitted"));
    h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
    (world, h)
}

#[test]
fn a_fixture_between_r_and_the_clearance_holds_no_drill_of_a_mill_post() {
    let (world, _h) = drilled_bar(25.0);
    let e = model::find_by_name(&world, "D1").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("cached").warnings;
    assert!(!warns.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })), "{warns:?}");
    let text = post(&world, "drill-traverse").expect("the clearance is over the clamp");
    // The premise: Z30 (the clearance) is written before Z16 (R).
    let line = |z: f64| {
        text.lines().filter(|l| l.starts_with("G0 ") || l.starts_with("G1 ") || l.starts_with("G8") || l.starts_with("G98") || l.starts_with("G99")).position(|l| {
            l.split(' ').filter_map(|w| w.strip_prefix(['Z', 'R'])).any(|v| v.parse::<f64>().is_ok_and(|v| (v - z).abs() < 1e-6))
        })
    };
    let clearance = line(30.0).unwrap_or_else(|| panic!("no Z30:\n{text}"));
    assert!(line(R).is_none_or(|r| clearance < r), "the program goes to R first:\n{text}");
}
