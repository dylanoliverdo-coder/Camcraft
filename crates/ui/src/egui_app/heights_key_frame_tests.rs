//! #7909: the heights key card and the operation page's height rows give
//! one Z for one height, in the setup's work offset, and the card names that
//! frame. A self-made block (model Z 0..20, stock top 22) with the work zero
//! at the stock top, and the same block with the work zero at the model
//! origin, where no number moves.
//! Provenance: our own tests over RS-274 work-offset semantics; no vendor
//! material.
//! Gate map: covers ui::egui_app::heights_key.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// The issue's heights: Clearance 47, Retract 32, Top 20, Bottom 0 (model Z).
fn contour() -> OpParams {
    let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), contour_kind());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
        *clearance_z = Height::fixed(47.0);
        *retract_z = Height::fixed(32.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(0.0);
    }
    params
}

fn contour_kind() -> usize {
    camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "2D Contour").expect("2D Contour")
}

/// A 20 mm block in a 22 mm stock (top at Z 22), one 2D Contour shown;
/// the work zero at `wcs_z`, or never placed.
fn block(wcs_z: Option<f64>) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 40.0, dy: 40.0, dz: 22.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, TOOL, em).expect("tool"));
    let part = ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 20.0)));
    state.history.execute(&state.world, part);
    if let Some(z) = wcs_z {
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    }
    let params = contour();
    let op = CreateOperation::new(&state.world, "C1", TOOL, SrcRef::Stock, params.clone()).expect("operation");
    state.history.execute(&state.world, op);
    state.op_ui.name = "C1".into();
    state.op_ui.tool = TOOL.into();
    state.op_ui.params = params;
    run(&mut state, CommandKind::Select(Some("C1".into())));
    state
}

/// The number of a shown value ("Z -2.000 mm" -> -2.0).
fn number(text: &str) -> f64 {
    let head = text.trim_start_matches("Z ").split_whitespace().next().unwrap_or_default();
    head.parse().unwrap_or_else(|_| panic!("a number at the start of {text:?}"))
}

/// Each key row beside the page's folded Heights summary of the same height.
fn key_and_page(state: &State) -> Vec<(String, f64, f64)> {
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &state.op_ui.params else { panic!("a contour") };
    let setup = crate::interact::shown_setup(state);
    let page = |h: &Height| crate::egui_app::heights_row::summary_z(&state.world, setup.as_deref(), Some(&SrcRef::Stock), None, h);
    let rows = super::rows(state);
    assert_eq!(rows.len(), 4, "four planes: {rows:?}");
    rows.iter()
        .map(|row| {
            let h = match row.name.as_str() {
                "Clearance" => clearance_z,
                "Retract" => retract_z,
                "Top" => top_z,
                "Bottom" => bottom_z,
                other => panic!("an unexpected row {other}"),
            };
            (row.name.clone(), number(&row.value), number(&page(h).0))
        })
        .collect()
}

/// #7909 (1): with the work zero at the stock top, the key and the page give
/// the same Z for each height - the program Z, "Top -2 / Bottom -22".
#[test]
fn the_key_and_the_page_give_one_z_for_one_height() {
    let state = block(Some(22.0));
    let rows = key_and_page(&state);
    for (name, key, page) in &rows {
        assert!((key - page).abs() < 0.006, "{name}: key {key} but the page {page}: {rows:?}");
    }
    let want = [("Clearance", 25.0), ("Retract", 10.0), ("Top", -2.0), ("Bottom", -22.0)];
    for (name, z) in want {
        assert!(rows.iter().any(|(n, key, _)| n == name && (key - z).abs() < 1e-9), "{name} {z}: {rows:?}");
    }
}

/// #7909 (1): the key names the frame its values are in - the work offset
/// the page's rows name ("= Z ... in G54").
#[test]
fn the_key_names_the_work_offset_of_its_values() {
    let state = block(Some(22.0));
    let setup = crate::interact::shown_setup(&state);
    let wcs = camcraft_app::setup::wcs_name(&state.world, setup.as_deref());
    assert_eq!(super::frame_name(&state).as_deref(), Some(wcs.as_str()));
    let title = super::title_text("C1", super::frame_name(&state).as_deref());
    assert_eq!(title, format!("HEIGHTS \u{b7} C1 \u{b7} {}", wcs.to_uppercase()));
}

/// #7909: the work zero at the model origin, placed or never placed, moves no
/// number: the key shows the model Z it showed before.
#[test]
fn a_work_zero_at_the_model_origin_moves_no_number() {
    for wcs in [Some(0.0), None] {
        let state = block(wcs);
        let rows = key_and_page(&state);
        let want = [("Clearance", 47.0), ("Retract", 32.0), ("Top", 20.0), ("Bottom", 0.0)];
        for (name, z) in want {
            let row = rows.iter().find(|(n, ..)| n == name).unwrap_or_else(|| panic!("{name}: {rows:?}"));
            assert!((row.1 - z).abs() < 1e-9 && (row.2 - z).abs() < 1e-9, "{wcs:?} {name} {z}: {rows:?}");
        }
    }
}

/// The shown key's title, as painted.
fn title(state: &State) -> String {
    super::title_text(&state.op_ui.name, super::frame_name(state).as_deref())
}

/// #7909 (review of #7924): where the page's rows claim no work offset, the
/// key's title names world Z and its values are the world Z those rows show:
/// a WCS turned about Z, a tilted (pitched) WCS, a lathe.
#[test]
fn the_key_names_world_z_where_the_rows_claim_no_work_offset() {
    let turned = |yaw_deg: f64, pitch_deg: f64| {
        let mut state = block(None);
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 22.0], roll_deg: 0.0, pitch_deg, yaw_deg });
        state
    };
    let lathe = {
        let mut state = block(Some(22.0));
        let machine = camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() };
        let load = camcraft_app::commands::LoadMachine::new(&state.world, "lathe.mch".to_owned(), Some(machine)).expect("lathe");
        state.history.execute(&state.world, load);
        state
    };
    for (case, state) in [("yaw", turned(30.0, 0.0)), ("pitch", turned(0.0, 20.0)), ("lathe", lathe)] {
        assert_eq!(super::frame_name(&state).as_deref(), Some("world Z"), "{case}");
        assert_eq!(title(&state), "HEIGHTS \u{b7} C1 \u{b7} WORLD Z", "{case}");
        let rows = key_and_page(&state);
        for (name, key, page) in &rows {
            assert!((key - page).abs() < 0.006, "{case} {name}: {rows:?}");
        }
        assert!(rows.iter().any(|(n, key, _)| n == "Top" && (key - 20.0).abs() < 1e-9), "{case}: world Z {rows:?}");
    }
}

/// #7909: a tilted operation's values are distances along the tool axis and
/// each says so; the title names no frame.
#[test]
fn a_tilted_operation_names_no_frame_in_the_title() {
    let mut state = block(Some(22.0));
    if let OpParams::Contour { tilt, .. } = &mut state.op_ui.params {
        *tilt = Some(camcraft_app::operation::Tilt { a_deg: -90.0, b_deg: 0.0, origin: [0.0, 0.0, 10.0], basis_version: 1 });
    }
    assert_eq!(super::frame_name(&state), None);
    assert_eq!(title(&state), "HEIGHTS \u{b7} C1");
    let rows = super::rows(&state);
    assert!(!rows.is_empty() && rows.iter().all(|r| r.value.ends_with("along tool axis")), "{rows:?}");
}

/// Every Z word of a posted program, in order.
fn posted_z(text: &str) -> Vec<f64> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('('))
        .filter_map(|line| line.split_once('Z').map(|(_, tail)| tail))
        .filter_map(|tail| {
            let end = tail.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(tail.len());
            tail.get(..end).and_then(|n| n.parse().ok())
        })
        .collect()
}

/// The program Z is display only. With the work zero at Z 22 the operation
/// keeps its typed world heights and its path keeps world Z; the posted
/// program has the very Z that the key, the row and the echo show.
#[test]
fn the_shown_z_is_the_posted_z_and_the_stored_heights_stay() {
    let mut state = block(Some(22.0));
    let mut params = contour();
    if let OpParams::Contour { top_z, bottom_z, .. } = &mut params {
        *top_z = Height::fixed(22.0);
        *bottom_z = Height::fixed(17.0);
    }
    run(&mut state, CommandKind::EditOperationParams { name: "C1".into(), params: params.clone() });
    let generate = camcraft_app::commands::GenerateOperation::new(&state.world, "C1").expect("generate");
    state.history.execute(&state.world, generate);
    state.op_ui.params = params.clone();
    let stored = |state: &State| {
        let e = camcraft_app::model::find_by_name(&state.world, "C1").expect("operation");
        let op = camcraft_app::model::operation_of(&state.world, &e).expect("parameters");
        let path = camcraft_app::model::toolpath_of(&state.world, &e).expect("path").path;
        (format!("{:?}", op.params), path)
    };
    let post = |state: &State| camcraft_app::posting::post_setup_unwritten(&state.world).expect("the program posts").program;
    let (before, text) = (stored(&state), post(&state));

    let rows = super::rows(&state);
    let shown = |name: &str| rows.iter().find(|r| r.name == name).map(|r| r.value.clone()).expect("a key row");
    assert_eq!((shown("Clearance").as_str(), shown("Top").as_str(), shown("Bottom").as_str()), ("Z +25.000 mm", "Z +0.000 mm", "Z -5.000 mm"));
    let setup = crate::interact::shown_setup(&state);
    let bottom = Height::fixed(17.0);
    let line = crate::egui_app::heights_row::result(&state.world, setup.as_deref(), None, None, &bottom).text;
    assert!(line.starts_with("= Z -5.000 in "), "{line}");
    assert_eq!(crate::operations::height_echo(&state.world, setup.as_deref(), None, None, &bottom), format!("({line})"));

    let zs = posted_z(&text);
    let low = zs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((low + 5.0).abs() < 1e-9, "the program cuts to the shown Bottom: {zs:?}");
    assert!(zs.iter().any(|z| (z - 25.0).abs() < 1e-9), "and travels at the shown Clearance: {zs:?}");
    let after = stored(&state);
    assert_eq!(after.0, format!("{params:?}"), "the stored heights are the typed world heights");
    assert_eq!(before, after, "the path keeps world Z");
    let world_low = after.1.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((world_low - 17.0).abs() < 1e-9, "world Z in the path: {world_low}");
    assert_eq!(post(&state), text, "reading the heights changes no posted byte");
}

/// The number that is typed in a height field is the Z that the program
/// posts (4m: measured on the posted words, not on the line of the page that
/// shares the conversion). The work zero is placed at several heights and the
/// part lies turned about X in a second setup; where the page claims no
/// program Z (a turned or flipped zero) it types world Z and says so.
#[test]
fn a_typed_program_z_is_the_posted_z_with_a_moved_work_zero_and_a_turned_setup() {
    use crate::egui_app::heights_row::{field_shift, shifted_field};
    let mut measured = Vec::new();
    for (turn, zero) in [(0.0, 22.0), (0.0, 12.5), (0.0, -3.3), (180.0, 22.0), (30.0, 22.0), (90.0, 22.0)] {
        let case = format!("turn {turn}, work zero {zero}");
        let mut state = block(None);
        let c = camcraft_app::commands::CreateSetup::new(&state.world, None, None).expect("a setup");
        state.history.execute(&state.world, c);
        let setup = camcraft_app::setup::setups(&state.world).into_iter().map(|s| s.0).next_back().expect("a setup");
        run(&mut state, CommandKind::ActivateSetup(Some(setup.clone())));
        if turn != 0.0 {
            run(&mut state, CommandKind::AlignPart { setup: setup.clone(), angles: [turn, 0.0, 0.0], pivot: Default::default() });
        }
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, zero], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        let to_setup = camcraft_app::commands::SetOperationSetup::new(&state.world, "C1", Some(setup.as_str())).expect("the setup of C1");
        state.history.execute(&state.world, to_setup);
        let shift = field_shift(&state.world, Some(&setup), None, &Height::fixed(0.0));
        let claimed = crate::egui_app::heights_row::program_z(&state.world, Some(&setup), 0.0).is_some();
        let stored = |program_z: f64| {
            let mut z = 0.0;
            shifted_field(&mut z, shift, |v| *v = program_z);
            Height::fixed(z)
        };
        let mut params = contour();
        if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
            // The planes of the block, 47 / 32 / 22 / 17 in the part, typed as
            // the program Z that the line under the field shows.
            (*clearance_z, *retract_z, *top_z, *bottom_z) = (stored(47.0 - zero), stored(32.0 - zero), stored(22.0 - zero), stored(17.0 - zero));
        }
        run(&mut state, CommandKind::EditOperationParams { name: "C1".into(), params });
        let generate = match camcraft_app::commands::GenerateOperation::new(&state.world, "C1") {
            Ok(generate) => generate,
            Err(why) => {
                assert!(turn != 0.0, "{case}: the generator refuses an upright part: {why}");
                measured.push(format!("{case}: generator refuses: {why}"));
                continue;
            }
        };
        state.history.execute(&state.world, generate);
        let posted = match camcraft_app::posting::post_setup_unwritten(&state.world) {
            Ok(posted) => posted,
            Err(why) => {
                assert!(turn != 0.0, "{case}: the post refuses an upright part: {why}");
                measured.push(format!("{case}: post refuses: {why}"));
                continue;
            }
        };
        let zs = posted_z(&posted.program);
        let low = zs.iter().copied().fold(f64::INFINITY, f64::min);
        if claimed {
            // The home word at the end of the program (Z 0) is no cut.
            let (cut, clear) = (17.0 - zero, 47.0 - zero);
            assert!(zs.iter().any(|z| (z - cut).abs() < 1e-9), "{case}: the program cuts to the typed Z: {zs:?}");
            assert!(zs.iter().all(|z| *z > cut - 1e-9 || z.abs() < 1e-9), "{case}: and goes no deeper: {zs:?}");
            assert!(zs.iter().any(|z| (z - clear).abs() < 1e-9), "{case}: and travels at the typed Clearance: {zs:?}");
        } else {
            assert_eq!(shift, 0.0, "{case}: no program Z is claimed, so the field types world Z");
        }
        measured.push(format!("{case}: claimed {claimed}, low {low}"));
    }
    assert!(measured.iter().filter(|m| m.contains("low")).count() >= 3, "too few cases were measured: {measured:#?}");
    // The verdict of each case, for the log of the run.
    eprintln!("POSTED-Z MATRIX {measured:#?}");
}
