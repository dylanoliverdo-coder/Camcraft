//! #5455: a setup states where its WCS origin is from the point its
//! work-turning rotary pivots about, and the index-swing clause measures
//! the sweep of the work from that pivot. The two cases of the issue are
//! pinned with its own figures: a WCS on the plate top under a tall block
//! (the old reading passes a turn that strikes the tool) and a WCS on the
//! block top (the old reading refuses a turn that clears). A setup that
//! states nothing is refused by name, beside the old reading's own lines.
//! One undoable command writes the figure, and the project file
//! keeps it under a version an older reader refuses.
//! Provenance: our own tests over our own commands and a test-only
//! machine file; the distances are plain geometry on the issue's boxes.

use super::{CreateSetup, History, World, add_tool, catalog_tool, face_params, new_world, refused, run};
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock,
    SetWcsOrigin, TagFixture,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::index_swing::MARGIN_MM;
use camcraft_app::posting::swing_pivot::{self, PIVOT_NOT_STATED};
use camcraft_app::posting::{self, GateReport};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use serde_json::{Value, json};

const TOOL: &str = "EM-0400-2FL";
/// The issue's boxes: a 300 x 240 x 24 plate, a 150 x 100 block on it,
/// both centred on the platter; the A line 3 above the platter face.
const PLATE: [f64; 3] = [150.0, 120.0, 24.0];
const BLOCK: [f64; 2] = [75.0, 50.0];
const A_OVER_FACE: f64 = 3.0;

/// The tool's length, nose to tip, as the clause sums it.
fn tool_len() -> f64 {
    let t = catalog_tool(TOOL);
    t.flute_len + t.shank_len + t.holder_len
}

/// A test-only trunnion: A about X carries B (the platter) about Z, both
/// turning the work; no pivot and no offset stated. `tip` is where the
/// tool tip stands over the A line at the safe Z. Not `stacked`: the A
/// alone.
fn trunnion(tip: f64, stacked: bool) -> machine::Machine {
    let text = json!({
        "general": { "model": "TEST AB TRUNNION", "vendor": "Camcraft tests", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
                  "travel": { "min": -110.0, "max": 110.0 }, "nose_to_axis": 400.0,
                  "parts": [{ "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0],
                              "travel": { "min": -360.0, "max": 360.0 } }] },
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -400.0, "max": 400.0 },
                  "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }] },
                { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0,
                  "parts": [{ "id": "head", "name": "head", "type": "head", "spindle": { "min_speed": 1000.0, "max_speed": 18000.0 } }] }
            ] }]
        } },
        "tooling": { "number_of_tools": 16 }
    });
    let mut m = machine::parse_mch(&text.to_string()).expect("the test trunnion parses");
    if !stacked {
        m.axes.retain(|a| a.name != "B");
    }
    let turning = m.axes.iter().filter(|a| a.rotary && a.turns_part == Some(true)).count();
    assert_eq!(turning, if stacked { 2 } else { 1 }, "the rotaries turn the work");
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.nose_to_axis = Some(tip + tool_len());
    }
    m
}

/// The issue's setup at A0 B0, in document coordinates with the WCS
/// origin at the document origin: the block (the stock) stands from
/// `base` up `height`, the plate (a fixture that turns with the work)
/// hangs under it, and one face op cuts the block's top.
fn job(m: machine::Machine, base: f64, height: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, LoadMachine::new(&world, "test".into(), Some(m)), "machine");
    let stock = SetStock::new(
        &world,
        StockShape::Box { dx: 2.0 * BLOCK[0], dy: 2.0 * BLOCK[1], dz: height },
        Location { pos: Point3::new(0.0, 0.0, base), ..Location::default() },
    );
    run(&world, &mut history, stock, "stock");
    add_tool(&world, &mut history, TOOL);
    run(&world, &mut history, CreateSetup::new(&world, None, None), "materialize");
    let top = base + height;
    let mut params = face_params();
    if let OpParams::Face { cut_z, clearance_z, .. } = &mut params {
        *cut_z = Height::fixed(top - 0.5);
        *clearance_z = Height::fixed(top + 5.0);
    }
    run(&world, &mut history, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, params), "face op");
    run(&world, &mut history, GenerateOperation::new(&world, "Face1"), "generate");
    let plate = cube(Point3::new(-PLATE[0], -PLATE[1], base - PLATE[2]), Point3::new(PLATE[0], PLATE[1], base));
    history.execute(&world, ImportModel::from_mesh("plate", plate));
    run(&world, &mut history, TagFixture::new(&world, "plate", None), "the plate turns with the work");
    (world, history)
}

/// The clause's own lines: a strike, or a turn it could not judge.
fn swing(report: &GateReport) -> Vec<&String> {
    report
        .problems
        .iter()
        .filter(|p| {
            p.contains("index turns the work") || p.contains("index swing is not judged") || p.contains("cannot be judged")
        })
        .collect()
}

/// The not-stated refusal (#5455): a problem, so the post is refused.
fn not_stated(report: &GateReport) -> bool {
    report.problems.iter().any(|p| p.starts_with(PIVOT_NOT_STATED))
}

fn dist(p: [f64; 3]) -> f64 {
    p[0].hypot(p[1]).hypot(p[2])
}

#[test]
fn a_wcs_on_the_plate_top_under_a_tall_block_is_judged_about_the_stated_pivot() {
    // Case 2 of the issue: the block is 200 tall, the WCS is on the plate
    // top, 21 above the A line. The tip stands 230 above the A line.
    let up = PLATE[2] - A_OVER_FACE;
    let (world, mut history) = job(trunnion(230.0, true), 0.0, 200.0);
    let from_wcs = dist([BLOCK[0], BLOCK[1], 200.0]);
    let from_pivot = dist([BLOCK[0], BLOCK[1], 200.0 + up]);
    assert!((from_wcs - 219.4).abs() < 0.05 && (from_pivot - 238.7).abs() < 0.05, "{from_wcs} {from_pivot}");
    assert!(230.0 - from_wcs >= MARGIN_MM && 230.0 - from_pivot < 0.0, "the old reading clears, the block strikes");

    // Not stated: the old reading clears, and the post is refused by name.
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty(), "{:?}", report.problems);
    let refused: Vec<_> = report.problems.iter().filter(|p| p.starts_with(PIVOT_NOT_STATED)).collect();
    assert_eq!(refused.len(), 1, "one refusal per setup: {:?}", report.problems);
    for text in ["Setup1", "wcs_from_pivot", "the post is refused"] {
        assert!(refused[0].contains(text), "{text}: {}", refused[0]);
    }
    assert!(!posting::verification_gate(&world).is_empty(), "the gate refuses the post");

    // Stated: the block's top corner swings 8.7 into the tool - refused.
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    let lines = swing(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].starts_with("Face1: the A0.000 index turns the work under the tool"), "{}", lines[0]);
    assert!(lines[0].contains("is 230.000 mm above the A centerline"), "{}", lines[0]);
    assert!(lines[0].contains(&format!("sweep {from_pivot:.3} mm (from the stated rotary pivot")), "{}", lines[0]);
    assert!(lines[0].contains(&format!("a clearance of {:.3} mm", 230.0 - from_pivot)), "{}", lines[0]);
    assert!(!not_stated(&report), "{:?}", report.not_judged);

    // Undo: the old reading and its line are back.
    assert!(history.undo(&world));
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty() && not_stated(&report), "{report:?}");
}

#[test]
fn moving_the_wcs_origin_keeps_the_stated_rotary_pivot_in_place() {
    // Pre-check finding on #5464: Case 2, stated, then the WCS origin moves
    // 21 up. The machine, the stock and the fixture did not move, so the
    // pivot must not move: the figure is restated and the strike stays.
    let up = PLATE[2] - A_OVER_FACE;
    let (world, mut history) = job(trunnion(230.0, true), 0.0, 200.0);
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    assert_eq!(swing(&report).len(), 1, "{:?}", report.problems);

    let moved = Location { pos: Point3::new(0.0, 0.0, up), ..Location::default() };
    run(&world, &mut history, SetWcsOrigin::for_setup(&world, Some("Setup1"), moved), "move the WCS");
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some([0.0, 0.0, 2.0 * up]));
    run(&world, &mut history, GenerateOperation::new(&world, "Face1"), "regenerate");
    let report = posting::verification_report(&world);
    let after = swing(&report);
    assert_eq!(after.len(), 1, "the strike stays: {:?}", report.problems);
    let from_pivot = dist([BLOCK[0], BLOCK[1], 200.0 + up]);
    assert!(after[0].contains(&format!("sweep {from_pivot:.3} mm (from the stated rotary pivot")), "{}", after[0]);
    assert!(!not_stated(&report), "{:?}", report.not_judged);

    // Undo the regeneration and the move: the figure and the origin go back together.
    assert!(history.undo(&world) && history.undo(&world));
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some([0.0, 0.0, up]));
    assert_eq!(swing(&posting::verification_report(&world)).len(), 1);
    // Redo: restated again.
    assert!(history.redo(&world));
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some([0.0, 0.0, 2.0 * up]));
}

#[test]
fn a_wcs_move_that_pushes_the_stated_figure_out_of_range_is_refused_by_setup() {
    let (world, mut history) = job(trunnion(230.0, true), 0.0, 200.0);
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, 21.0])), "state the pivot");
    let far = Location { pos: Point3::new(0.0, 0.0, 1.0e9), ..Location::default() };
    let err = SetWcsOrigin::for_setup(&world, Some("Setup1"), far).err().expect("refused, never a silent pivot");
    assert!(format!("{err:?}").contains("Setup1"), "{err:?}");
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some([0.0, 0.0, 21.0]));
}

#[test]
fn a_wcs_on_the_block_top_is_not_refused_for_a_sweep_about_the_wcs_origin() {
    // Case 1 of the issue: the block is 100 tall, the WCS is on its top,
    // 121 above the A line. The tip stands 215 above the A line.
    let up = 100.0 + PLATE[2] - A_OVER_FACE;
    let (world, mut history) = job(trunnion(215.0, true), -100.0, 100.0);
    let from_wcs = dist([PLATE[0], PLATE[1], 100.0 + PLATE[2]]);
    let from_pivot = dist([PLATE[0], PLATE[1], PLATE[2] - A_OVER_FACE]);
    assert!((from_wcs - 228.6).abs() < 0.05 && (from_pivot - 193.2).abs() < 0.05, "{from_wcs} {from_pivot}");

    // Not stated: the old reading takes the plate's lower corner from the block top.
    let report = posting::verification_report(&world);
    let lines = swing(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].contains(&format!("sweep {from_wcs:.3} mm (from the WCS origin")), "{}", lines[0]);
    assert!(not_stated(&report), "{:?}", report.not_judged);

    // Stated: the plate's upper corner is the sweep, and the tip clears it.
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty(), "{:?}", report.problems);
    assert!(!not_stated(&report), "{:?}", report.not_judged);

    // A tip inside the margin over the real sweep is still refused.
    let (world, mut history) = job(trunnion(from_pivot + MARGIN_MM - 1.0, true), -100.0, 100.0);
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    let lines = swing(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].contains("a clearance of 4.000 mm"), "{}", lines[0]);
}

#[test]
fn one_rotary_measures_from_its_line_through_the_stated_pivot() {
    // The A alone, Case 2's boxes: the radius is taken from the line along
    // X through the pivot, so only the offset across the line counts.
    let up = PLATE[2] - A_OVER_FACE;
    let from_wcs = BLOCK[1].hypot(200.0);
    let from_pivot = BLOCK[1].hypot(200.0 + up);
    let tip = from_pivot + MARGIN_MM - 1.0;
    assert!(tip - from_wcs >= MARGIN_MM);
    let (world, mut history) = job(trunnion(tip, false), 0.0, 200.0);
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty() && not_stated(&report), "{report:?}");
    // A figure along the line moves nothing: [50, 0, up] reads as [0, 0, up].
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([50.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    let lines = swing(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].contains(&format!("sweep {from_pivot:.3} mm, a clearance of 4.000 mm")), "{}", lines[0]);
    // [0, 0, 0] states that the origin is on the pivot: the old figures, no line.
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])), "on the pivot");
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty() && !not_stated(&report), "{report:?}");
}

#[test]
fn the_face_the_rotary_stands_on_is_judged_about_the_stated_pivot_too() {
    // The standing clause (`posting_swing_standing.rs`) takes the same
    // pivot. Case 2's boxes on the A alone, whose line stands `h` over a
    // face: the sweep about the WCS origin clears it, the real one does not.
    let up = PLATE[2] - A_OVER_FACE;
    let from_wcs = BLOCK[1].hypot(200.0);
    let from_pivot = BLOCK[1].hypot(200.0 + up);
    let h = from_pivot + MARGIN_MM - 1.0;
    assert!(h - from_wcs >= MARGIN_MM);
    let mut m = trunnion(300.0, false);
    for a in m.axes.iter_mut().filter(|a| a.name == "A") {
        a.axis_to_table = Some(h);
    }
    let (world, mut history) = job(m, 0.0, 200.0);
    let face = |r: &GateReport| -> Vec<String> {
        r.problems.iter().filter(|p| p.contains("into the face the rotary stands on")).cloned().collect()
    };
    let report = posting::verification_report(&world);
    assert!(face(&report).is_empty() && not_stated(&report), "{report:?}");
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state the pivot");
    let report = posting::verification_report(&world);
    let lines = face(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].contains(&format!("sweep {from_pivot:.3} mm about the A centerline")), "{}", lines[0]);
    assert!(lines[0].contains("a clearance of 4.000 mm"), "{}", lines[0]);
    assert!(swing(&report).is_empty(), "the tip is far above: {:?}", report.problems);
}

#[test]
fn the_figure_is_one_undoable_command_that_refuses_bad_input() {
    let (world, mut history) = job(trunnion(230.0, true), 0.0, 200.0);
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), None);
    let v = [1.5, -2.0, 21.0];
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some(v)), "state");
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some(v));
    assert!(history.undo(&world));
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), None, "one undo clears it");
    assert!(history.redo(&world));
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some(v));

    let same = format!("{:?}", refused(SetSetupWcsFromPivot::new(&world, "Setup1", Some(v))));
    assert!(same.contains("already states"), "{same}");
    for bad in [[f64::NAN, 0.0, 0.0], [0.0, f64::NEG_INFINITY, 0.0], [0.0, 0.0, 2.0e5]] {
        let why = format!("{:?}", refused(SetSetupWcsFromPivot::new(&world, "Setup1", Some(bad))));
        assert!(why.contains("WCS origin from the rotary pivot") && why.contains("finite"), "{why}");
    }
    let _ = refused(SetSetupWcsFromPivot::new(&world, "Nope", Some(v)));
    let _ = refused(SetSetupWcsFromPivot::new(&world, "plate", Some(v)));
    assert_eq!(swing_pivot::stated(&world, Some("Setup1")), Some(v), "a refusal writes nothing");

    // A new clamping states its own figure: the datum transfer does not carry it.
    run(&world, &mut history, CreateSetup::new(&world, None, Some("Setup1")), "transfer datum");
    assert_eq!(swing_pivot::stated(&world, Some("Setup2")), None);
}

#[test]
fn the_figure_saves_under_a_version_an_older_reader_refuses() {
    let (world, mut history) = job(trunnion(230.0, true), 0.0, 200.0);
    let plain: Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    assert_eq!(plain["version"], json!(project::PROJECT_VERSION), "a setup that states none keeps the version");
    assert!(!plain.to_string().contains("wcs_from_pivot"));

    let v = [0.0, 0.0, 21.0];
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some(v)), "state");
    let text = project::save_text(&world).expect("save");
    let mut file: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["version"], json!(project::WCS_FROM_PIVOT_PROJECT_VERSION));
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::PROJECT_VERSION) };
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::MODEL_GROUP_PROJECT_VERSION) };
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::RETRACT_FEED_PROJECT_VERSION) };
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::PREDRILLED_ONLY_PROJECT_VERSION) };
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::COARSE_CAUSE_PROJECT_VERSION) };
    const { assert!(project::WCS_FROM_PIVOT_PROJECT_VERSION > project::SHARED_GEOMETRY_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::WCS_FROM_PIVOT_PROJECT_VERSION) };
    let back = new_world();
    project::open(&back, &text).expect("the file reloads");
    assert_eq!(swing_pivot::stated(&back, Some("Setup1")), Some(v));
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-stable");
    // The reloaded document is judged as the saved one: refused about the pivot.
    assert_eq!(swing(&posting::verification_report(&back)).len(), 1);

    // A file whose figure no command would accept is corrupt, by name.
    let mut hit = 0;
    for e in file["entities"].as_array_mut().expect("entities") {
        if e.get("setup").is_some_and(Value::is_object) {
            e["setup"]["wcs_from_pivot"] = json!([0.0, 0.0, 1.0e9]);
            hit += 1;
        }
    }
    assert_eq!(hit, 1, "one setup");
    let err = project::open(&new_world(), &file.to_string()).expect_err("refused");
    assert!(err.to_string().contains("WCS origin from the rotary pivot"), "{err}");
}

/// Add a second tool of total length `len` (nose to tip) and a second face op
/// on the same block so a tool change occurs with the table as `Setup1` left it.
fn add_second_face(world: &World, history: &mut History, tool_name: &str, len: f64, top: f64) {
    let mut t = catalog_tool(TOOL);
    t.flute_len = 15.0;
    t.shank_len = 15.0;
    t.holder_len = len - t.flute_len - t.shank_len;
    assert!(t.holder_len > 0.0, "holder absorbs the remainder of {len}");
    run(world, history, AddTool::new(world, tool_name, t), "second tool");
    let mut params = face_params();
    if let OpParams::Face { cut_z, clearance_z, .. } = &mut params {
        *cut_z = Height::fixed(top - 0.5);
        *clearance_z = Height::fixed(top + 5.0);
    }
    run(world, history, CreateOperation::new(world, "Face2", tool_name, SrcRef::Stock, params), "second face");
    run(world, history, GenerateOperation::new(world, "Face2"), "generate second face");
}

fn change_lines(report: &GateReport) -> Vec<&String> {
    report.problems.iter().filter(|p| p.contains("tool change")).collect()
}

#[test]
fn a_second_op_tool_change_measures_work_height_from_the_stated_pivot() {
    // Case 1 (#5455): 100 mm block with WCS on its top, 121 mm above the A line.
    // A second-op tool change puts the incoming tip 120 mm above the A line:
    // 1 mm into the block. Measuring from the WCS origin read height 0 and passed.
    let up1 = 100.0 + PLATE[2] - A_OVER_FACE;
    let mut m1 = trunnion(350.0, true);
    m1.change_drop = Some(100.0);
    let (world, mut history) = job(m1, -100.0, 100.0);
    add_second_face(&world, &mut history, "LONG1", 130.0 + tool_len(), 0.0);
    // Before stating the pivot, WCS Z=0 reads height 0 -> second-op change passes.
    let before = posting::verification_report(&world);
    assert!(change_lines(&before).is_empty() && not_stated(&before), "{before:?}");
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up1])), "state pivot");
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty(), "index swing clears: {:?}", report.problems);
    let lines = change_lines(&report);
    assert_eq!(lines.len(), 1, "Case 1 second-op change strikes block by 1 mm: {:?}", report.problems);
    assert!(lines[0].starts_with("Face2: the tool change to LONG1"), "{}", lines[0]);
    assert!(lines[0].contains("is then 120.000 mm above the A centerline"), "{}", lines[0]);
    assert!(
        lines[0].contains("stand 121.000 mm above it as setup Setup1 holds them, a clearance of -1.000 mm"),
        "{}",
        lines[0]
    );
    assert!(!not_stated(&report), "{:?}", report.not_judged);

    // Case 2 (#5455): 200 mm block with WCS on the plate top, 21 mm above the A line.
    // Second-op change puts the tip 210 mm above the A line: 11 mm into the block
    // (top stands 221 mm above A, not 200 mm).
    let up2 = PLATE[2] - A_OVER_FACE;
    let mut m2 = trunnion(360.0, true);
    m2.change_drop = Some(100.0);
    let (world, mut history) = job(m2, 0.0, 200.0);
    add_second_face(&world, &mut history, "LONG2", 50.0 + tool_len(), 200.0);
    let before = posting::verification_report(&world);
    assert!(change_lines(&before).is_empty() && not_stated(&before), "{before:?}");
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up2])), "state pivot");
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty(), "index swing clears: {:?}", report.problems);
    let lines = change_lines(&report);
    assert_eq!(lines.len(), 1, "Case 2 second-op change strikes block by 11 mm: {:?}", report.problems);
    assert!(lines[0].starts_with("Face2: the tool change to LONG2"), "{}", lines[0]);
    assert!(lines[0].contains("is then 210.000 mm above the A centerline"), "{}", lines[0]);
    assert!(
        lines[0].contains("stand 221.000 mm above it as setup Setup1 holds them, a clearance of -11.000 mm"),
        "{}",
        lines[0]
    );
    assert!(!not_stated(&report), "{:?}", report.not_judged);
}

#[test]
fn a_first_op_tool_change_refusal_names_the_stated_rotary_pivot() {
    // Case 2, stacked rotaries: first-op tool change clears the index swing
    // but fails the change against the swept radius (WCS origin before stating,
    // stated rotary pivot after stating).
    let up = PLATE[2] - A_OVER_FACE;
    let from_wcs = dist([BLOCK[0], BLOCK[1], 200.0]);
    let from_pivot = dist([BLOCK[0], BLOCK[1], 200.0 + up]);
    let mut m = trunnion(320.0, true);
    m.change_drop = Some(100.0);
    let (world, mut history) = job(m, 0.0, 200.0);
    let before = posting::verification_report(&world);
    let lines = change_lines(&before);
    assert_eq!(lines.len(), 1, "{:?}", before.problems);
    assert!(
        lines[0].contains(&format!("sweep {from_wcs:.3} mm (from the WCS origin: more than one rotary turns the work)")),
        "{}",
        lines[0]
    );
    run(&world, &mut history, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0, 0.0, up])), "state pivot");
    let report = posting::verification_report(&world);
    assert!(swing(&report).is_empty(), "index swing clears: {:?}", report.problems);
    let lines = change_lines(&report);
    assert_eq!(lines.len(), 1, "{:?}", report.problems);
    assert!(lines[0].starts_with("Face1: the tool change to "), "{}", lines[0]);
    assert!(
        lines[0].contains(&format!("sweep {from_pivot:.3} mm (from the stated rotary pivot: more than one rotary turns the work)")),
        "{}",
        lines[0]
    );
}
