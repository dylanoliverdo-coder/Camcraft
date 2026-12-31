//! Unit tests of the compact height row's result (#5502): a work offset
//! is claimed only for an upright, unflipped, mill WCS that does not hold
//! the part in the spindle; every other case reads world Z and says so.

use camcraft_app::commands::{CreateSetup, History, LoadMachine, SetPartInSpindle};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{Height, HeightReference};
use camcraft_app::part_in_spindle::Holding;
use camcraft_app::units;

use super::{Levels, NO_CLAIM, Reading, program_z, radius_echo, result};
use crate::operations::{corner_note, height_echo, retract_note};
use crate::state::{CommandKind, State};

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn wcs_at(z: f64, roll_deg: f64) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg, pitch_deg: 0.0, yaw_deg: 0.0 });
    state
}

fn fixed(z: f64) -> Height {
    Height::of(HeightReference::Fixed, z)
}

fn world_z(state: &State, h: &Height) -> f64 {
    crate::height_memo::height(&state.world, None, None, None, *h).unwrap_or(f64::NAN)
}

#[test]
fn an_upright_wcs_claims_its_work_offset_and_subtracts_its_origin() {
    let state = wcs_at(5.0, 0.0);
    let h = fixed(10.0);
    let z = world_z(&state, &h);
    assert!(z.is_finite(), "a fixed height resolves");
    let p = program_z(&state.world, None, z);
    assert_eq!(p, Some(z - 5.0));
    let r = result(&state.world, None, None, None, &h);
    assert_eq!(r.reading, Reading::Claim);
    let u = units::of(&state.world);
    let word = camcraft_app::setup::wcs_name(&state.world, None);
    assert_eq!(r.text, format!("= Z {} in {word}", units::len_signed(z - 5.0, u, 3)));
}

#[test]
fn a_moved_work_offset_moves_the_result() {
    let mut state = wcs_at(0.0, 0.0);
    let h = fixed(10.0);
    let before = result(&state.world, None, None, None, &h).text;
    run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, -3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    let after = result(&state.world, None, None, None, &h);
    assert_ne!(before, after.text, "the result follows the WCS");
    let z = world_z(&state, &h);
    assert_eq!(program_z(&state.world, None, z), Some(z + 3.0));
}

#[test]
fn a_turned_wcs_makes_no_work_offset_claim() {
    let state = wcs_at(5.0, 15.0);
    let h = fixed(10.0);
    let z = world_z(&state, &h);
    assert_eq!(program_z(&state.world, None, z), None);
    let r = result(&state.world, None, None, None, &h);
    assert_eq!(r.reading, Reading::World);
    assert!(r.text.starts_with("world Z "), "{}", r.text);
    assert!(r.text.contains(NO_CLAIM), "{}", r.text);
    assert!(!r.text.contains("= Z"), "{}", r.text);
    assert!(!r.text.contains(" in "), "{}", r.text);
}

#[test]
fn a_z_flipped_wcs_makes_no_work_offset_claim() {
    let mut state = wcs_at(5.0, 0.0);
    run(&mut state, CommandKind::SetWcsFlip { flip: [false, false, true] });
    assert_eq!(camcraft_app::setup_wcs_flip::of_setup(&state.world, None), [false, false, true]);
    let h = fixed(10.0);
    assert_eq!(program_z(&state.world, None, world_z(&state, &h)), None);
    let r = result(&state.world, None, None, None, &h);
    assert!(!r.text.contains("= Z") && !r.text.contains(" in "), "{}", r.text);
}

#[test]
fn a_part_in_spindle_setup_makes_no_work_offset_claim() {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let mill = Machine {
        model: "TestBench mill".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("mill".into()),
        spindle_min: Some(100.0),
        spindle_max: Some(10000.0),
        ..Default::default()
    };
    h.execute(&world, LoadMachine::new(&world, "mill.mch".into(), Some(mill)).expect("mill"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    assert_eq!(program_z(&world, Some("Setup1"), 10.0), Some(10.0), "a plain mill setup claims its offset");
    let holding = Holding { h_register: 255, stick_out: 40.0, collet_od: 30.0 };
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding)).expect("mode on"));
    assert!(camcraft_app::part_in_spindle::active(&world, Some("Setup1")));
    assert_eq!(program_z(&world, Some("Setup1"), 10.0), None);
    let r = result(&world, Some("Setup1"), None, None, &fixed(10.0));
    assert_ne!(r.reading, Reading::Claim, "{}", r.text);
    assert!(!r.text.contains("= Z") && !r.text.contains(" in "), "{}", r.text);
}

#[test]
fn an_unresolved_height_says_so() {
    let state = State::new();
    let h = Height::of(HeightReference::TopOfModel, 0.0);
    let r = result(&state.world, None, None, None, &h);
    assert_eq!(r.reading, Reading::Unresolved, "{}", r.text);
    assert!(r.text.starts_with("unresolved: "), "{}", r.text);
}

#[test]
fn the_result_reads_the_same_plane_as_the_row_echo() {
    let state = wcs_at(0.0, 0.0);
    let h = fixed(7.5);
    let echo = crate::operations::height_echo(&state.world, None, None, None, &h);
    let r = result(&state.world, None, None, None, &h);
    let u = units::of(&state.world);
    let v = units::len(world_z(&state, &h), u, 3);
    assert!(echo.contains(&v), "{echo}");
    assert!(r.text.contains(&v), "with the WCS at 0 the program Z is the world Z: {}", r.text);
}

#[test]
fn a_tilted_operation_reads_the_same_along_the_tool_axis_in_the_summary_and_the_row() {
    let state = wcs_at(5.0, 0.0);
    let h = fixed(7.5);
    let tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 30.0, b_deg: 0.0, origin: [0.0, 0.0, 2.0] });
    let r = result(&state.world, None, None, tilt, &h);
    assert_eq!(r.reading, Reading::Axis, "{}", r.text);
    let (text, reading) = super::summary_z(&state.world, None, None, tilt, &h);
    assert_eq!(reading, Reading::Axis, "{text}");
    assert!(r.text.contains(&text), "the folded value {text} is the open row's value: {}", r.text);
    // An upright operation still reads the program Z.
    let (_, upright) = super::summary_z(&state.world, None, None, None, &h);
    assert_eq!(upright, Reading::Claim);
}

#[test]
fn the_levels_line_names_top_floor_and_step_and_refuses_a_bad_step_by_word() {
    let state = wcs_at(0.0, 0.0);
    let u = units::of(&state.world);
    let line = |step: f64| super::levels_line(&state.world, None, None, None, &Levels { top: &fixed(10.0), floor: &fixed(5.0), floor_stock: 0.0, stepdown: step });
    let len = |v: f64| units::len(v, u, 3);
    assert_eq!(line(2.0), format!("Top {} \u{b7} Floor {} \u{b7} Max depth per pass {}", len(10.0), len(5.0), len(2.0)));
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(line(bad).ends_with("Max depth per pass not set"), "a step of {bad} reads not set");
    }
}

#[test]
fn the_levels_line_reads_world_z_where_no_work_offset_may_be_claimed() {
    let mut state = wcs_at(0.0, 0.0);
    run(&mut state, CommandKind::SetWcsFlip { flip: [false, false, true] });
    let line = super::levels_line(&state.world, None, None, None, &Levels { top: &fixed(10.0), floor: &fixed(5.0), floor_stock: 0.0, stepdown: 2.0 });
    assert!(line.ends_with("(world Z)"), "{line}");
}

#[test]
fn the_levels_line_reads_the_tool_axis_for_a_tilted_operation() {
    let state = wcs_at(0.0, 0.0);
    let tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 30.0, b_deg: 0.0, origin: [0.0, 0.0, 2.0] });
    let tilted = super::levels_line(&state.world, None, None, tilt, &Levels { top: &fixed(10.0), floor: &fixed(5.0), floor_stock: 0.0, stepdown: 2.0 });
    assert!(tilted.ends_with("(tool axis)"), "{tilted}");
    let upright = super::levels_line(&state.world, None, None, None, &Levels { top: &fixed(10.0), floor: &fixed(5.0), floor_stock: 0.0, stepdown: 2.0 });
    assert!(!upright.contains("(tool axis)"), "{upright}");
}

#[test]
fn the_levels_line_names_the_floor_allowance_the_path_cuts_to() {
    let state = wcs_at(0.0, 0.0);
    let u = units::of(&state.world);
    let line = |stock: f64| super::levels_line(&state.world, None, None, None, &Levels { top: &fixed(10.0), floor: &fixed(5.0), floor_stock: stock, stepdown: 2.0 });
    assert!(line(0.25).contains(&format!("Floor {} ({} floor stock)", units::len(5.0, u, 3), units::len_signed(0.25, u, 3))), "{}", line(0.25));
    assert!(!line(0.0).contains("floor stock"), "no allowance, no note");
    assert!(line(f64::NAN).contains("floor stock not finite"), "{}", line(f64::NAN));
}

/// The echo and the notes of the tab pages are in the frame of the height
/// rows: a work zero at Z 32 moves the shown number, not the height.
#[test]
fn the_echo_and_the_notes_read_the_program_z() {
    let mut state = State::new();
    let place = |state: &mut State, flip: bool| {
        state.pending.push_back(CommandKind::SetWcs { pos: [0.0, 0.0, 32.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        state.pending.push_back(CommandKind::SetWcsFlip { flip: [false, false, flip] });
        state.drain_actions();
    };
    place(&mut state, false);
    let (cz, rz) = (Height::fixed(57.0), Height::fixed(60.0));
    assert_eq!(height_echo(&state.world, None, None, None, &cz), "(= Z +25.000 in G54)");
    let note = retract_note(&state.world, None, None, None, &rz, &cz).expect("the retract is above");
    assert_eq!(note, "above clearance - the hop travels at Z +25.000 (min of the two)");
    assert!(retract_note(&state.world, None, None, None, &cz, &rz).is_none(), "the order test reads the same heights");
    let tip = corner_note(&state.world, None, None, None, &Height::fixed(30.0), 1.0);
    assert!(tip.starts_with("the virtual cone tip stands at Z -3.000 - derived"), "{tip}");
    // A radius about the rotation axis is no Z: the work zero moves nothing.
    assert_eq!(radius_echo(&state.world, None, None, None, &Height::fixed(45.0)), "(= R 45.000)");
    // No work offset may be claimed: the text names world Z.
    place(&mut state, true);
    assert_eq!(height_echo(&state.world, None, None, None, &cz), "(= world Z +57.000)");
}

/// One offset at two places names no zero: with a second setup on G54 the
/// line names the setup too.
#[test]
fn an_offset_that_two_setups_use_is_named_with_its_setup() {
    let mut state = State::new();
    for _ in 0..2 {
        run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    }
    run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 30.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    let text = |state: &State, setup| super::named_z(&state.world, Some(setup), 30.0);
    assert_eq!((text(&state, "Setup1").as_str(), text(&state, "Setup2").as_str()), ("Z +30.000 in G54 of Setup1", "Z +0.000 in G54 of Setup2"));
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(1) });
    assert_eq!((text(&state, "Setup1").as_str(), text(&state, "Setup2").as_str()), ("Z +30.000 in G54", "Z +0.000 in G55"));
}

/// No machine has this Z: it is short. A Z that rounds to nothing has no minus.
#[test]
fn a_z_text_is_short_and_never_minus_zero() {
    let state = State::new();
    assert_eq!(super::z_text(&state.world, None, 1e300), "Z +1.000e300 mm");
    assert_eq!(super::z_text(&state.world, None, -0.0004), "Z +0.000");
}
