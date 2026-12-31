//! #9962: a window or a question that stands open belongs to a thing (a setup, a model), and the
//! new doors (Setup, New setup, the Library menu, the command search) change that thing under it.
//! The rule: such a window keeps the owner that it was opened for and its buttons act on that
//! owner; if the owner is gone, the window closes or says it; and a draft is never lost silently.
//! Gate map: covers ui::egui_app (machine_editor, library_menu, setup_home::menu), ui::machine_modes.
//! Provenance: our own tests over our own shell; no vendor material.

use camcraft_app::{machine, setup};

use super::*;
use crate::egui_app::panes::library_menu::{self, Library};
use crate::state::CommandKind;

fn shell() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

/// Two setups, Setup2 active with its own machine.
fn two_setups_with_a_machine(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.run(CommandKind::LoadBuiltinMachine("Doosan DNM 5700".into()));
    assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "the input state");
    assert!(camcraft_app::setup_mount::own_machine(&st.world, Some("Setup2")).is_some(), "the input state: Setup2 owns a machine");
}

/// #1: the machine editor is for the setup that it was opened for. Apply after Setup lands there.
#[test]
fn the_machine_editor_applies_to_the_setup_it_was_opened_for() {
    let mut h = shell();
    two_setups_with_a_machine(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::EditMachineDialog);
    let editor = st.machine_editor.as_mut().expect("the editor is open");
    assert_eq!(editor.setup.as_deref(), Some("Setup2"));
    editor.machine.model = "Edited 9962".into();
    let (path, edited) = (editor.path.clone(), editor.machine.clone());
    st.run(CommandKind::AddSetup { carry: false });
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup3"), "the input state: another setup is active");
    st.run(CommandKind::EditMachineApply { path, machine: Box::new(edited) });
    assert_eq!(machine::of_setup(&st.world, Some("Setup2")).1.map(|m| m.model), Some("Edited 9962".into()), "Setup2 has the edit");
    assert_ne!(machine::of_setup(&st.world, Some("Setup3")).1.map(|m| m.model), Some("Edited 9962".into()), "Setup3 does not");
}

/// #1: if the setup of the editor is gone, Apply is refused by name and the draft stays.
#[test]
fn the_machine_editor_of_a_gone_setup_refuses_apply_and_keeps_its_draft() {
    let mut h = shell();
    two_setups_with_a_machine(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::EditMachineDialog);
    let editor = st.machine_editor.as_mut().expect("open");
    editor.machine.model = "Edited 9962".into();
    let (path, edited) = (editor.path.clone(), editor.machine.clone());
    assert!(st.history.undo(&st.world) && st.history.undo(&st.world), "Setup2 is gone");
    assert!(!setup::names(&st.world).contains(&"Setup2".to_owned()), "the input state");
    st.doc_version += 1;
    let steps = st.history.done_len();
    st.run(CommandKind::EditMachineApply { path, machine: Box::new(edited) });
    assert_eq!(st.history.done_len(), steps, "nothing was written");
    assert!(st.status.contains("Setup2 is gone"), "{}", *st.status);
    assert!(st.machine_editor.is_some(), "the draft stays");
}

/// #7: a window of a setup that is gone closes, and the Library row opens it for the active one.
#[test]
fn a_library_window_of_a_gone_setup_closes_and_the_row_opens_it_for_the_active_setup() {
    let mut h = shell();
    two_setups_with_a_machine(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.open_post_window("Setup3");
    st.open_machines_window("Setup3");
    crate::actions::undo(st);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup2"), "the input state");
    assert!(st.post_window.is_none() && st.machines_pane.window.is_none(), "the windows of Setup3 closed");
    assert!(st.status.contains("Setup3"), "and said so: {}", *st.status);
    let ctx = egui::Context::default();
    library_menu::open(&ctx, st, Library::Posts);
    library_menu::open(&ctx, st, Library::Machines);
    assert_eq!(st.post_window.as_deref(), Some("Setup2"));
    assert_eq!(st.machines_pane.window.as_deref(), Some("Setup2"));
}

/// #5: the command search and the menu row are one function: a window that is open stays as it is.
#[test]
fn the_search_and_the_menu_row_leave_an_open_library_window_alone() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.open_fixture_library_insert("Setup1".into());
    let marked = |st: &State| matches!(&st.fixture_lib, Some(crate::state::FixtureLibDialog::Insert(d)) if d.selected.as_deref() == Some("marked 9962"));
    if let Some(crate::state::FixtureLibDialog::Insert(d)) = st.fixture_lib.as_mut() {
        d.selected = Some("marked 9962".into());
    }
    assert!(marked(st), "the input state");
    let ctx = egui::Context::default();
    library_menu::open(&ctx, st, Library::Fixtures);
    assert!(marked(st), "the menu row leaves the draft");
    let hit = panes::search_hits(st, "fixtures").into_iter().find(|h| h.library == Some(Library::Fixtures)).expect("the library hit");
    panes::search_run(st, &hit);
    assert!(marked(st), "the search leaves the draft too");
}

/// #19: in the web build the Fixtures row is dark with the reason of the command, and no way in opens it.
#[test]
fn the_fixtures_row_is_dark_in_the_web_build() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.browser_build = true;
    let items = library_menu::items_for_tests(st);
    let fixtures = items.iter().find(|i| i.label == library_menu::FIXTURES).expect("the row");
    assert!(!fixtures.enabled, "the row is dark");
    assert_eq!(fixtures.tip.as_deref(), Some(crate::browser_files::NO_LIBRARY), "with the reason of the command");
    library_menu::open_in(st, Library::Fixtures);
    assert!(st.fixture_lib.is_none(), "the search does not open it either");
}

/// #19: the command search is dark for a library exactly where its menu row is, with the same
/// reason, and a pick of a dark hit does not say that it ran. One rule for each library entry.
#[test]
fn the_search_hit_of_each_library_is_dark_where_its_menu_row_is() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.browser_build = true;
    let rows = library_menu::items_for_tests(st);
    for w in &library_menu::WINDOWS {
        let row = rows.iter().find(|i| i.label == w.row).expect("the row");
        let hit = panes::search_hits(st, w.row.trim_end_matches('\u{2026}')).into_iter().find(|h| h.library == Some(w.library)).expect("the library hit");
        assert_eq!(hit.live, row.enabled, "{}: the hit is live where the row is", w.row);
        if !row.enabled {
            assert_eq!(hit.why.as_deref(), row.tip.as_deref(), "{}: with the reason of the row", w.row);
            assert!(!panes::search_run(st, &hit), "{}: a refused pick does not say that it ran", w.row);
            assert!(st.status.contains(crate::browser_files::NO_LIBRARY), "{}: the status names why: {}", w.row, *st.status);
        }
    }
    assert!(st.fixture_lib.is_none(), "nothing opened");
}

/// a fixture dialog of a setup that is gone closes with a word (its draft is
/// dropped), and the next Library row opens it for the active setup.
#[test]
fn a_fixtures_dialog_of_a_gone_setup_closes_and_the_row_opens_it_for_the_active_setup() {
    let mut h = shell();
    two_setups_with_a_machine(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.open_fixture_library_insert("Setup3".into());
    crate::actions::undo(st);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup2"), "the input state");
    assert!(st.fixture_lib.is_none(), "the dialog of Setup3 closed");
    assert!(st.status.contains("Setup3") && st.status.contains("draft is dropped"), "and said so: {}", *st.status);
    // The row also, when the sweep has not run yet: a dialog of a gone setup is not kept.
    st.open_fixture_library_insert("Setup3".into());
    assert!(!library_menu::open_in(st, Library::Fixtures), "the row does not keep the dead dialog");
    assert_eq!(st.fixture_lib.as_ref().map(|d| d.setup().to_owned()), Some("Setup2".into()), "it opens for the active setup");
}

/// the status of an edit names the setup that was edited, not the active one.
#[test]
fn a_machine_edit_names_the_setup_that_was_edited() {
    let mut h = shell();
    two_setups_with_a_machine(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    st.run(CommandKind::LoadBuiltinMachine("Doosan DNM 5700".into()));
    st.run(CommandKind::EditMachineDialog);
    let editor = st.machine_editor.as_mut().expect("open");
    assert_eq!(editor.setup.as_deref(), Some("Setup1"), "the input state");
    editor.machine.model = "Edited S1".into();
    let (path, edited) = (editor.path.clone(), editor.machine.clone());
    st.run(CommandKind::ActivateSetup(Some("Setup2".into())));
    st.run(CommandKind::EditMachineApply { path, machine: Box::new(edited) });
    assert!(st.status.contains("(Setup1)") && !st.status.contains("(Setup2)"), "{}", *st.status);
}

/// a pick in the command search of a library that is open says so, for each
/// library (the window comes to the front, as the menu row does it).
#[test]
fn a_search_pick_of_an_open_library_says_that_the_window_is_open() {
    use crate::egui_app::browser_pane::cut_recipe_dialog::open_save;
    let mut h = shell();
    let ctx = h.ctx.clone();
    let st = &mut h.state_mut().state;
    st.open_tool_library();
    st.open_machines_window("");
    st.open_post_window("");
    st.open_fixture_library_insert(String::new());
    open_save(&ctx, "Contour1");
    for w in &library_menu::WINDOWS {
        let hit = panes::search_hits(st, w.row.trim_end_matches('\u{2026}')).into_iter().find(|h| h.library == Some(w.library)).expect("the hit");
        *st.status = String::new();
        assert!(panes::search_run_in(&ctx, st, &hit), "{}", w.row);
        assert!(st.status.contains("the window is open"), "{}: {}", w.row, *st.status);
    }
}

/// A pick in the command search of a library that is open brings its window to the front, as the
/// menu row does (the layer order is read, not the status).
#[test]
fn a_search_pick_of_an_open_library_brings_its_window_to_the_front() {
    use crate::egui_app::kit_window::is_top;
    let mut h = shell();
    let ctx = h.ctx.clone();
    let st = &mut h.state_mut().state;
    st.open_machines_window("");
    h.run_steps(3);
    h.state_mut().state.open_post_window("");
    h.run_steps(3);
    assert!(is_top(&ctx, library_menu::window_id(Library::Posts)), "the input state: the Post window is in front");
    assert!(!is_top(&ctx, library_menu::window_id(Library::Machines)), "the input state: Machines is behind");
    let st = &mut h.state_mut().state;
    let hit = panes::search_hits(st, "machines").into_iter().find(|h| h.library == Some(Library::Machines)).expect("the hit");
    assert!(panes::search_run_in(&ctx, st, &hit));
    h.run_steps(3);
    assert!(is_top(&ctx, library_menu::window_id(Library::Machines)), "the pick brought Machines to the front");
}

/// A fixture dialog that a New document or a tab switch ends says so: its draft is dropped, never
/// silently. A Machines window has no draft: no word.
#[test]
fn a_document_change_says_that_it_dropped_a_fixture_dialog() {
    // New document.
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.open_fixture_library_insert("Setup1".into());
    st.open_machines_window("Setup1");
    st.new_document();
    st.drain_actions();
    assert!(st.fixture_lib.is_none(), "the dialog is gone");
    assert!(st.status.contains("Setup1 closed") && st.status.contains("its draft is dropped"), "{}", *st.status);
    assert!(st.status.starts_with("new document"), "and the status of the step stays: {}", *st.status);
    // Tab switch.
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    let first = st.document_id();
    st.new_document();
    st.drain_actions();
    st.open_fixture_library_insert("Setup1".into());
    assert!(st.activate_document(first), "the input state: back to the first tab");
    assert!(st.fixture_lib.is_none(), "the dialog is gone");
    assert!(st.status.contains("its draft is dropped"), "{}", *st.status);
    // Machines window alone: no word.
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.open_machines_window("Setup1");
    *st.status = String::new();
    st.new_document();
    st.drain_actions();
    assert!(!st.status.contains("draft"), "{}", *st.status);
}

/// #3: an idle Apply Cut Recipe window follows the pick of now.
#[test]
fn the_apply_cut_recipe_window_follows_the_pick_of_now() {
    let mut h = shell();
    h.state_mut().state.cut_recipe_apply = true;
    h.run_steps(3);
    assert!(h.query_by_label_contains("Current pick is").is_some(), "the input state: a pick");
    let st = &mut h.state_mut().state;
    st.selection.clear();
    crate::actions::target(st, UiTarget::None);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Current pick is").is_none(), "no pick any more: the window says so");
    assert!(h.query_by_label_contains("needs a pick").is_some());
}

/// #4: text that is typed and not placed is not lost by Setup or New setup: they wait and say why.
#[test]
fn setup_and_new_setup_keep_a_text_that_is_typed_and_not_placed() {
    for door in ["ribbon", "menu"] {
        let mut h = shell();
        let st = &mut h.state_mut().state;
        st.run(CommandKind::AddSetup { carry: false });
        st.start_text_profile();
        st.sketch_ui.text.as_mut().expect("draft").options.text = "SN-7".into();
        let names = setup::names(&st.world);
        let steps = st.history.done_len();
        if door == "ribbon" {
            panes::run_cmd(panes::Cmd::Setups, st);
        } else {
            let id = crate::egui_app::setup_home::menu::items(st, Some("Setup2")).into_iter().find(|i| i.label == "New setup").expect("row").id;
            crate::egui_app::setup_home::menu::pick(&egui::Context::default(), st, Some("Setup2"), &id);
            st.drain_actions();
        }
        assert_eq!(setup::names(&st.world), names, "{door}: no setup was made");
        assert_eq!(st.history.done_len(), steps, "{door}: no step");
        assert!(st.status.contains("text on this page"), "{door}: {}", *st.status);
        // Through `refuse`: the Setup scope holds the word too (an Issues row, not only the status).
        assert_eq!(st.feedback.as_ref().map(|f| f.0), Some(crate::state::ErrorScope::Setup), "{door}: the refusal has its scope");
        assert_eq!(st.sketch_ui.text.as_ref().map(|d| d.options.text.as_str()), Some("SN-7"), "{door}: the draft stays");
    }
}

/// #6: "New setup with this stock and work zero" of another setup is ONE step: one undo takes the
/// activation and the copy back; a refused copy (the open page refuses its edits) changes nothing.
#[test]
fn new_setup_from_another_setup_is_one_step_and_a_refusal_changes_nothing() {
    let row = |st: &State| crate::egui_app::setup_home::menu::items(st, Some("Setup2")).into_iter().find(|i| i.label == "New setup with this stock and work zero").expect("row").id;
    // One step.
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    let (names, steps) = (setup::names(&st.world), st.history.done_len());
    let id = row(st);
    crate::egui_app::setup_home::menu::pick(&egui::Context::default(), st, Some("Setup2"), &id);
    st.drain_actions();
    assert_eq!(setup::names(&st.world).len(), names.len() + 1);
    assert_eq!(st.history.done_len(), steps + 1, "one step");
    assert!(st.history.undo(&st.world));
    assert_eq!(setup::names(&st.world), names, "one undo takes the copy back");
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup1"), "and the activation");
    // A refusal.
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    crate::actions::target(st, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    let camcraft_app::operation::OpParams::Contour { bottom_z, .. } = &mut st.op_ui.params else { panic!("a contour") };
    *bottom_z = camcraft_app::operation::Height::fixed(f64::NAN);
    let (names, steps) = (setup::names(&st.world), st.history.done_len());
    let id = row(st);
    crate::egui_app::setup_home::menu::pick(&egui::Context::default(), st, Some("Setup2"), &id);
    st.drain_actions();
    assert_eq!(setup::names(&st.world), names, "refused: no setup");
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup1"), "refused: the active setup is the same");
    assert_eq!(st.history.done_len(), steps, "refused: no step");
}

/// #2: a confirmed machine switch is for the setup that its question names; if the setup that it
/// would edit is another one when the answer comes, it asks again.
#[test]
fn a_confirmed_machine_switch_asks_again_when_the_setup_is_another() {
    use camcraft_app::machine::Kind;
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    crate::machine_modes::set_machine_mode(st, Kind::Lathe);
    let asked = st.mode_prompt.as_ref().expect("the switch asks").facts.target.clone();
    assert_eq!(asked.as_deref(), Some("Setup1"), "the input state: the question names Setup1");
    st.run(CommandKind::ActivateSetup(Some("Setup2".into())));
    crate::machine_modes::resolve_machine_mode(st, true);
    st.drain_actions();
    assert!(machine::of_setup(&st.world, Some("Setup2")).1.is_none_or(|m| machine::kind(Some(&m)) != Kind::Lathe), "Setup2 was not switched");
    let again = st.mode_prompt.as_ref().map(|p| p.facts.target.clone());
    assert_eq!(again, Some(Some("Setup2".into())), "a new question that names Setup2: {again:?}");
}

/// #18: Setup brings Properties to the front when another tab of its card was in front.
#[test]
fn setup_brings_properties_to_the_front() {
    let mut h = shell();
    h.state_mut().dock.add_tab_beside(&Tab::Properties, Tab::AiChat);
    h.run_steps(3);
    let active = |h: &Harness<'static, ShellUi>, tab: &str| h.state().dock.arrangement().iter().any(|p| p.tab == tab && p.active);
    assert!(active(&h, "AI Chat"), "the input state: AI Chat is in front");
    panes::run_cmd(panes::Cmd::Setups, &mut h.state_mut().state);
    h.run_steps(4);
    assert!(active(&h, "Properties"), "Properties is in front now");
}

/// #6: "New setup with this stock" of a setup that is gone changes nothing.
#[test]
fn new_setup_from_a_gone_setup_changes_nothing() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddSetup { carry: false });
    let (names, steps, active) = (setup::names(&st.world), st.history.done_len(), setup::active(&st.world));
    st.run(CommandKind::AddSetupFrom("Setup9".into()));
    assert_eq!(setup::names(&st.world), names);
    assert_eq!(st.history.done_len(), steps, "no step");
    assert_eq!(setup::active(&st.world), active);
    assert!(st.status.contains("setup not created"), "{}", *st.status);
}
