//! #9854: "Its own stock" is in force and nobody picked it: what the stock page and the row say, and what a
//! click on that line does.
//! Gate map: covers ui::egui_app::issues_card (one_piece_rows), ui::egui_app::setup_stock_pick,
//! ui::egui_app::stock_material_row.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{CreateOperation, CreateSetup, SetStockMaterial};
use camcraft_app::operation::{OpParams, SrcRef, seed_params};
use camcraft_app::setup_stock;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::tools::WorkMaterial;
use egui::accesskit::Role;

use super::one_piece::{active, marked, piece, row, window};
use super::*;

const STEEL: WorkMaterial = WorkMaterial::MildSteel;
const BRASS: WorkMaterial = WorkMaterial::Brass;

/// Setup2 is a copy of Setup1 in the same hold, and nobody picked a source (#9854). The row is the one
/// of a setup that takes over. The page has "Its own stock" marked, because it is in force. The answer
/// of the row makes it a pick, and so does a click on that line of the page: one undo step each.
#[test]
fn a_copy_in_the_same_hold_is_one_piece_until_somebody_picks() {
    let copy = || {
        let mut st = piece(&[("Setup1", STEEL)]);
        let face = (0..camcraft_app::operation::KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Face { .. })).expect("a Face");
        st.history.execute(&st.world, CreateOperation::new(&st.world, "Op1", "T", SrcRef::Stock, face.clone()).expect("operation"));
        st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup2"), Some("Setup1")).expect("a copy"));
        st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(BRASS)).expect("material"));
        st.history.execute(&st.world, CreateOperation::new(&st.world, "Op2", "T", SrcRef::Stock, face).expect("operation"));
        st.doc_version += 1;
        st.ui_target = UiTarget::Stock;
        st
    };
    let marked = |h: &H, words: &str| h.get_by_role_and_label(Role::RadioButton, words).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    for (role, words) in [(Role::Button, "Setup2 has its own stock"), (Role::RadioButton, "Its own stock")] {
        let mut h = window(copy());
        let st = &h.state().state;
        let found = row(st).expect("the row");
        assert_eq!(found.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass.");
        assert!(found.subtitle().ends_with("Setup2 cuts what Setup1 leaves behind"), "{}", found.subtitle());
        assert_eq!(setup_stock::stored(&st.world, "Setup2"), None, "nobody picked");
        assert!(marked(&h, "Its own stock"));
        let (text, steps) = (camcraft_app::project::save_text(&st.world).expect("save"), st.history.done_len());
        h.get_by_role_and_label(role, words).click();
        h.run_steps(3);
        assert!(marked(&h, "Its own stock"));
        let st = &h.state().state;
        assert_eq!((setup_stock::stored(&st.world, "Setup2"), row(st), st.history.done_len()), (Some(StockSource::Own), None, steps + 1), "{words}: {}", st.status.as_str());
        // A second click on the page has nothing to say.
        h.get_by_role_and_label(Role::RadioButton, "Its own stock").click();
        h.run_steps(3);
        let st = &mut h.state_mut().state;
        assert!(st.history.done_len() == steps + 1 && !st.status.contains("not changed"), "{}", st.status.as_str());
        assert!(st.history.undo(&st.world));
        st.doc_version += 1;
        assert_eq!(camcraft_app::project::save_text(&st.world).expect("save"), text);
        assert!(row(st).is_some());
    }
}

/// Setups in the same hold with a Face each, and nobody picked a source.
fn in_one_hold(materials: &[WorkMaterial]) -> State {
    let mut st = piece(&[("Setup1", materials[0])]);
    let face = (0..camcraft_app::operation::KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Face { .. })).expect("a Face");
    for (i, m) in materials.iter().enumerate() {
        if i > 0 {
            st.history.execute(&st.world, CreateSetup::new(&st.world, Some(&format!("Setup{}", i + 1)), Some("Setup1")).expect("a copy"));
            // The copy has the word of Setup1, and a pick of that one is refused.
            if let Ok(pick) = SetStockMaterial::new(&st.world, Some(*m)) {
                st.history.execute(&st.world, pick);
            }
        }
        st.history.execute(&st.world, CreateOperation::new(&st.world, &format!("Op{}", i + 1), "T", SrcRef::Stock, face.clone()).expect("operation"));
    }
    st.doc_version += 1;
    st.ui_target = UiTarget::Stock;
    st
}

/// The page says how to tell that it is another piece, and after the click it does not. Then it names the
/// setup that it still waits for.
#[test]
fn the_stock_page_says_that_nobody_picked() {
    const ASK: &str = "If it is another piece, click \"Its own stock\".";
    let mut st = in_one_hold(&[STEEL, BRASS, WorkMaterial::Copper]);
    active(&mut st, "Setup2");
    let mut h = window(st);
    let line = |h: &H, words: &str| h.query_by_label_contains(words).map(|n| n.accesskit_node().value().or_else(|| n.accesskit_node().label()).unwrap_or_default());
    let said = line(&h, "for the same piece. The post waits").expect("the note");
    assert!(said.starts_with("Setup1 says Mild steel, Setup3 says Copper (C11000) for the same piece.") && said.ends_with(ASK), "{said}");
    h.get_by_role_and_label(Role::RadioButton, "Its own stock").click();
    h.run_steps(3);
    assert_eq!(setup_stock::stored(&h.state().state.world, "Setup2"), Some(StockSource::Own));
    assert_eq!(line(&h, "for the same piece").as_deref(), Some("Setup3 says Copper (C11000) for the same piece. The post waits until the two agree."));
    // The first setup has nothing to pick, and the last one still has.
    for (setup, asks) in [("Setup1", false), ("Setup3", true)] {
        active(&mut h.state_mut().state, setup);
        h.run_steps(3);
        assert_eq!(line(&h, ASK).is_some(), asks, "{setup}");
    }
    h.get_by_role_and_label(Role::RadioButton, "Its own stock").click();
    h.run_steps(3);
    assert!(row(&h.state().state).is_none() && line(&h, "for the same piece").is_none());
}

/// With one material too the click is a pick, as over MCP: the checks of the probe and of the clamps need it.
/// The page says which of the two is the case, and a second click does nothing: no step, nothing stale.
#[test]
fn the_page_says_if_another_part_lies_there() {
    const STAYS: &str = "The part of 'Setup1' stays where it is.";
    const OTHER: &str = "Another part than in 'Setup1'.";
    let mut st = in_one_hold(&[STEEL, STEEL]);
    let cube = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::new(-20.0, -20.0, 0.0), camcraft_app::geometry::Point3::new(20.0, 20.0, 35.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("part", cube));
    active(&mut st, "Setup2");
    let mut h = window(st);
    let lines = |h: &H| (h.query_by_label(STAYS).is_some(), h.query_by_label(OTHER).is_some());
    let own = |h: &mut H| {
        h.get_by_role_and_label(Role::RadioButton, "Its own stock").click();
        h.run_steps(3);
    };
    assert_eq!(lines(&h), (true, false));
    let steps = h.state().state.history.done_len();
    own(&mut h);
    let st = &mut h.state_mut().state;
    assert_eq!((setup_stock::stored(&st.world, "Setup2"), st.history.done_len()), (Some(StockSource::Own), steps + 1));
    let made = camcraft_app::commands::GenerateOperation::new(&st.world, "Op2").expect("a path");
    st.history.execute(&st.world, made);
    st.doc_version += 1;
    h.run_steps(3);
    assert_eq!(lines(&h), (false, true));
    let (text, steps) = (camcraft_app::project::save_text(&h.state().state.world).expect("save"), h.state().state.history.done_len());
    own(&mut h);
    let st = &h.state().state;
    assert_eq!((camcraft_app::project::save_text(&st.world).expect("save"), st.history.done_len()), (text, steps));
    let op = camcraft_app::model::find_by_name(&st.world, "Op2").expect("Op2");
    assert_eq!(camcraft_app::operation::status_of(&st.world, &op), camcraft_app::operation::OpStatus::Ok);
    // The part is taken over, or this is the first setup: no line.
    h.get_by_role_and_label(Role::RadioButton, "What Setup1 leaves behind").click();
    h.run_steps(3);
    assert_eq!(lines(&h), (false, false));
    active(&mut h.state_mut().state, "Setup1");
    h.run_steps(3);
    assert_eq!(lines(&h), (false, false));
}

/// A warning asks the same on the page, and the page has no mark: the post does not wait.
#[test]
fn a_setup_with_no_material_can_say_that_it_is_another_piece() {
    let mut st = in_one_hold(&[STEEL, STEEL]);
    st.history.execute(&st.world, SetStockMaterial::of(&st.world, Some("Setup2"), None).expect("none"));
    active(&mut st, "Setup2");
    assert!(!marked(&st, "Setup2"));
    let mut h = window(st);
    assert!(h.query_by_label("Setup1 says Mild steel for the same piece. If it is another piece, click \"Its own stock\".").is_some());
    h.get_by_role_and_label(Role::RadioButton, "Its own stock").click();
    h.run_steps(3);
    assert_eq!(setup_stock::stored(&h.state().state.world, "Setup2"), Some(StockSource::Own));
    assert!(h.query_by_label_contains("If it is another piece").is_none());
}

/// Three metals: no button for the own stock, so the closed row says what to do.
#[test]
fn the_closed_row_says_to_pick_for_each_setup() {
    let h = window(in_one_hold(&[STEEL, BRASS, WorkMaterial::Copper]));
    let found = row(&h.state().state).expect("the row");
    assert!(found.subtitle().ends_with("Setup2 and Setup3 cut what Setup1 leaves behind; pick \"Its own stock\" for each setup that is another piece"), "{}", found.subtitle());
    assert!(h.query_by_role_and_label(Role::Button, "Setup2 has its own stock").is_none());
}
