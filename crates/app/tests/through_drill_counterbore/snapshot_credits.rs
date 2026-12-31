//! Chord-band credit on carried stock and departed blocks (#6545).
//! Provenance: our own faceted plate and true-size through-drill fixture.

#[path = "geometry_credit.rs"]
mod geometry_credit;

use super::{
    add, chord_band_centre, circle, coarse_plate, drill_op, hole_centre, holes_in, plate, plate_with,
    rect, world_with, World, CELL, SIDES,
};
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{post_setup_unwritten, sim_clause, verification_report};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::parts_facets_in;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::{catalog, Tool};

pub(super) const SIDE_ON: f64 = -90.0;
const FLIP: f64 = 180.0;
pub(super) const FACE_TOOL: &str = "EM-0600-4FL";

pub(super) fn tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).expect("catalog tool").1
}

pub(super) fn first_setup(mesh: Mesh) -> (World, History) {
    let (world, mut h) = world_with(mesh);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    (world, h)
}

pub(super) fn generate(world: &World, h: &mut History, name: &str, cutter: &str, params: OpParams) {
    let source = SrcRef::Entity("part".into());
    h.execute(world, CreateOperation::new(world, name, cutter, source, params).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let entity = model::find_by_name(world, name).expect("operation");
    assert!(model::has_toolpath(world, &entity), "{name} has a generated path");
}

pub(super) fn start_second(world: &World, h: &mut History, angles: [f64; 3], source: StockSource) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    h.execute(world, AlignPartToSetup::angles(world, "Setup2", angles).expect("turn the part"));
    h.execute(world, SetSetupWorkOffset::new(world, "Setup2", Some(1)).expect("G55"));
    if source == StockSource::Own {
        h.execute(world, SetSetupStockSource::new(world, "Setup2", source).expect("new block"));
        let loc = Location { pos: Point3::new(0.0, 0.0, -15.0), ..Default::default() };
        let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 52.0 };
        h.execute(world, SetStock::new(world, block, loc).expect("own stock"));
    }
    assert_eq!(setup_stock::effective(world, "Setup2"), Some(source));
    assert!(!setup_stock::same_hold(world, "Setup1", "Setup2"));
}

fn finish_with_face(world: &World, h: &mut History, angle: f64, source: StockSource) {
    start_second(world, h, [angle, 0.0, 0.0], source);
    let top = parts_facets_in(world, Some("Setup2")).iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let expected_top = if angle == SIDE_ON { 27.5 } else { 15.0 };
    assert!((top - expected_top).abs() < 1e-9, "{top}");
    h.execute(world, AddTool::new(world, FACE_TOOL, tool(FACE_TOOL)).expect("end mill"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(top + 30.0),
        cut_z: Height::fixed(top),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    generate(world, h, "FaceEnd", FACE_TOOL, face);
}

fn has_credit(note: Option<&str>) -> bool {
    note.is_some_and(|text| text.contains("through hole Ø5.50 mm") && text.contains("chord") && text.contains("not judged"))
}

fn chord_note(note: &str) -> Option<&str> {
    note.split("; ").find(|line| has_credit(Some(line)))
}

fn clean_with_credit(world: &World) -> String {
    let dev = simulate_document(world).expect("program verdict").dev;
    let report = verification_report(world);
    assert_eq!(dev.gouge_cells, 0, "{report:?}");
    assert!(report.problems.is_empty(), "{report:?}");
    let note = report.not_judged.expect("the report names the credited columns");
    let posted = post_setup_unwritten(world).expect("the program posts");
    assert_eq!(posted.not_judged.as_deref(), Some(note.as_str()));
    chord_note(&note).expect(&note).to_owned()
}

fn centred_drill() -> (World, History) {
    let centre = hole_centre();
    let (world, mut h) = first_setup(coarse_plate(centre, false));
    add(&world, &mut h, "DrillFront", drill_op(centre, true, None));
    (world, h)
}

#[test]
fn a_side_on_snapshot_credits_a_true_size_drill_through_the_chord_band() {
    let (world, mut h) = centred_drill();
    let single = clean_with_credit(&world);
    assert!(single.contains("2 cell(s) at the wall of the through hole Ø5.50 mm"), "{single}");

    finish_with_face(&world, &mut h, SIDE_ON, StockSource::FromPrevious);
    let carried = clean_with_credit(&world);
    assert!(carried.contains(single.as_str()), "single {single:?}; carried {carried:?}");
    println!("single-setup check: {single}\nside-on post passed: {carried}");
}

#[test]
fn a_new_stock_block_keeps_the_credit_for_the_departed_block() {
    let (world, mut h) = centred_drill();
    let single = clean_with_credit(&world);
    finish_with_face(&world, &mut h, SIDE_ON, StockSource::Own);
    let combined = clean_with_credit(&world);
    assert!(combined.contains(single.as_str()), "single {single:?}; new block {combined:?}");
}

#[test]
fn a_flip_credits_the_departed_drill_on_the_carried_underside() {
    let (world, mut h) = centred_drill();
    let single = clean_with_credit(&world);
    finish_with_face(&world, &mut h, FLIP, StockSource::FromPrevious);
    let flipped = clean_with_credit(&world);
    assert!(single.contains("2 cell(s)") && flipped.contains("2 cell(s)"), "{single:?}; {flipped:?}");
}

fn refused(world: &World, name: &str, credit: Option<bool>) -> (usize, f64, f64) {
    let dev = simulate_document(world).expect("program verdict").dev;
    let report = verification_report(world);
    let problem = report.problems.iter().find(|line| line.starts_with("gouge: program cuts below the model in "))
        .unwrap_or_else(|| panic!("the program verdict convicts a real gouge: {report:?}"));
    let verdict = problem.strip_prefix("gouge: program cuts below the model in ").expect(problem);
    let (cells, depth) = verdict.split_once(" cell(s), worst ").expect(problem);
    let (reach, _) = depth.split_once(" mm into the part").expect(problem);
    let reach = reach.parse::<f64>().expect(problem);
    assert_eq!(cells.parse::<usize>().expect(problem), dev.gouge_cells);
    assert!(problem.contains(name), "{problem}");
    assert!(dev.gouge_cells > 0 && dev.max_gouge > dev.tol, "{problem}");
    if let Some(expected) = credit {
        assert_eq!(has_credit(report.not_judged.as_deref()), expected, "{report:?}");
    }
    let refusal = post_setup_unwritten(world).expect_err("the real gouge blocks the post");
    assert!(refusal.contains(problem.as_str()), "{refusal}");
    (dev.gouge_cells, dev.max_gouge, reach)
}

fn compare_fault(world: &World, h: &mut History, name: &str, credit: Option<bool>) -> (usize, f64, f64) {
    let single = refused(world, name, credit);
    let single_note = verification_report(world).not_judged;
    finish_with_face(world, h, SIDE_ON, StockSource::FromPrevious);
    let carried = refused(world, name, credit);
    println!("{name}: one setup = {} cells, raw {:.9} mm, reach {:.2} mm; two setups = {} cells, raw {:.9} mm, reach {:.2} mm",
        single.0, single.1, single.2, carried.0, carried.1, carried.2);
    assert_eq!(single, carried, "{name}");
    let carried_note = verification_report(world).not_judged;
    assert_eq!(
        single_note.as_deref().and_then(chord_note),
        carried_note.as_deref().and_then(chord_note),
        "{name}"
    );
    single
}

#[test]
fn a_drill_one_tenth_oversize_stays_a_gouge_across_the_turn() {
    let centre = chord_band_centre(2.8 * 0.125, SIDES);
    let (world, mut h) = first_setup(coarse_plate(centre, false));
    let mut drill = tool("DR-0550");
    drill.diameter = 5.6;
    drill.flute_len = 30.0;
    h.execute(&world, AddTool::new(&world, "DR-0560", drill).expect("oversize drill"));
    generate(&world, &mut h, "DrillOversize", "DR-0560", drill_op(centre, true, None));
    compare_fault(&world, &mut h, "DrillOversize", None);
}

#[test]
fn a_drill_one_tenth_off_centre_stays_a_gouge_across_the_turn() {
    let (x, y) = hole_centre();
    let (world, mut h) = first_setup(coarse_plate((x, y), false));
    add(&world, &mut h, "DrillOffset", drill_op((x + 0.1, y), true, None));
    compare_fault(&world, &mut h, "DrillOffset", None);
}

#[test]
fn a_drill_below_a_blind_floor_stays_a_gouge_across_the_turn() {
    let centre = hole_centre();
    let (world, mut h) = first_setup(coarse_plate(centre, true));
    add(&world, &mut h, "DrillTooDeep", drill_op(centre, false, Some(5.0)));
    compare_fault(&world, &mut h, "DrillTooDeep", Some(false));
}

fn milled_bore(centre: (f64, f64), radius: f64, top: f64, exit: f64) -> OpParams {
    OpParams::Bore {
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        pass_start: Default::default(),
        strategy: Default::default(),
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(top + 10.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 5.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        tolerance: 0.0001,
        holes: vec![Hole { xy: Point2::new(centre.0, centre.1), radius, entry_z: 15.0, floor_z: 0.0, through: true, stepped: false }],
        break_through: Some(exit),
        picks: Default::default(),
    }
}

#[test]
fn a_new_block_gouge_keeps_the_departed_blocks_bore_note() {
    let (world, mut h) = centred_drill();
    let single = clean_with_credit(&world);
    start_second(&world, &mut h, [0.0, 0.0, 90.0], StockSource::Own);
    let holes = holes_in(&world, Some("Setup2"));
    assert_eq!(holes.len(), 1);
    let mut mill = tool(FACE_TOOL);
    mill.flute_len = 45.0;
    h.execute(&world, AddTool::new(&world, FACE_TOOL, mill).expect("bore mill"));
    generate(&world, &mut h, "MillOtherBlock", FACE_TOOL, milled_bore(holes[0], 4.0, 37.0, 0.5));
    refused(&world, "MillOtherBlock", Some(true));
    let note = verification_report(&world).not_judged.expect("departed stock credit");
    assert!(note.contains(single.as_str()), "{note}");
}

#[test]
fn a_gouge_next_to_a_credited_bore_stays_a_gouge_across_the_turn() {
    let (x, y) = hole_centre();
    let (world, mut h) = centred_drill();
    add(&world, &mut h, "DrillBeside", drill_op((x + 7.0, y), true, None));
    compare_fault(&world, &mut h, "DrillBeside", Some(true));
}

#[test]
fn a_drill_for_a_bore_absent_from_the_model_stays_a_gouge_across_the_turn() {
    let mut facets = Vec::new();
    let outline = rect(-20.0, -20.0, 20.0, 20.0);
    super::common::solid_part::plate(&outline, None, 0.0, 15.0, &mut facets);
    let (world, mut h) = first_setup(Mesh::from_facets(facets));
    add(&world, &mut h, "DrillNoBore", drill_op(hole_centre(), true, None));
    compare_fault(&world, &mut h, "DrillNoBore", Some(false));
}

#[test]
fn a_bore_with_chords_past_the_sagitta_limit_stays_a_gouge_across_the_turn() {
    // At Ø5.50 mm, a 26-gon has 0.02005 mm sagitta, just past the
    // geometric limit. Its vertices still fit the nominal circle.
    let sides = 26;
    let centre = chord_band_centre(CELL, sides);
    let (world, mut h) = first_setup(plate_with(&circle(centre, 2.75, sides), false));
    add(&world, &mut h, "DrillFaceted", drill_op(centre, true, None));
    compare_fault(&world, &mut h, "DrillFaceted", Some(false));
}

/// #6545 SHOULD-FIX 3: the left-wins reach states a point measured on the
/// departed lattice; the refusal says which setup that point belongs to.
#[test]
fn the_departed_blocks_gouge_names_the_setup_of_its_stated_point() {
    let (world, mut h) = first_setup(plate(false));
    add(&world, &mut h, "DrillFront", drill_op((10.0, -6.0), true, None));
    finish_with_face(&world, &mut h, SIDE_ON, StockSource::Own);
    let problem = sim_clause(&world).problem.expect("the departed block's gouge blocks the post");
    println!("{problem}");
    assert!(problem.contains("in setup Setup1"), "the stated point names its setup: {problem}");
    assert!(problem.contains("reached by DrillFront (setup Setup1)"), "{problem}");
}

/// #6545 SHOULD-FIX 1-2: the side-on carry keeps only the judged range, so
/// the refusal names the op that cut before the turn and nothing after it.
/// A guard: FaceEnd may not reach the mapped point either way (the decision
/// file records this).
#[test]
fn the_side_on_carry_names_nothing_cut_after_the_turn() {
    let centre = chord_band_centre(2.8 * 0.125, SIDES);
    let (world, mut h) = first_setup(coarse_plate(centre, false));
    let mut drill = tool("DR-0550");
    drill.diameter = 5.6;
    drill.flute_len = 30.0;
    h.execute(&world, AddTool::new(&world, "DR-0560", drill).expect("oversize drill"));
    generate(&world, &mut h, "DrillOversize", "DR-0560", drill_op(centre, true, None));
    finish_with_face(&world, &mut h, SIDE_ON, StockSource::FromPrevious);
    let problem = sim_clause(&world).problem.expect("the oversize drill gouges across the turn");
    println!("{problem}");
    assert!(problem.contains("DrillOversize"), "{problem}");
    assert!(!problem.contains("FaceEnd"), "the op cut after the turn is not named: {problem}");
}

/// The #6545 root case: an M8 hole as a 40-gon of the minor radius 3.4 -
/// the chord Ø6.779 the issue names - with the Ø6.8 tap drill in it. The
/// lattice the Ø6.8 drill sizes (r x 0.125 = 0.425, `auto_cell`); the hole
/// is placed so a lattice column centre stands 0.001 mm inside the true
/// circle, in the middle of the first side's chord band.
fn m8_band_centre() -> (f64, f64) {
    let pitch = 3.4 * 0.125;
    let col = (-30.0 + 97.5 * pitch, -30.0 + 90.5 * pitch);
    let a = std::f64::consts::PI / 40.0;
    (col.0 - (3.4 - 0.001) * a.cos(), col.1 - (3.4 - 0.001) * a.sin())
}

/// The root case pins the issue's Done means: the Ø6.8 tap drill in the
/// modelled M8 thread posts with no problem, the report is clean and the
/// modelled through bore is found. The verdict charges no column in the
/// chord band here (the diagnostic run measured gouge_cells 0, max_gouge
/// 0), and `credit_through_bores` names only columns it cleared, so no
/// credit note exists for this case and none is asserted.
#[test]
fn the_root_case_a_68_tap_drill_in_the_modelled_m8_thread_posts() {
    let centre = m8_band_centre();
    let (world, mut h) = first_setup(plate_with(&circle(centre, 3.4, 40), false));
    let mut drill = tool("DR-0550");
    drill.diameter = 6.8;
    drill.flute_len = 30.0;
    h.execute(&world, AddTool::new(&world, "DR-0680", drill).expect("tap drill"));
    let mut params = drill_op(centre, true, None);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes[0].radius = 3.4;
    }
    generate(&world, &mut h, "TapDrill", "DR-0680", params);
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "the tap drill in the modelled thread is no gouge: {clause:?}");
    let report = verification_report(&world);
    assert!(report.problems.is_empty(), "the report is clean: {:?}", report.problems);
    let bores = holes_in(&world, None);
    assert!(
        bores.iter().any(|b| (b.0 - centre.0).abs() < 0.01 && (b.1 - centre.1).abs() < 0.01),
        "the modelled through bore is found at the chord band: {bores:?}"
    );
    // The test is named "posts": the program it builds must post, and the
    // post carries the report's note (8183189469).
    let posted = post_setup_unwritten(&world).expect("the tap drill program posts");
    assert_eq!(posted.not_judged.as_deref(), report.not_judged.as_deref(), "the post carries the report's note");
}
