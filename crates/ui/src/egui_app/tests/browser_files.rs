//! #1431 in the shell: the browser build's file commands. Save and Save
//! As hand the project text to a download and mark the document clean;
//! Post hands over the same gated program (a refused post offers
//! nothing); the commands that need a picker or a folder are darkened on
//! the ribbon with the reason as their tip and refused by name on the
//! status line, never a silent no-op. `State::browser_build` stands in for
//! the wasm32 target; the native half of `browser_files` records offers.
//! #1437: the setup sheet, tool list, stock STL and tool library exports
//! download the bytes the desktop writes.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::browser_files, ui::state (state_browser), ui::unsaved, ui::egui_app::panes.

use egui_kittest::kittest::NodeT;

use super::*;
use crate::browser_files::{self, NEEDS_PICKER, NO_FOLDER};

fn browser_harness() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.browser_build = true;
    let _ = browser_files::take_offered();
    h
}

/// The seed's contour as a 0.5 mm top skim, regenerated: a program the
/// gate posts (the seed as shipped is refused, `post_refusal.rs`).
fn make_the_seed_postable(h: &mut Harness<'static, ShellUi>) {
    let mut skim = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        model::operation_of(&st.world, &e).expect("op").params.clone()
    };
    if let OpParams::Contour { bottom_z, .. } = &mut skim {
        *bottom_z = Height::fixed(29.5);
    }
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: skim });
    pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run();
}

#[test]
fn the_ribbon_keeps_open_live_in_the_browser() {
    let mut h = browser_harness();
    h.run();
    let st = &h.state().state;
    // #31: Open model and Open project run the browser's async picker.
    for c in [Cmd::Model, Cmd::Project] {
        assert!(panes::enabled(c, st), "{c:?} runs the picker in the browser");
        assert!(panes::browser_refusal(c, st).is_none(), "{c:?}");
    }
    for c in [Cmd::Save, Cmd::SaveAs, Cmd::Post, Cmd::New] {
        assert!(panes::enabled(c, st), "{c:?} runs in the browser");
    }
    let mut desk = State::new();
    desk.browser_build = false;
    for c in [Cmd::Model, Cmd::Project, Cmd::Post] {
        assert!(panes::enabled(c, &desk), "{c:?} is live on the desktop");
        assert!(panes::browser_refusal(c, &desk).is_none());
    }
}

#[test]
fn a_picker_the_browser_lacks_is_refused_by_name_not_ignored() {
    // Open model / Open project and Load machine / Load post are not here:
    // they run the browser's picker (#31, #2950; natively they would open
    // rfd's dialog in the test).
    let mut h = browser_harness();
    for action in [CommandKind::ImportFixtureDialog, CommandKind::SelectThemeDialog] {
        h.state_mut().state.status.clear();
        h.state_mut().state.pending.push_back(action);
        h.run();
        let st = &h.state().state;
        assert_eq!(st.status, NEEDS_PICKER);
        assert!(st.unsaved_prompt.is_none(), "a refusal never asks about unsaved changes");
    }
    // The direct calls (tool library, tool body) refuse the same way.
    h.state_mut().state.import_tool_library_dialog();
    assert_eq!(h.state().state.status, NEEDS_PICKER);
    assert!(browser_files::take_offered().is_empty(), "nothing was downloaded");
}

#[test]
fn save_downloads_the_project_text_and_marks_the_document_clean() {
    let mut h = browser_harness();
    make_the_seed_postable(&mut h);
    assert!(h.state().state.history.is_dirty(), "the edit dirtied the document");
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectDialog);
    h.run();
    let st = &h.state().state;
    let want = camcraft_app::project::save_text(&st.world).expect("project text");
    let offered = browser_files::take_offered();
    assert_eq!(offered.len(), 1, "one download (status: {})", st.status);
    let (name, bytes, mime) = &offered[0];
    assert_eq!(name, "untitled.cc");
    assert_eq!(mime, "application/json");
    assert_eq!(String::from_utf8_lossy(bytes), want, "the download is what Save writes on the desktop");
    assert!(!st.history.is_dirty(), "the downloaded document is clean");
    assert_eq!(st.status, "saved untitled.cc (downloaded)");
    assert_eq!(st.window_title(), "CamCraft - untitled.cc");

    // Save As asks for the name (the native stand-in answers the default).
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectAsDialog);
    h.run();
    let again = browser_files::take_offered();
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].0, "untitled.cc");
}

#[test]
fn an_opened_camproj_saves_under_its_name_and_save_as_offers_cc() {
    // #7166: a plain Save keeps the old name the user opened; Save As
    // offers the `.cc` name (the native stand-in answers the default).
    let mut h = browser_harness();
    h.state_mut().state.project_path = Some(std::path::PathBuf::from("job.camproj"));
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectDialog);
    h.run();
    let saved = browser_files::take_offered();
    assert_eq!(saved.len(), 1, "one download (status: {})", h.state().state.status);
    assert_eq!(saved[0].0, "job.camproj");
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectAsDialog);
    h.run();
    let again = browser_files::take_offered();
    assert_eq!(again.len(), 1, "one download (status: {})", h.state().state.status);
    assert_eq!(again[0].0, "job.cc");
}

#[test]
fn post_downloads_the_gated_program_and_a_refusal_offers_nothing() {
    let mut h = browser_harness();
    // The seed as shipped is refused by the gate: no download, the
    // refusal window holds the reason.
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run();
    {
        let st = &h.state().state;
        assert!(st.status.starts_with("Post refused"), "status: {}", st.status);
        assert!(st.post_refusal.is_some(), "the reason gets its window");
        assert!(browser_files::take_offered().is_empty(), "a refused post offers nothing");
    }
    make_the_seed_postable(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run();
    let st = &h.state().state;
    let offered = browser_files::take_offered();
    assert_eq!(offered.len(), 1, "one program (status: {})", st.status);
    let (name, bytes, mime) = &offered[0];
    assert!(name.ends_with(".nc"), "{name}");
    assert_eq!(mime, "text/plain");
    let view = st.post_view.as_ref().expect("the viewer shows the program");
    assert_eq!(String::from_utf8_lossy(bytes), view.program, "the viewer shows what was downloaded");
    assert!(st.status.contains("(downloaded)"), "status: {}", st.status);
    assert!(st.post_refusal.is_none(), "a program went out: the old refusal retires");
}

#[test]
fn a_per_op_post_is_refused_in_the_browser_and_the_cell_says_why() {
    let mut h = browser_harness();
    h.state_mut().state.pending.push_back(CommandKind::SetPerOpOutput(true));
    h.run();
    assert!(!panes::enabled(Cmd::Post, &h.state().state));
    assert_eq!(panes::tip_of(Cmd::Post, &h.state().state), NO_FOLDER);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run();
    assert_eq!(h.state().state.status, NO_FOLDER);
    assert!(browser_files::take_offered().is_empty());
}

#[test]
fn a_file_button_is_greyed_with_its_reason_in_the_browser() {
    let mut h = Harness::new_ui(|ui| {
        // #2950: Load machine is live in the browser now; Import fixture is not.
        let _ = browser_files::button(ui, Some(NEEDS_PICKER), "Import fixture…", "");
        let _ = browser_files::button(ui, None, "Built-in", "");
    });
    h.run();
    assert!(h.get_by_label("Import fixture…").accesskit_node().is_disabled(), "greyed in the browser");
    assert!(!h.get_by_label("Built-in").accesskit_node().is_disabled(), "a live button stays live");
}

#[test]
fn browser_shell_initializes_app_logging() {
    let src = include_str!("../shell_web.rs");
    assert!(
        src.contains("camcraft_app::logging::init()"),
        "shell_web must initialize camcraft_app logging so app tracing reaches the browser console"
    );
    // The pending-stock repaint is a behavior test in view_pass:
    // a_browser_frame_repaints_while_cpu_stock_work_is_pending.
}

// #1437: the setup sheet, tool list, machined stock and tool library
// exports download in the browser - the same bytes the desktop writes.

/// A temp path unique to this process and test.
fn temp_file(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-1437-{}-{name}", std::process::id()))
}

/// What the desktop writes to a temp `name` when `write` runs, read back.
fn desktop_bytes(st: &mut State, name: &str, write: impl FnOnce(&mut State, std::path::PathBuf)) -> Vec<u8> {
    st.browser_build = false;
    let path = temp_file(name);
    write(st, path.clone());
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("the desktop wrote nothing ({}): {e}", st.status));
    let _ = std::fs::remove_file(&path);
    bytes
}

/// The one download offered since the last take.
fn one_offer(st: &State) -> (String, Vec<u8>, String) {
    let mut offered = browser_files::take_offered();
    assert_eq!(offered.len(), 1, "one download (status: {})", st.status);
    offered.remove(0)
}

#[test]
fn setup_sheet_downloads_the_sheets_the_desktop_writes() {
    let mut h = browser_harness();
    h.state_mut().state.pending.push_back(CommandKind::SetupSheetDialog);
    h.run();
    let st = &mut h.state_mut().state;
    let (name, bytes, mime) = one_offer(st);
    assert_eq!((name.as_str(), mime.as_str()), ("setup-sheets.txt", "text/plain"));
    assert!(st.status.contains("(downloaded)"), "status: {}", st.status);
    let desk = desktop_bytes(st, "sheets.txt", |st, path| {
        st.pending.push_back(CommandKind::SetupSheetFile(path));
        st.drain_actions();
    });
    assert!(!bytes.is_empty());
    assert_eq!(bytes, desk, "the download is what the desktop writes");
}

#[test]
fn tool_list_downloads_the_csv_the_desktop_writes() {
    let mut h = browser_harness();
    h.state_mut().state.pending.push_back(CommandKind::ToolListExportDialog(None));
    h.run();
    let st = &mut h.state_mut().state;
    let (name, bytes, mime) = one_offer(st);
    assert!(name.ends_with("-tools.csv"), "{name}");
    assert_eq!(mime, "text/csv");
    let desk = desktop_bytes(st, "tools.csv", |st, path| {
        st.pending.push_back(CommandKind::ToolListExportFile { setup: None, path });
        st.drain_actions();
    });
    assert!(String::from_utf8_lossy(&bytes).starts_with("T,Tool,"), "a CSV with its header");
    assert_eq!(bytes, desk, "the download is what the desktop writes");
}

#[test]
fn tool_library_downloads_the_library_the_desktop_writes() {
    let mut h = browser_harness();
    h.state_mut().state.export_tool_library_dialog();
    let st = &mut h.state_mut().state;
    let (name, bytes, mime) = one_offer(st);
    assert_eq!((name.as_str(), mime.as_str()), ("tools.camtools", "application/json"));
    let desk = desktop_bytes(st, "tools.camtools", |st, path| st.export_tool_library_to(&path));
    assert_eq!(bytes, desk, "the download is what the desktop writes");
}

/// The smallest program the field engine extracts (`app` stock_export's
/// fixture): a 12x12x20 box faced to z 18 over a 12x12x18 model.
fn faced_state() -> State {
    use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel, SetStock};
    use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
    use camcraft_app::operation::SrcRef;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let mut st = State::new();
    let w = &st.world;
    let loc = Location { pos: Point3::ZERO, rot: IDENTITY_Q };
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog entry");
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(18.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    };
    st.history.execute(w, SetStock::new(w, StockShape::Box { dx: 12.0, dy: 12.0, dz: 20.0 }, loc).expect("box stock"));
    st.history.execute(w, AddTool::new(w, "EM-0400-2FL", tool).expect("catalog tool"));
    st.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-6.0, -6.0, 0.0), Point3::new(6.0, 6.0, 18.0))));
    st.history.execute(w, CreateOperation::new(w, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("create face"));
    st.history.execute(w, GenerateOperation::new(w, "Face1").expect("generate face"));
    st.doc_version += 1;
    st
}

#[test]
fn stock_stl_downloads_the_mesh_the_desktop_writes() {
    let mut st = faced_state();
    assert!(model::find_by_name(&st.world, "Face1").is_some_and(|e| model::toolpath_of(&st.world, &e).is_some()), "the face op is generated");
    st.browser_build = true;
    let _ = browser_files::take_offered();
    st.pending.push_back(CommandKind::ExportStockDialog);
    st.drain_actions();
    assert!(!st.status.starts_with("stock export refused"), "status: {}", st.status);
    let (name, bytes, mime) = one_offer(&st);
    assert_eq!((name.as_str(), mime.as_str()), ("machined-stock.stl", "application/octet-stream"));
    assert!(st.status.contains("(downloaded)"), "status: {}", st.status);
    let desk = desktop_bytes(&mut st, "stock.stl", |st, path| {
        st.pending.push_back(CommandKind::ExportStockFile(path));
        st.drain_actions();
    });
    assert!(!bytes.is_empty());
    assert_eq!(bytes, desk, "the download is what the desktop writes");
}
