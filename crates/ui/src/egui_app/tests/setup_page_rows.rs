//! The rows of the Browser and the page of a setup, by clicks: the row that is
//! marked is what Delete acts on, a click on a row opens its group also when
//! the user folded it, a look at a program entry changes no setup, and what the page
//! promises (the note in Issues, the picture of the incoming stock, the text form)
//! holds at each of its groups.
//! Provenance: our own tests; no vendor material.

use camcraft_app::geometry::Point3;
use camcraft_app::operation::AfterOperation;
use camcraft_app::setup_stock::StockSource;
use egui::accesskit::Role;

use super::super::*;
use crate::egui_app::browser_tree::Leaf;
use crate::setup_groups::HomeGroup;
use crate::state::{EntryVerb, SetupPage};

pub(super) type H = Harness<'static, ShellUi>;

pub(super) fn st(h: &mut H) -> &mut State {
    &mut h.state_mut().state
}

pub(super) fn active(h: &H) -> Option<String> {
    camcraft_app::setup::active(&h.state().state.world)
}

pub(super) fn there(h: &H, name: &str) -> bool {
    model::find_by_name(&h.state().state.world, name).is_some()
}

/// A press and a release on the `nth` widget with this name.
pub(super) fn click(h: &mut H, label: &str, nth: usize) {
    let at = h.get_all_by_label(label).nth(nth).unwrap_or_else(|| panic!("no {label} {nth}")).rect().center();
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
}

/// The seed job in Setup1 with a pause after Contour1, and Setup2 with its stock and
/// its work zero. Setup1 is the active one.
pub(super) fn window() -> H {
    let mut sh = ShellUi::seeded();
    let s = &mut sh.state;
    s.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
    s.run(CommandKind::ProgramEntry(EntryVerb::Add { action: AfterOperation::ProgramStop, after: Some("Contour1".into()) }));
    s.run(CommandKind::AddSetup { carry: true });
    s.run(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    s.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    s.run(CommandKind::Select(Some("Contour1".into())));
    crate::actions::target(s, UiTarget::Operation("Contour1".into()));
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, sh);
    h.run_steps(4);
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), ["Setup1", "Setup2"]);
    h
}

/// The name of the pause of `window`.
fn pause(h: &H) -> String {
    let w = &h.state().state.world;
    camcraft_app::program_entry::sequence(w).into_iter().find(|(_, e)| camcraft_app::program_entry::is_entry(w, e)).map(|(n, _)| n).expect("a pause")
}

pub(super) fn row(h: &H, name: &str) -> String {
    let (rows, leaves) = panes::browser_rows(&h.state().state);
    let ix = leaves.iter().position(|l| matches!(l, Leaf::Entry(n) | Leaf::Op(n) if n == name)).expect("its row");
    format!("Browser: {}", rows[ix].label)
}

/// The marked rows of the Browser, by their words.
pub(super) fn marked(h: &H) -> Vec<String> {
    panes::browser_rows(&h.state().state).0.into_iter().filter(|r| r.selected).map(|r| r.label).collect()
}

/// Pick the pause or the operation of Setup1, click a row of Setup2, press Delete:
/// what goes is the thing of the clicked row, never the one that was picked before.
#[test]
fn delete_acts_on_the_row_that_was_clicked_last() {
    // Each row of Setup2 (the second row with its name), and what Delete takes with it.
    let rows = [("Browser: Setup2", 0, None), ("Browser: Stock", 1, Some("stock")), ("Browser: Work zero", 1, Some("zero")), ("Browser: Tools", 1, None), ("Browser: Fixtures", 1, None)];
    for first in ["pause", "operation"] {
        for (label, nth, takes) in rows {
            let mut h = window();
            let picked = if first == "pause" { pause(&h) } else { "Contour1".to_owned() };
            let at = row(&h, &picked);
            click(&mut h, &at, 0);
            assert_eq!(h.state().state.selected_names(), [picked.as_str()], "the input state");
            click(&mut h, label, nth);
            // The row of the setup is a look; its other rows are groups that edit it.
            assert_eq!(active(&h).as_deref(), Some(if nth == 0 { "Setup1" } else { "Setup2" }), "{label}");
            let w = &h.state().state.world;
            let own = match takes {
                Some("stock") => vec![camcraft_app::setup::stock_entity_name(w, Some("Setup2"))],
                Some(_) => vec![camcraft_app::setup::wcs_entity_name(w, Some("Setup2"))],
                None => Vec::new(),
            };
            assert!(own.iter().all(|n| there(&h, n)), "{label}: {own:?} was there");
            assert_eq!(h.state().state.selected_names(), own, "{first}, then {label}");
            assert_eq!(marked(&h), [label.trim_start_matches("Browser: ")], "{first}: one marked row");
            h.key_press(egui::Key::Delete);
            h.run_steps(4);
            assert!(there(&h, &picked), "{first}, then {label} and Delete: {}", *h.state().state.status);
            assert!(own.iter().all(|n| !there(&h, n)), "{label}: {}", *h.state().state.status);
        }
    }
}

/// A work zero that nobody placed has nothing to delete: the pause stays.
#[test]
fn delete_on_a_zero_that_is_not_placed_takes_nothing() {
    let mut h = window();
    let zero = camcraft_app::setup::wcs_entity_name(&h.state().state.world, Some("Setup2"));
    st(&mut h).run(CommandKind::DeleteByName(zero));
    h.run_steps(3);
    let (name, before) = (pause(&h), h.state().state.history.done_len());
    let at = row(&h, &name);
    click(&mut h, &at, 0);
    click(&mut h, "Browser: Work zero", 1);
    let after_click = h.state().state.history.done_len();
    h.key_press(egui::Key::Delete);
    h.run_steps(4);
    assert!(there(&h, &name) && after_click <= before + 1 && h.state().state.history.done_len() == after_click, "{}", *h.state().state.status);
}

/// The Stock button of the ribbon is a door as the row is: one marked row, and Delete
/// takes the stock, not the operation that was open before.
#[test]
fn the_ribbon_marks_what_delete_acts_on() {
    let mut h = window();
    crate::egui_app::panes::run_cmd(crate::egui_app::panes::Cmd::Stock, st(&mut h));
    h.run_steps(3);
    let stock = camcraft_app::setup::stock_entity_name(&h.state().state.world, Some("Setup1"));
    assert_eq!((h.state().state.pane_target(), marked(&h)), (UiTarget::Stock, vec!["Stock".to_owned()]));
    assert_eq!(h.state().state.selected_names(), [stock.as_str()]);
    h.key_press(egui::Key::Delete);
    h.run_steps(4);
    assert!(there(&h, "Contour1") && !there(&h, &stock), "{}", *h.state().state.status);
}

/// A click on an entry or an operation of another setup is a look: the active setup and
/// the undo steps stay as they are. The entry has the page of its setup.
#[test]
fn a_click_on_a_program_row_of_another_setup_activates_nothing() {
    let mut h = window();
    st(&mut h).run(CommandKind::ActivateSetup(Some("Setup2".into())));
    let name = pause(&h);
    h.run_steps(3);
    let steps = h.state().state.history.done_len();
    for (name, page) in [(name.as_str(), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)), ("Contour1", UiTarget::Operation("Contour1".into()))] {
        let at = row(&h, name);
        click(&mut h, &at, 0);
        assert_eq!(active(&h).as_deref(), Some("Setup2"), "{name}");
        assert_eq!(h.state().state.history.done_len(), steps, "{name}");
        assert_eq!(h.state().state.pane_target(), page, "{name}");
        assert_eq!(marked(&h).len(), 1, "{name}: {:?}", marked(&h));
    }
}

/// The key, the menu of an operation and Duplicate put the copy in the setup that it came
/// from, whatever row is marked. Only the menu of a setup pastes into that setup.
#[test]
fn a_copy_goes_into_the_setup_that_it_came_from() {
    let of = |h: &H, name: &str| {
        let w = &h.state().state.world;
        model::find_by_name(w, name).and_then(|e| camcraft_app::program_entry::effective_setup(w, &e))
    };
    for (label, nth) in [("Browser: Setup2", 0), ("Browser: Work zero", 1), ("Browser: Fixtures", 1), ("Browser: Stock", 0)] {
        let mut h = window();
        st(&mut h).copy_operation("Contour1");
        click(&mut h, label, nth);
        crate::actions::paste_operation(st(&mut h));
        h.run_steps(3);
        assert_eq!(of(&h, "Contour1 Copy").as_deref(), Some("Setup1"), "{label} {nth}: {}", *h.state().state.status);
        assert_eq!(marked(&h), ["Contour1 Copy"], "{label}: its page and its row");
        for (name, item) in [("Contour1 Copy 2", "Duplicate"), ("Contour1 Copy 3", "Paste operation")] {
            click(&mut h, label, nth);
            browser_kit_menus::pick_op(st(&mut h), "Contour1", item);
            h.run_steps(3);
            assert_eq!(of(&h, name).as_deref(), Some("Setup1"), "{label}, {item}: {}", *h.state().state.status);
        }
    }
    // A folded setup has the mark of the rows under it.
    let mut h = window();
    click(&mut h, "Browser: Work zero", 1);
    st(&mut h).set_setup_open("Setup2", false);
    assert_eq!(marked(&h), ["Setup2"]);
}

/// A group that the user folded opens again for the row of another setup, and for a
/// second click on its own row.
#[test]
fn a_click_on_a_row_opens_its_group_also_after_a_fold() {
    for (group, label) in [(HomeGroup::WorkZero, "Work zero"), (HomeGroup::Stock, "Stock")] {
        for nth in [1, 0] {
            let mut h = window();
            let of = format!("Browser: {label}");
            click(&mut h, &of, 0);
            assert!(h.state().state.setup_groups.is_open(group), "{label}: the input state");
            click(&mut h, &format!("{label} group"), 0);
            assert!(!h.state().state.setup_groups.is_open(group), "{label}: the fold stands");
            h.run_steps(5);
            assert!(!h.state().state.setup_groups.is_open(group), "{label}: also some frames later");
            click(&mut h, &of, nth);
            assert!(h.state().state.setup_groups.is_open(group), "{label} of setup {}", nth + 1);
        }
    }
}

/// Setup2 with its own stock, on another machine: it cannot take over the stock.
fn refused_carry() -> H {
    let mut sh = ShellUi::fresh();
    let s = &mut sh.state;
    let mesh = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
    s.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    s.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    s.run(CommandKind::AddSetup { carry: true });
    s.run(CommandKind::SetSetupStockSource { setup: "Setup2".into(), source: StockSource::Own });
    let other = camcraft_app::commands::SetSetupMachine::new(&s.world, "Setup2", Some(("other.mch".into(), None))).expect("a machine of its own");
    s.history.execute(&s.world, other);
    s.doc_version += 1;
    assert!(camcraft_app::setup_stock::carry_refusal(&s.world, "Setup2").is_some(), "the input state");
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, sh);
    h.run_steps(4);
    h
}

/// "Cannot take what Setup1 leaves behind - see Issues": the row stands in Issues at
/// each group of the page, and goes with the page.
#[test]
fn the_reason_that_the_stock_row_names_is_in_issues() {
    use crate::egui_app::issues_card::{self, rows::{Fix, Level}};
    let mut h = refused_carry();
    let note = |h: &H| {
        let rows = issues_card::rows::collect(&h.state().state);
        rows.into_iter().filter(|r| r.level == Level::Note && r.cause.contains("Setup2 cannot take what Setup1 leaves behind")).count()
    };
    issues_card::apply(st(&mut h), Fix::ShowStockSource("Setup2".into()));
    h.run_steps(4);
    assert!(h.query_by_label_contains("Cannot take what Setup1 leaves behind - see Issues").is_some(), "the page says where the reason is");
    assert_eq!(note(&h), 1);
    for target in [UiTarget::Wcs, UiTarget::None, UiTarget::SetupNode("Setup2".into(), SetupPage::Tools), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings)] {
        crate::actions::target(st(&mut h), target.clone());
        h.run_steps(2);
        assert_eq!(note(&h), 1, "{target:?}");
    }
    for target in [UiTarget::Model("part".into()), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)] {
        crate::actions::target(st(&mut h), target.clone());
        h.run_steps(2);
        assert_eq!(note(&h), 0, "{target:?}: another page");
    }
}

/// The page draws the stock that the setup takes over, whatever row opened it.
#[test]
fn the_incoming_stock_shows_at_each_group_of_the_page() {
    let mut h = window();
    st(&mut h).run(CommandKind::SetSetupStockSource { setup: "Setup2".into(), source: StockSource::FromPrevious });
    st(&mut h).run(CommandKind::ActivateSetup(Some("Setup2".into())));
    for target in [UiTarget::Wcs, UiTarget::Stock, UiTarget::SetupNode("Setup2".into(), SetupPage::Fixtures), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings)] {
        crate::actions::target(st(&mut h), target.clone());
        h.run_steps(3);
        assert_eq!(crate::incoming_view::wanted(&h.state().state).as_deref(), Some("Setup2"), "{target:?}");
    }
    let n = h.state().state.incoming_view.measured;
    h.run_steps(5);
    assert_eq!(h.state().state.incoming_view.measured, n, "a still page measures nothing");
    crate::actions::target(st(&mut h), UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    assert_eq!(crate::incoming_view::wanted(&h.state().state), None, "another page");
}

/// The text form that is opened on the page of the setup stays, with its words, also
/// after a look at another group. Another setup drops it.
#[test]
fn the_text_form_stays_on_the_page_of_its_setup() {
    let mut h = window();
    click(&mut h, "Browser: Setup1", 0);
    st(&mut h).setup_groups.set_open(HomeGroup::Stock, true);
    st(&mut h).setup_groups.toggle_more(HomeGroup::Stock);
    h.run_steps(3);
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.get_by_label("Add text…").scroll_to_me();
    h.run_steps(3);
    click(&mut h, "Add text…", 0);
    h.run_steps(4);
    let field = h.get_by_role_and_label(Role::TextInput, "Text").rect().center();
    h.drag_at(field);
    h.drop_at(field);
    h.run_steps(2);
    h.event(egui::Event::Text("SN-7".into()));
    h.run_steps(3);
    let words = |h: &H| h.state().state.sketch_ui.text.as_ref().map(|d| d.options.text.clone());
    assert_eq!(words(&h).as_deref(), Some("SN-7"));
    click(&mut h, "Browser: Work zero", 0);
    click(&mut h, "Browser: Stock", 0);
    assert_eq!(words(&h).as_deref(), Some("SN-7"), "a look at another group");
    click(&mut h, "Browser: Stock", 1);
    assert_eq!(words(&h), None, "another setup");
}

/// A fixture of a setup that was deleted has no row under a setup: it stands under
/// Models, one time, with its mark.
#[test]
fn a_fixture_whose_setup_is_gone_stands_under_models() {
    let mut h = window();
    st(&mut h).run(CommandKind::TagFixture { name: "Block".into(), setup: Some("Setup2".into()) });
    let at = |h: &H| {
        let (rows, leaves) = panes::browser_rows(&h.state().state);
        let models = leaves.iter().position(|l| matches!(l, Leaf::Parent(_))).expect("MODELS");
        let all: Vec<usize> = (0..leaves.len()).filter(|i| leaves[*i] == Leaf::Model("Block".into())).collect();
        assert_eq!(all.len(), 1, "one row: {all:?}");
        (all[0] > models, rows[all[0]].suffix.clone())
    };
    assert!(!at(&h).0, "under its setup");
    st(&mut h).run(CommandKind::DeleteSetup("Setup2".into()));
    h.run_steps(3);
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), ["Setup1"], "{}", *h.state().state.status);
    let (models, suffix) = at(&h);
    assert!(models && suffix.contains("(fixture)"), "{suffix}");
    click(&mut h, "Browser: Block", 0);
    assert_eq!(h.state().state.pane_target(), UiTarget::Model("Block".into()), "and it opens");
}

/// With more setups the page says whether it is of the active one. A click on the name of
/// a setup is a look: its page has no field until the user activates it.
#[test]
fn the_page_says_which_setup_is_active() {
    let mut h = window();
    let steps = h.state().state.history.done_len();
    click(&mut h, "Browser: Setup1", 0);
    assert!(h.query_by_label("Active setup").is_some());
    click(&mut h, "Browser: Setup2", 0);
    assert_eq!((active(&h).as_deref(), h.state().state.history.done_len()), (Some("Setup1"), steps), "a look");
    assert!(h.query_by_label("Active setup").is_none() && h.query_by_label("Activate Setup2").is_some(), "it is of Setup2, and draws no field");
    click(&mut h, "Activate Setup2", 0);
    assert_eq!(active(&h).as_deref(), Some("Setup2"));
    assert!(h.query_by_label("Active setup").is_some());
}
