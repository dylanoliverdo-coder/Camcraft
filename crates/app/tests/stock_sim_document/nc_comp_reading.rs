//! #4784: a G41 program simulated on stock with the stated D reading. Under the radius reading
//! its stock matches the same contour written as the cutter-centre path; under the wear reading
//! the programmed path is the centre, and that wrong reading of a control program gouges a wall
//! the radius reading clears. With no reading the run refuses by name.
//!
//! Fixture: the suite's 60x60x20 stock and T1 (4 mm end mill, r = 2). The program cuts 1 mm deep
//! (Z 19) from (20, -20) up to (20, 0), left to (-20, 0), down to (-20, -20). The target is a
//! wall X -10..10, Y 0.5..10, Z 0..20, so a centre on Y 0 (the wear reading) cuts 1.5 mm into it.
//! Each expected centre point is worked by hand: G41 on a -X move puts the centre at Y -2.

use super::*;
use camcraft_app::nc_sim::NO_READING;
use camcraft_gcode::{CutterRadii, DReading};

fn contour(motion: &[&str]) -> String {
    let mut l = vec!["G21 G17 G90 G94 G54", "T1 M6", "S8000 M3", "G0 X20. Y-20. Z25.", "G1 Z19. F300"];
    l.extend_from_slice(motion);
    l.extend(["G0 Z25.", "M5", "M30"]);
    l.join("\n")
}

fn compensated() -> String {
    contour(&["G1 G41 D1 X20. Y0. F600", "X-20.", "G40 X-20. Y-20."])
}

fn wall() -> NcSimOptions {
    let target = cube(Point3::new(-10.0, 0.5, 0.0), Point3::new(10.0, 10.0, 20.0));
    NcSimOptions { target: Some(target.facets.to_vec()), fixtures: Some(Vec::new()), ..known_opts() }
}

fn with(reading: Option<DReading>) -> NcSimOptions {
    NcSimOptions { comp: reading, ..wall() }
}

fn same_stock(a: &camcraft_app::stock_sim::Deviation, b: &camcraft_app::stock_sim::Deviation) {
    assert_eq!((a.cells_x, a.cells_y, a.gouge_cells, a.rest_cells), (b.cells_x, b.cells_y, b.gouge_cells, b.rest_cells));
    for (x, y) in a.dev.iter().zip(&b.dev) {
        assert!((x.is_nan() && y.is_nan()) || (x - y).abs() <= 1e-6, "{x} != {y}");
    }
}

#[test]
fn nc_g41_without_a_d_reading_is_refused_by_name() {
    let world = world();
    match run(&world, &compensated(), &with(None)) {
        Err(NcSimError::Parse(e)) => {
            assert!(e.contains("the D1 register is unset") && e.contains(NO_READING), "{e}");
        }
        other => panic!("expected the named refusal, got {other:?}"),
    }
}

#[test]
fn nc_g41_under_the_radius_reading_cuts_the_stock_of_its_centre_path() {
    let world = world();
    let comp = run(&world, &compensated(), &with(Some(DReading::Radius))).expect("the radius reading simulates");
    let centre = contour(&["G1 X20. Y-2. F600", "X-20.", "X-20. Y-20."]);
    let plain = run(&world, &centre, &with(None)).expect("the centre path simulates");
    assert!(comp.is_clean() && plain.is_clean(), "{:?} / {:?}", comp.findings, plain.findings);
    same_stock(comp.deviation.as_ref().expect("target"), plain.deviation.as_ref().expect("target"));
}

#[test]
fn nc_g41_under_the_wear_reading_cuts_the_programmed_path() {
    let world = world();
    let wear = run(&world, &compensated(), &with(Some(DReading::Wear))).expect("the wear reading simulates");
    let programmed = contour(&["G1 X20. Y0. F600", "X-20.", "X-20. Y-20."]);
    let plain = run(&world, &programmed, &with(None)).expect("the programmed path simulates");
    let dev = wear.deviation.as_ref().expect("target");
    same_stock(dev, plain.deviation.as_ref().expect("target"));
    // The control program read as wear: the wall is cut, which the radius reading clears.
    assert!(dev.max_gouge > 0.9 && !wear.is_clean(), "the wrong reading shows on the stock: {}", dev.max_gouge);
}

#[test]
fn nc_a_stated_reading_and_caller_radii_together_are_refused() {
    let world = world();
    let mut parse = known_parse();
    parse.cutter_radii = CutterRadii { d_registers: vec![(1, 2.0)], tool_radii: Vec::new() };
    let opts = NcSimOptions { initial_position_known: true, ..with(Some(DReading::Radius)) };
    match simulate_nc_text(&world, &compensated(), &parse, &opts) {
        Err(NcSimError::Refused(e)) => assert!(e.contains("state one source of the radii"), "{e}"),
        other => panic!("expected the two-source refusal, got {other:?}"),
    }
}
