//! A number that is typed in a group of the setup page, and not entered, at each way
//! out of that group: another row of the Browser, another group's header, another
//! setup, a save. It is applied to its own setup, or the status line says that it was
//! dropped; it is never lost without a word and never lands in another setup.
//! Provenance: our own tests.

use camcraft_app::geometry::Point3;
use egui::accesskit::Role;

use super::super::*;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

/// Two setups, each with a stock of its own 40 x 20 x 12 with 1 mm of room.
fn window() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, ShellUi::fresh());
    h.run_steps(2);
    let mesh = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
    h.state_mut().state.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    h.run_steps(3);
    for cmd in [CommandKind::AddSetup { carry: true }, CommandKind::SetSetupStockSource { setup: "Setup2".into(), source: camcraft_app::setup_stock::StockSource::Own }] {
        h.state_mut().state.run(cmd);
    }
    h.state_mut().state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
    h.run_steps(4);
    h
}

fn wide(h: &H, setup: &str) -> f64 {
    let b = model::stock_world_aabb_for(&h.state().state.world, Some(setup)).expect("a stock");
    b.max.x - b.min.x
}

/// "7" in "Add sides", with the caret left in the field.
fn typed(h: &mut H) {
    let at = h.get_by_role_and_label(Role::SpinButton, "Add sides").rect().center();
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text("7".into()));
    h.run_steps(2);
}

type Way = (&'static str, fn(&mut H));

#[test]
fn a_typed_number_is_applied_or_said_at_each_way_out() {
    fn click(h: &mut H, label: &str) {
        let at = h.get_all_by_label(label).next().expect("on screen").rect().center();
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(5);
    }
    fn act(h: &mut H, label: &str) {
        h.get_all_by_label(label).next().expect("on screen").click_accesskit();
        h.run_steps(5);
    }
    let ways: [Way; 9] = [
        ("the row Work zero", |h| click(h, "Browser: Work zero")),
        ("the row Work zero, by a screen reader", |h| act(h, "Browser: Work zero")),
        ("the header of Tools", |h| click(h, "Tools group")),
        ("its own header", |h| click(h, "Stock group")),
        ("its own header, by a screen reader", |h| act(h, "Stock group")),
        ("the other setup", |h| click(h, "Browser: Setup2")),
        ("the other setup, by a screen reader", |h| act(h, "Browser: Setup2")),
        ("the other setup, by a command", |h| {
            h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
            h.run_steps(5);
        }),
        ("the page of the whole setup", |h| {
            crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
            h.run_steps(5);
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
        }),
    ];
    for (way, go) in ways {
        let mut h = window();
        let (one, two) = (wide(&h, "Setup1"), wide(&h, "Setup2"));
        typed(&mut h);
        go(&mut h);
        let said = h.state().state.status.contains("Setup1: ");
        // 40 of the part and 7 at each side.
        let applied = (wide(&h, "Setup1") - 54.0).abs() < 1e-6;
        assert!(applied || (said && (wide(&h, "Setup1") - one).abs() < 1e-9), "{way}: {} {}", wide(&h, "Setup1"), h.state().state.status);
        assert!((wide(&h, "Setup2") - two).abs() < 1e-9, "{way}: the other setup has {}", wide(&h, "Setup2"));
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        assert!((wide(&h, "Setup2") - two).abs() < 1e-9, "{way}, and Enter: {}", wide(&h, "Setup2"));
    }
}

/// A save takes the number first: what the file has is what the page shows.
#[test]
fn a_save_takes_the_typed_number() {
    let dir = std::env::temp_dir().join(format!("camcraft-setup-page-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join("typed.camproj");
    let mut h = window();
    typed(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(file.clone()));
    h.run_steps(8);
    let loaded = camcraft_app::project::load_document_text(&std::fs::read_to_string(&file).expect("saved")).expect("loads");
    let mut s = State::new();
    s.adopt_loaded_document(loaded);
    let b = model::stock_world_aabb_for(&s.world, Some("Setup1")).expect("a stock");
    let _ = std::fs::remove_dir_all(&dir);
    assert!((b.max.x - b.min.x - 54.0).abs() < 1e-6, "{b:?}: {}", h.state().state.status);
}

/// The page folds the group that was opened first when two do not fit. Not while a pick
/// is armed: the button would go, and the pick with it.
#[test]
fn no_group_folds_under_an_armed_pick() {
    use crate::setup_groups::HomeGroup;
    let mut h = window();
    h.set_size(Vec2::new(1366.0, 620.0));
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Wcs);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.wcs_ui.pick_anchor = true;
    h.run_steps(3);
    h.state_mut().state.setup_groups.set_open(HomeGroup::Stock, true);
    h.run_steps(6);
    let st = &mut h.state_mut().state;
    assert!(st.wcs_ui.pick_anchor && st.setup_groups.is_open(HomeGroup::WorkZero), "{}", *st.status);
    st.wcs_ui.pick_anchor = false;
    h.run_steps(6);
    let folds = &h.state().state.setup_groups;
    assert!(folds.is_open(HomeGroup::Stock) && !folds.is_open(HomeGroup::WorkZero), "and it folds when the pick is over");
}

/// The page of a setup is one page: the rows of the Browser only open a group, so a
/// field keeps its owner. Another setup is another owner.
#[test]
fn the_groups_of_one_setup_have_one_owner() {
    let mut h = window();
    let st = &mut h.state_mut().state;
    let mut owner = |target: UiTarget| {
        crate::actions::target(st, target);
        crate::egui_app::pages::page_id::of(st)
    };
    let one = owner(UiTarget::Stock);
    for target in [UiTarget::Wcs, UiTarget::None, UiTarget::SetupNode("Setup1".into(), SetupPage::Tools), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)] {
        assert_eq!(owner(target.clone()), one, "{target:?}");
    }
    assert_ne!(owner(UiTarget::SetupNode("Setup2".into(), SetupPage::Settings)), one);
    st.run(CommandKind::ActivateSetup(Some("Setup2".into())));
    crate::actions::target(st, UiTarget::Stock);
    assert_ne!(crate::egui_app::pages::page_id::of(st), one, "the Stock group of the other setup");
}

/// "New setup" from the menu of a setup page goes to the page of the new setup. An
/// undo takes the setup away, and the page is of the one that is there.
#[test]
fn a_new_setup_has_its_page_open() {
    let mut h = window();
    let first = camcraft_app::setup::active(&h.state().state.world).expect("an active setup");
    let had = camcraft_app::setup::names(&h.state().state.world);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(first.clone(), crate::state::SetupPage::Settings));
    h.run_steps(3);
    h.state_mut().state.pending.push_back(CommandKind::AddSetup { carry: true });
    h.run_steps(4);
    let new = camcraft_app::setup::active(&h.state().state.world).expect("the new one");
    assert_ne!(new, first);
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode(new.clone(), crate::state::SetupPage::Settings));
    assert!(h.query_by_label_contains("is not the active setup").is_none());
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    let state = &h.state().state;
    assert_eq!(camcraft_app::setup::names(&state.world), had);
    assert_ne!(state.pane_target(), UiTarget::SetupNode(new, crate::state::SetupPage::Settings));
    assert!(h.query_by_label("Machine group").is_some(), "the page of {first}");
}
