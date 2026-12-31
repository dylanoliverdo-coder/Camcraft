//! #788 in the shell, structurally: the Fixtures node's menu and the
//! Fixtures page offer "Add built-in vise…"; the dialog lists the size
//! table, and its Place queues one `InsertVise` (fitted to the stock by
//! default; undo takes it away); a refusal is named in the dialog; a
//! placed vise's row edits its jaw opening through `SetVise` (Set and
//! "Open to stock"). Driven through the real dialog and page code in a
//! kittest harness - no pixels (the snapshot lane is release).
//! Provenance: our own tests over our own shell.

use egui::Vec2;
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::SetStock;
use camcraft_app::fixture;
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::state::{CommandKind, FixtureLibDialog, State, TreeMenuTarget};

use super::fixture_library_dialog::window;
use super::fixture_menu::menu_rows;

pub(in crate::egui_app) fn with_stock() -> State {
    let mut state = State::new();
    let cmd = SetStock::new(&state.world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Location::default());
    state.history.execute(&state.world, cmd.expect("stock"));
    state.doc_version += 1;
    state
}

fn dialog(state: State) -> Harness<'static, State> {
    Harness::builder().with_size(Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    )
}

fn opening(state: &State, name: &str) -> Option<f64> {
    model::find_by_name(&state.world, name)
        .and_then(|e| fixture::def_of(&state.world, &e))
        .and_then(|d| d.vise)
        .map(|v| v.opening)
}

#[test]
fn the_menu_and_the_page_offer_add_built_in_vise() {
    let state = State::new();
    let rows = menu_rows(&state, &TreeMenuTarget::Fixtures("Setup2".into()));
    let row = rows.iter().find(|(l, _)| l == "Add built-in vise…").expect("menu row");
    assert!(matches!(&row.1, Some(CommandKind::BuiltinViseDialog(s)) if s == "Setup2"));

    let mut h = Harness::builder()
        .with_size(Vec2::new(600.0, 400.0))
        .build_ui_state(|ui, st: &mut State| super::fixtures_page::fixtures_section(ui, st, None), State::new());
    h.run();
    super::fixture_menu_util::add(&mut h, "Add built-in vise…");
    assert!(matches!(h.state().pending.back(), Some(CommandKind::BuiltinViseDialog(s)) if s.is_empty()));
}

#[test]
fn the_dialog_places_a_fitted_vise_in_one_undoable_step() {
    let mut state = with_stock();
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = dialog(state);
    h.run();
    for label in ["Add built-in vise", "3 in", "8 in", "100 mm", "200 mm", "Jaw height", "Max opening", "Place"] {
        // The kit window's title is both a window and a label node (#5958).
        assert!(h.query_all_by_label(label).next().is_some(), "the dialog shows {label}");
    }
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("vise dialog open") };
    assert_eq!(d.params.size, "150 mm", "a mm document starts on 150 mm");
    assert!(d.fit_stock, "fitting to the stock is the default");
    h.get_by_label("6 in").click();
    h.run();
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("still open") };
    assert_eq!(d.params.size, "6 in");
    h.get_by_label("Place").click();
    h.run();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "placed and closed: {:?}", h.state().fixture_lib);
    assert_eq!(opening(h.state(), "Vise 6 in"), Some(40.0), "jaws open to the 40 mm stock");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, "Vise 6 in").is_none(), "one undo takes the vise");
}

#[test]
fn a_vise_row_sets_its_opening_and_opens_to_the_stock() {
    let mut state = with_stock();
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    state.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &state.fixture_lib else { panic!("open") };
    let cmd = super::fixture_vise_dialog::place_command(d);
    state.pending.push_back(cmd);
    state.drain_actions();
    let name = "Vise 150 mm";
    assert_eq!(opening(&state, name), Some(40.0));

    let mut h = page_of(state, None);
    assert!(h.query_by_label("Jaw opening").is_some(), "the row offers the opening");
    assert!(h.query_by_label("Open to stock").is_none(), "the vise is closed on the stock");
    type_in(&mut h, "Jaw opening", 0, "90");
    assert_eq!(opening(h.state(), name), Some(90.0), "the number lands when its field is left");
    assert!(h.query_by_label_contains("The stock is 40.000 mm wide").is_some());
    // The check of the seat holds a jaw off the stock: its button closes the jaws too.
    h.get_by_label(super::fixture_says::PUT_IN_VISE).click();
    h.run_steps(3);
    assert_eq!(opening(h.state(), name), Some(40.0), "back against the stock");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    assert_eq!(opening(st, name), Some(90.0), "each edit is one undo");
    h.run_steps(3);
    assert!(h.query_by_label(super::fixture_says::PUT_IN_VISE).is_some(), "the rows follow the undo");
}

/// Type `text` in the `nth` field `label`, and leave it with Enter.
pub(in crate::egui_app) fn type_in(h: &mut Harness<'static, State>, label: &str, nth: usize, text: &str) {
    let mut at: Vec<egui::Rect> = h.query_all_by_role_and_label(egui::accesskit::Role::SpinButton, label).map(|n| n.rect()).collect();
    at.sort_by(|a, b| a.top().total_cmp(&b.top()));
    let at = at.get(nth).unwrap_or_else(|| panic!("no field {label} {nth}")).center();
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

/// The Workholding group as the setup page draws it.
pub(in crate::egui_app) fn page_of(state: State, setup: Option<&'static str>) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 1200.0)).build_ui_state(
        move |ui, st: &mut State| {
            st.drain_actions();
            let page = ui.max_rect();
            super::setup_home::said(ui, st, crate::setup_groups::HomeGroup::Workholding);
            super::layout::card(ui, |ui| super::fixtures_page::fixtures_section(ui, st, setup));
            super::vise_card::settle(ui, st, page);
        },
        state,
    );
    h.run_steps(3);
    h
}

/// Two vise rows with one opening each: a number typed in the first is of the first,
/// whatever stands under it, and nothing of it is left when that vise is gone.
#[test]
fn a_number_typed_in_one_vise_row_is_of_that_vise() {
    let mut state = with_stock();
    let six = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).expect("6 in");
    for y in [200.0, 400.0] {
        state.pending.push_back(CommandKind::InsertBuiltinVise { setup: None, params: six.clone(), fit_stock: false, pos: [0.0, y, 0.0], yaw_deg: 0.0 });
    }
    state.drain_actions();
    let (a, b) = ("Vise 6 in", "Vise 6 in (2)");
    let both = opening(&state, b).expect("the second vise is placed");
    assert_eq!(opening(&state, a), Some(both));
    let mut h = page_of(state, None);
    type_in(&mut h, "Jaw opening", 0, "90");
    assert_eq!((opening(h.state(), a), opening(h.state(), b)), (Some(90.0), Some(both)));
    type_in(&mut h, "Jaw opening", 1, "70");
    assert_eq!((opening(h.state(), a), opening(h.state(), b)), (Some(90.0), Some(70.0)));
    // A number that the vise refuses is said, and the field goes back.
    type_in(&mut h, "Jaw opening", 0, "900");
    assert_eq!(opening(h.state(), a), Some(90.0));
    assert!(h.state().status.contains("vise not changed"), "{}", *h.state().status);
    assert!(h.state().holding.edit.is_none());
    h.state_mut().pending.push_back(CommandKind::DeleteFixture(a.to_owned()));
    h.run_steps(3);
    assert_eq!(opening(h.state(), b), Some(70.0));
}
