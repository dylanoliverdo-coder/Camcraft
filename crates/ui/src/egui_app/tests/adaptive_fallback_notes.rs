//! #7155: the warning "Adaptive fell back to Offset rings ... the notes
//! name each one and why" points the user to the notes, so the op page's
//! status details show each note that the warning counts
//! (`machining2d::rings_fallbacks`), 2D and 3D (a level's note is said
//! by its Z).
//! Gate map: covers ui::egui_app::op_page (status_text) and
//! ui::egui_app::approach_page (entry_status_lines).
//! Provenance: our own tests; the fixture is the channel of
//! `camcraft-app`'s `strategy_fallback` suite (the user's Milling-test
//! part), no vendor material.

use camcraft_app::commands::{AddTool, GenerateOperation, ImportModel, PasteOperation};
use camcraft_app::machining2d::rings_fallbacks;
use camcraft_app::model;
use camcraft_app::operation::{AreaControls, Containment, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::tools::catalog;

use crate::state::State;

use super::super::approach_page::entry_status_lines;
use super::super::op_page::status_text;

const TOOL: &str = "EM-1000-4FL";
const OP: &str = "Adaptive1";

/// The user's part, a 10 mm tool and a one-level 2D Adaptive round the
/// whole part: the band is too narrow and long for the HSM plan, so the
/// Offset rings cut it (one fallback note).
pub(super) fn channel_state() -> State {
    let mut state = State::new();
    let w = &state.world;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    let imp = ImportModel::new(&path).expect("the user's STEP imports");
    let model_name = imp.name().to_string();
    state.history.execute(w, imp);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    // The one level is 25 mm deep: a 30 mm flute keeps the shank out of the wall.
    let tool = camcraft_app::tools::Tool { flute_len: 30.0, ..tool };
    state.history.execute(w, AddTool::new(w, TOOL, tool).expect("tool"));
    let mut params = crate::operations::quick_params(OpType::Adaptive2D.ordinal());
    let OpParams::Adaptive2D { top_z, bottom_z, stepdown, stepover, clearance_z, .. } = &mut params else {
        panic!("2D Adaptive parameters");
    };
    *top_z = Height::fixed(20.0);
    *bottom_z = Height { reference: HeightReference::BottomOfSelection, offset: 0.0 };
    *stepdown = 25.0;
    *stepover = 4.0;
    *clearance_z = Height::fixed(40.0); // no stock: fixed heights
    let area = AreaControls { containment: Some(Containment::Outside), extension: 4.0, ..Default::default() };
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity(model_name),
        params,
        stamp: None,
        setup: None,
        area,
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    state.history.execute(w, PasteOperation::new(w, OP, op, Vec::new()).expect("op"));
    state.history.execute(w, GenerateOperation::new(w, OP).expect("generate"));
    state.doc_version += 1;
    state
}

fn notes(state: &State) -> Vec<String> {
    let e = model::find_by_name(&state.world, OP).expect("the op");
    model::toolpath_of(&state.world, &e).expect("a path").path.notes
}

/// Mutation: without the `rings_fallbacks` arm of `entry_status_lines`
/// the details carry the warning but not the note it points to.
#[test]
fn the_op_page_shows_each_note_the_fallback_warning_points_to() {
    let state = channel_state();
    let notes = notes(&state);
    let fell: Vec<&String> = notes.iter().filter(|n| rings_fallbacks(std::slice::from_ref(*n)) == 1).collect();
    assert_eq!(fell.len(), 1, "the fixture falls back once: {notes:?}");
    let (_, _, details) = status_text(&state, OP);
    assert!(
        details.iter().any(|d| d.contains("Adaptive fell back to Offset rings on 1 area") && d.contains("the notes name each one")),
        "the warning: {details:?}"
    );
    let note = fell[0];
    assert!(note.starts_with("adaptive: the HSM plan ") && note.contains(" - Offset rings cut "), "{note}");
    assert!(details.contains(&format!("warning: {note}")), "the note itself, area and reason: {details:?}");
    // Said one time, after the warning that points to it.
    let warn_at = details.iter().position(|d| d.contains("Adaptive fell back")).unwrap_or(usize::MAX);
    let note_at = details.iter().position(|d| d.ends_with(note.as_str())).unwrap_or(0);
    assert!(warn_at < note_at, "{details:?}");
    assert_eq!(details.iter().filter(|d| d.ends_with(note.as_str())).count(), 1, "{details:?}");
}

/// A 3D level's fallback note is said by its Z (`machining2d::add_level_notes`)
/// and counts as well; a note that the warning does not count (a trochoid
/// that took over, a note without the "instead") is not a status line.
#[test]
fn a_3d_level_note_and_only_counted_notes_are_shown() {
    let fallback = camcraft_app::machining2d::RINGS_FALLBACK;
    let note = format!("adaptive: the HSM plan left 12% of the area it could not cut within twice the load{fallback}the level at Z -5.000 instead");
    let level = format!("Z -5.000: {note}");
    assert_eq!(rings_fallbacks(std::slice::from_ref(&level)), 1, "{level}");
    assert_eq!(entry_status_lines(std::slice::from_ref(&level)), vec![format!("warning: {level}")]);
    let troch = "adaptive: the HSM plan left 9% of the area - trochoidal loops cut this pocket instead".to_owned();
    let open = note.trim_end_matches(" instead").to_owned();
    assert!(entry_status_lines(&[troch, open]).is_empty());
}

/// The rings of the fallback run slower than the page's feed. The page, the
/// Issues row and the status line after "Generate" say so.
#[test]
fn a_slower_ring_feed_is_a_note_to_look_at_in_the_issues_title() {
    use crate::egui_app::issues_card::rows;
    let mut state = channel_state();
    let e = model::find_by_name(&state.world, OP).expect("the op");
    let mut params = model::operation_of(&state.world, &e).expect("op").params;
    let OpParams::Adaptive2D { optimal_load, .. } = &mut params else { panic!("2D Adaptive") };
    *optimal_load = 0.1;
    state.history.execute(&state.world, camcraft_app::commands::EditOperationParams::new(&state.world, OP, params).expect("edit"));
    state.history.execute(&state.world, GenerateOperation::new(&state.world, OP).expect("generate"));
    state.doc_version += 1;
    let words = camcraft_app::machining2d::ring_feed::RING_FEED_WORDS;
    let slow = notes(&state).into_iter().find(|n| n.contains(words)).expect("the generator says the slower feed");
    let row = rows::collect(&state).into_iter().find(|r| r.operation() == Some(OP)).expect("the row");
    assert!(row.cause.contains(&slow), "{}", row.cause);
    let (_, _, details) = status_text(&state, OP);
    assert!(details.iter().any(|d| d.contains(words)), "{details:?}");
    for n in notes(&state) {
        let n = n.strip_prefix("entry: ").unwrap_or(&n);
        assert!(row.cause.contains(n), "no note of the path is filtered away: {n}");
        assert!(details.iter().any(|d| d.contains(n)), "{n} / {details:?}");
    }
}

/// A drilled through hole reports its depth, as the page states it. The note
/// stands in the list and on the page, and the pill keeps "No issues".
#[test]
fn a_known_quiet_note_is_in_the_list_and_counts_nowhere() {
    use crate::egui_app::issues_card::rows::{self, Counts};
    use camcraft_app::commands::{CreateOperation, SetStock};
    use camcraft_app::geometry::Point3;
    let mut state = State::new();
    let w = &state.world;
    let at = camcraft_app::schema::Location { pos: Point3::new(-20.0, -20.0, -5.0), ..Default::default() };
    state.history.execute(w, SetStock::new(w, camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 15.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
    state.history.execute(w, AddTool::new(w, "DR", tool).expect("tool"));
    let mut params = crate::operations::quick_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, clearance_z, top_z, .. } = &mut params else { panic!("a drill") };
    let xy = camcraft_app::geo2d::Point2::new(0.0, 0.0);
    *holes = vec![camcraft_app::drilling::Hole { xy, radius: 3.0, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false }];
    (*clearance_z, *top_z) = (Height::fixed(30.0), Height::fixed(12.0));
    state.history.execute(w, CreateOperation::new(w, OP, "DR", SrcRef::Stock, params).expect("op"));
    state.history.execute(w, GenerateOperation::new(w, OP).expect("generate"));
    state.doc_version += 1;
    let all = notes(&state);
    assert!(all.iter().any(|n| n.starts_with("through holes run ")), "{all:?}");
    let found = rows::collect(&state);
    let row = found.iter().find(|r| r.operation() == Some(OP)).expect("a row in the list");
    assert!(row.say.quiet && row.cause.contains("through holes run "), "{} / {all:?}", row.cause);
    let others = found.iter().filter(|r| r.operation() != Some(OP)).count();
    assert_eq!(Counts::from_rows(&found).total(), others, "it counts nowhere");
    let (_, _, details) = status_text(&state, OP);
    assert!(details.iter().any(|d| d.contains("through holes run ")), "{details:?}");
}

/// Before/after evidence of the op page with the fallback, dark and
/// light. Opt-in: writes PNGs only when `CAMCRAFT_7155_SHOTS_OUT` names
/// a folder; asserts nothing.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7155_SHOTS_OUT"]
fn render_fallback_notes_evidence_7155() {
    use super::{Harness, ShellUi, ThemeRef, UiTarget, Vec2, frame, theme_set};
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7155_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut sh = ShellUi::blank();
        sh.state = channel_state();
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(OP.into()));
        h.run_steps(6);
        // Open the status band's details (the same collapsed line before and after).
        super::fold_card::click_at(&mut h, egui::pos2(1180.0, 307.0));
        h.render().expect("render").save(out.join(format!("{theme}_op_page.png"))).expect("save image");
    }
}

/// A path that the post holds still shows the
/// note that its rings run at another feed, in the opened row.
#[test]
fn a_held_path_keeps_its_changed_feed_note_in_the_issues_row() {
    use crate::egui_app::issues_card::rows;
    let mut state = channel_state();
    let e = model::find_by_name(&state.world, OP).expect("the op");
    let mut params = model::operation_of(&state.world, &e).expect("op").params;
    let OpParams::Adaptive2D { optimal_load, .. } = &mut params else { panic!("2D Adaptive") };
    *optimal_load = 0.1;
    state.history.execute(&state.world, camcraft_app::commands::EditOperationParams::new(&state.world, OP, params).expect("edit"));
    state.history.execute(&state.world, GenerateOperation::new(&state.world, OP).expect("generate"));
    let mut meta = model::operation_meta_of(&state.world, &e);
    meta.needs_review = vec!["Legacy rest settings were dropped".into()];
    e.entity_view(&state.world).set(meta);
    state.doc_version += 1;
    let slow = notes(&state).into_iter().find(|n| n.contains(camcraft_app::machining2d::ring_feed::RING_FEED_WORDS)).expect("the slower feed is said");
    let row = rows::collect(&state).into_iter().find(|r| r.operation() == Some(OP)).expect("the row");
    assert!(row.cause.contains("Legacy rest settings were dropped"), "the hold is there: {}", row.cause);
    assert!(row.cause.contains(&slow), "the changed feed is not lost behind the hold: {}", row.cause);
}
