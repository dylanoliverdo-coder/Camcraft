//! #9632: a piece with two materials in the window: the row with its answers, the mark at the Stock
//! group, and the line on the stock page.
//! Gate map: covers ui::egui_app::issues_card (one_piece_rows), ui::egui_app::setup_home
//! (checklist::stock), ui::egui_app::stock_material_row.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, SetSetupStockSource, SetStock, SetStockMaterial};
use camcraft_app::operation::{OpParams, SrcRef, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::WorkMaterial;
use camcraft_app::{setup, setup_stock, stock_material};
use egui::accesskit::Role;

use super::*;
use crate::egui_app::issues_card::one_piece_rows;
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::setup_home::checklist;

const STEEL: WorkMaterial = WorkMaterial::MildSteel;
const BRASS: WorkMaterial = WorkMaterial::Brass;
const TWO: [(&str, WorkMaterial); 2] = [("Setup1", STEEL), ("Setup2", BRASS)];

/// Setups on blocks of one size, each after the first with a Face that cuts what the one before leaves behind.
pub(super) fn piece(setups: &[(&str, WorkMaterial)]) -> State {
    let mut st = State::new();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    st.history.execute(&st.world, AddTool::new(&st.world, "T", tool).expect("tool"));
    let face = (0..camcraft_app::operation::KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Face { .. })).expect("a Face");
    for (i, (name, m)) in setups.iter().enumerate() {
        st.history.execute(&st.world, CreateSetup::new(&st.world, Some(name), None).expect("setup"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
        st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(*m)).expect("material"));
        if i > 0 {
            st.history.execute(&st.world, SetSetupStockSource::new(&st.world, name, StockSource::FromPrevious).expect("source"));
            st.history.execute(&st.world, CreateOperation::new(&st.world, &format!("Op{}", i + 1), "T", SrcRef::Stock, face.clone()).expect("operation"));
        }
    }
    st.doc_version += 1;
    st
}

pub(super) fn window(st: State) -> H {
    let mut h = seeded();
    h.state_mut().state = st;
    h.run_steps(4);
    open_card(&mut h);
    h.run_steps(3);
    h
}

pub(super) fn row(st: &State) -> Option<IssueRow> {
    let mut found: Vec<_> = rows::collect(st).into_iter().filter(|r| r.title().starts_with("One piece, ")).collect();
    assert!(found.len() < 2, "{found:?}");
    found.pop()
}

pub(super) fn says(st: &State) -> Vec<Option<WorkMaterial>> {
    setup::names(&st.world).iter().map(|n| stock_material::of_setup(&st.world, Some(n))).collect()
}

pub(super) fn marked(st: &State, name: &str) -> bool {
    matches!(checklist::stock(st, Some(name)).0, Check::Issue)
}

pub(super) fn active(st: &mut State, name: &str) {
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(name)).expect("active"));
    st.doc_version += 1;
}

fn press(h: &mut H, pos: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
}

/// The rectangle of a button of the row.
fn button(h: &H, words: &str) -> egui::Rect {
    // Each row has its own Report; this row is the first one.
    h.get_all_by_role_and_label(Role::Button, words).map(|b| b.rect()).min_by(|a, b| a.top().total_cmp(&b.top())).expect("the button")
}

#[test]
fn the_row_names_the_setups_and_stops_the_post() {
    let st = piece(&TWO);
    let row = row(&st).expect("the row");
    assert_eq!(row.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass.");
    assert!(row.subtitle().ends_with(" \u{b7} Setup2 cuts what Setup1 leaves behind"), "{}", row.subtitle());
    assert!(row.level == Level::Failed && row.say.stops && !row.say.waits, "{row:?}");
    assert!(row.cause.starts_with("One piece, two materials: ") && row.cause.contains("let Setup2 start from its own stock"), "{}", row.cause);
    // The page of Setup2 has the same source.
    assert_eq!(setup_stock::describe(&st.world, "Setup2").as_deref(), Some("What Setup1 leaves behind"));
    assert!(marked(&st, "Setup1") && marked(&st, "Setup2"));
}

/// Each answer is one undo step, by a click of the pointer, and the active setup stays. The buttons
/// stand beside Report in a window of 1366 x 768, in the order of the row.
#[test]
fn each_button_is_one_answer_in_one_step() {
    let cases = [("Mild steel for both", vec![Some(STEEL); 2]), ("Brass for both", vec![Some(BRASS); 2]), ("Setup2 has its own stock", vec![Some(STEEL), Some(BRASS)])];
    for (words, after) in cases {
        let mut st = piece(&TWO);
        active(&mut st, "Setup1");
        let mut h = window(st);
        let places = ["Mild steel for both", "Brass for both", "Setup2 has its own stock", "Report"].map(|w| button(&h, w));
        assert!(places.windows(2).all(|p| p[0].right() <= p[1].left() && (p[0].center().y - p[1].center().y).abs() < 1.0), "{places:?}");
        let (text, steps) = (camcraft_app::project::save_text(&h.state().state.world).expect("save"), h.state().state.history.done_len());
        let at = button(&h, words).center();
        h.hover_at(at);
        h.run_steps(1);
        press(&mut h, at, true);
        h.run_steps(1);
        press(&mut h, at, false);
        h.run_steps(3);
        let st = &mut h.state_mut().state;
        assert_eq!((says(st), row(st), st.history.done_len()), (after, None, steps + 1), "{words}: {}", st.status.as_str());
        assert!(st.status.starts_with(words), "{}", st.status.as_str());
        assert_eq!(setup::active(&st.world).as_deref(), Some("Setup1"));
        assert!(!marked(st, "Setup1") && !marked(st, "Setup2"));
        if words == "Setup2 has its own stock" {
            assert_eq!(setup_stock::stored(&st.world, "Setup2"), Some(StockSource::Own));
        }
        assert!(st.history.undo(&st.world));
        st.doc_version += 1;
        assert_eq!(camcraft_app::project::save_text(&st.world).expect("save"), text);
        assert!(row(st).is_some());
    }
}

/// The live session changes the document between the press and the release: the click says what
/// the user saw, so nothing is written, and a line says why.
#[test]
fn a_change_under_the_pointer_writes_nothing() {
    for words in ["Brass for both", "Setup2 has its own stock"] {
        let mut h = window(piece(&TWO));
        let at = button(&h, words).center();
        h.hover_at(at);
        h.run_steps(1);
        press(&mut h, at, true);
        h.run_steps(1);
        let st = &mut h.state_mut().state;
        let copper = SetStockMaterial::of(&st.world, Some("Setup1"), Some(WorkMaterial::Copper)).expect("copper");
        st.history.execute(&st.world, copper);
        st.doc_version += 1;
        h.run_steps(2);
        let steps = h.state().state.history.done_len();
        press(&mut h, at, false);
        h.run_steps(3);
        let st = &h.state().state;
        assert_eq!((says(st), st.history.done_len()), (vec![Some(WorkMaterial::Copper), Some(BRASS)], steps), "{words}");
        assert!(st.status.contains("changed before the click. Nothing was written"), "{words}: {}", st.status.as_str());
        assert_eq!(setup_stock::stored(&st.world, "Setup2"), Some(StockSource::FromPrevious));
    }
}

/// The same row in another document is another piece.
#[test]
fn an_answer_does_not_reach_another_document() {
    let mut h = window(piece(&TWO));
    let fix = row(&h.state().state).expect("the row").fix;
    let st = &mut h.state_mut().state;
    let Fix::OnePiece(ask) = fix else { panic!("{fix:?}") };
    let brass = one_piece_rows::answered(&ask, one_piece_rows::Answer::Material(BRASS));
    let other = one_piece_rows::in_document(&brass, "another document");
    crate::egui_app::issues_card::apply(st, Fix::OnePiece(Box::new(other)));
    assert_eq!(says(st), [Some(STEEL), Some(BRASS)]);
    assert!(st.status.contains("Nothing was written"), "{}", st.status.as_str());
    crate::egui_app::issues_card::apply(st, Fix::OnePiece(Box::new(brass)));
    assert_eq!(says(st), [Some(BRASS); 2]);
}

/// Three setups: one row for the piece, with one button for each material.
#[test]
fn three_setups_are_one_row() {
    let mut h = window(piece(&[("Setup1", STEEL), ("Setup2", BRASS), ("Setup3", BRASS)]));
    let st = &h.state().state;
    assert_eq!(row(st).expect("the row").title(), "One piece, two materials: Setup1 says Mild steel, Setup2 and Setup3 say Brass.");
    h.get_by_role_and_label(Role::Button, "Mild steel for all").click();
    h.run_steps(3);
    assert_eq!((says(&h.state().state), row(&h.state().state)), (vec![Some(STEEL); 3], None));
}

/// Two parts, the second one turned: nobody picked what it starts from. The page has "What Setup1
/// leaves behind" marked, as the row says, and the third answer makes it "Its own stock".
#[test]
fn a_second_part_that_nobody_picked_a_source_for() {
    let mut st = piece(&TWO[..1]);
    let cube = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::new(-20.0, -20.0, 0.0), camcraft_app::geometry::Point3::new(20.0, 20.0, 15.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("part", cube));
    let face = (0..camcraft_app::operation::KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Face { .. })).expect("a Face");
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup2"), None).expect("setup"));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
    st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(BRASS)).expect("material"));
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Op2", "T", SrcRef::Stock, face).expect("operation"));
    st.doc_version += 1;
    assert!(row(&st).is_none(), "held in the same way, and nothing cuts in Setup1");
    st.history.execute(&st.world, AlignPartToSetup::angles(&st.world, "Setup2", [180.0, 0.0, 0.0]).expect("turn"));
    st.doc_version += 1;
    st.ui_target = UiTarget::Stock;
    let mut h = window(st);
    assert_eq!(setup_stock::stored(&h.state().state.world, "Setup2"), None, "nobody picked");
    let marked = |h: &H, words: &str| h.get_by_role_and_label(Role::RadioButton, words).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(row(&h.state().state).is_some_and(|r| r.subtitle().ends_with("Setup2 cuts what Setup1 leaves behind")));
    assert!(marked(&h, "What Setup1 leaves behind"));
    h.get_by_role_and_label(Role::Button, "Setup2 has its own stock").click();
    h.run_steps(3);
    assert!(row(&h.state().state).is_none() && !marked(&h, "What Setup1 leaves behind"));
}

/// An empty Setup3 with no stock reads the brass of the document. It is not counted: "for both".
#[test]
fn the_button_does_not_count_an_empty_setup_without_a_stock() {
    let mut st = piece(&TWO);
    st.history.execute(&st.world, camcraft_app::commands::SetWorkMaterial::new(&st.world, Some(BRASS)).expect("document"));
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup3"), None).expect("setup"));
    st.doc_version += 1;
    let mut h = window(st);
    assert!(h.query_by_role_and_label(Role::Button, "Check stock").is_none());
    h.get_by_role_and_label(Role::Button, "Mild steel for both").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!((says(st), row(st)), (vec![Some(STEEL), Some(STEEL), None], None));
}

/// The stock page of each of the two says what the other one has, under the material.
#[test]
fn the_stock_page_says_the_other_material() {
    let mut st = piece(&TWO);
    for (page, line) in [("Setup1", "Setup2 says Brass for the same piece. The post waits until the two agree."), ("Setup2", "Setup1 says Mild steel for the same piece. The post waits until the two agree.")] {
        active(&mut st, page);
        st.ui_target = UiTarget::Stock;
        let mut h = seeded();
        h.state_mut().state = st;
        h.run_steps(4);
        assert!(h.get_by_label(line).rect().top() > h.get_by_role_and_label(Role::ComboBox, "Workpiece material").rect().top(), "{page}");
        st = std::mem::take(&mut h.state_mut().state);
    }
    let own = SetSetupStockSource::new(&st.world, "Setup2", StockSource::Own).expect("own");
    st.history.execute(&st.world, own);
    st.doc_version += 1;
    let mut h = seeded();
    h.state_mut().state = st;
    h.run_steps(4);
    assert!(h.query_by_label_contains("for the same piece").is_none());
}

/// The pieces are read once for each change of the document.
#[test]
fn a_still_frame_reads_no_piece() {
    let mut st = piece(&TWO);
    let first = one_piece_rows::pieces(&st);
    assert!(std::sync::Arc::ptr_eq(&first, &one_piece_rows::pieces(&st)));
    st.doc_version += 1;
    assert!(!std::sync::Arc::ptr_eq(&first, &one_piece_rows::pieces(&st)));
}

/// The Post command of the window is held too, with the words of the gate.
#[test]
fn the_window_posts_nothing() {
    let mut st = piece(&TWO);
    let cube = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::new(-20.0, -20.0, 0.0), camcraft_app::geometry::Point3::new(20.0, 20.0, 35.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("part", cube));
    let made = camcraft_app::commands::GenerateOperation::new(&st.world, "Op2").expect("generate");
    st.history.execute(&st.world, made);
    st.doc_version += 1;
    let file = std::env::temp_dir().join(format!("camcraft-9632-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut h = seeded();
    h.state_mut().state = st;
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(file.clone()));
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().state.post_refusal.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let shown = h.state().state.post_refusal.as_ref().expect("a refusal").shown().to_string();
    assert!(shown.contains("one piece, two materials: Setup1 says Mild steel, Setup2 says Brass"), "{shown}");
    assert!(!file.exists());
}

/// Setup2 states no material: a review with the two answers, and the post is not held.
#[test]
fn a_setup_with_no_material_is_a_review() {
    let silent = |st: &State| rows::collect(st).into_iter().find(|r| r.title() == "Setup2 states no material. Setup1 says Mild steel for the same piece.");
    for (words, after) in [("Mild steel for Setup2", Some(STEEL)), ("Setup2 has its own stock", None)] {
        let mut st = piece(&TWO);
        st.history.execute(&st.world, SetStockMaterial::of(&st.world, Some("Setup2"), None).expect("none"));
        st.doc_version += 1;
        let found = silent(&st).expect("the row");
        assert_eq!(found.subtitle(), "Review \u{b7} its tools do not take their numbers for Mild steel");
        assert!(found.level == Level::Review && !found.say.stops && row(&st).is_none());
        assert!(!marked(&st, "Setup2"), "the post does not wait");
        let mut h = window(st);
        h.get_by_role_and_label(Role::Button, words).click();
        h.run_steps(3);
        let st = &h.state().state;
        assert_eq!((says(st)[1], silent(st)), (after, None), "{words}: {}", st.status.as_str());
    }
    // Without a stock of its own there is no place for the material: the button opens the stock.
    let mut st = piece(&TWO);
    st.history.execute(&st.world, SetStockMaterial::of(&st.world, Some("Setup2"), None).expect("none"));
    let gone = camcraft_app::commands::DeleteEntity::new(&st.world, "Setup2/Stock").expect("the stock");
    st.history.execute(&st.world, gone);
    active(&mut st, "Setup1");
    let mut h = window(st);
    assert!(h.query_by_role_and_label(Role::Button, "Mild steel for Setup2").is_none());
    h.get_by_role_and_label(Role::Button, "Check stock").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!((setup::active(&st.world).as_deref(), matches!(st.ui_target, UiTarget::Stock)), (Some("Setup2"), true));
}

/// Setup2 has no stock of its own and reads the document: only the material that goes on the block is
/// offered, beside the way to the stock. No button writes the document.
#[test]
fn a_setup_without_a_stock_has_the_answers_that_work() {
    let mut st = piece(&[("Setup1", BRASS), ("Setup2", STEEL)]);
    let gone = camcraft_app::commands::DeleteEntity::new(&st.world, "Setup2/Stock").expect("the stock");
    st.history.execute(&st.world, gone);
    st.history.execute(&st.world, camcraft_app::commands::SetWorkMaterial::new(&st.world, Some(STEEL)).expect("document"));
    st.doc_version += 1;
    assert_eq!(row(&st).expect("the row").title(), "One piece, two materials: Setup1 says Brass, Setup2 says Mild steel (document).");
    let mut h = window(st);
    for gone in ["Brass for both", "Setup2 has its own stock"] {
        assert!(h.query_by_role_and_label(Role::Button, gone).is_none(), "{gone}");
    }
    assert!(h.query_by_role_and_label(Role::Button, "Check stock").is_some());
    h.get_by_role_and_label(Role::Button, "Mild steel for both").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!((says(st), row(st), camcraft_app::cutting::material_of(&st.world)), (vec![Some(STEEL), None], None, Some(STEEL)));
}

/// A file in which a setup beside the piece has the stock of Setup1: no button gives that stock a
/// material, and the row says why.
#[test]
fn a_shared_stock_has_no_button() {
    let mut st = piece(&TWO);
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup3"), None).expect("setup"));
    let mut file: serde_json::Value = serde_json::from_str(&camcraft_app::project::save_text(&st.world).expect("save")).expect("json");
    let three = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup3").expect("Setup3");
    three["setup"]["stock"] = serde_json::json!("Stock");
    three["setup"]["stock_source"] = serde_json::json!("own");
    let st = State::new();
    camcraft_app::project::open(&st.world, &file.to_string()).expect("open");
    let found = row(&st).expect("the row");
    assert!(found.subtitle().ends_with("Setup2 cuts what Setup1 leaves behind; the stock of Setup1 is the one of Setup3 too, which works on another piece"), "{}", found.subtitle());
    let h = window(st);
    assert!(h.query_by_role_and_label(Role::Button, "Brass for both").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Mild steel for both").is_some());
}
