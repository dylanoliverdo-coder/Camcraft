//! #9962, the owner rule for a window that was opened when the document named no setup: the
//! first Setup click names the unnamed setup (Setup1) and makes Setup2; the window belongs to
//! Setup1 from then on (title, body, edits), not to whatever is active.
//! Gate map: covers ui::egui_app (library_menu, machine_editor), ui::state_first_setup.
//! Provenance: our own tests over our own shell; no vendor material.

use camcraft_app::{machine, setup};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::structural::painted;
use super::*;
use crate::egui_app::panes::library_menu::{self, Library};
use crate::state::CommandKind;

fn shell() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

/// The Library button, then the row (real clicks).
fn row(h: &mut Harness<'static, ShellUi>, library: Library) {
    let label = library_menu::WINDOWS.iter().find(|w| w.library == library).map_or("", |w| w.row);
    h.get_by_role_and_label(Role::Button, library_menu::LIBRARY_MENU).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

/// The ribbon's Setup command (its button's own path: an open library window covers the button,
/// so a click does not reach it).
fn setup_click(h: &mut Harness<'static, ShellUi>) {
    panes::run_cmd(panes::Cmd::Setups, &mut h.state_mut().state);
    h.run_steps(4);
}

fn said(h: &Harness<'static, ShellUi>, text: &str) -> bool {
    painted(h).iter().any(|(t, _)| t.contains(text))
}

#[test]
fn a_library_window_opened_for_the_unnamed_setup_belongs_to_setup1_after_the_setup_click() {
    for library in [Library::Machines, Library::Posts] {
        let mut h = shell();
        assert!(setup::names(&h.state().state.world).is_empty(), "the input state: no named setup");
        row(&mut h, library);
        let owner = |h: &Harness<'static, ShellUi>| if library == Library::Machines { h.state().state.machines_pane.window.clone() } else { h.state().state.post_window.clone() };
        assert_eq!(owner(&h), Some(String::new()), "{library:?}: the input state: opened for the unnamed setup");
        setup_click(&mut h);
        let st = &h.state().state;
        assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "the input state");
        assert_eq!(setup::active(&st.world).as_deref(), Some("Setup2"), "the input state: Setup2 is active");
        assert_eq!(owner(&h), Some("Setup1".into()), "{library:?}: the window belongs to Setup1");
        let title = if library == Library::Machines { "Machines - Setup1" } else { "Post process - Setup1" };
        assert!(said(&h, title), "{library:?}: the title names Setup1");
        assert!(said(&h, "Setup1 is not the active setup"), "{library:?}: its body does not edit Setup2 under it");
        // One undo takes both setups away: the owner is gone, the window closes with a word.
        crate::actions::undo(&mut h.state_mut().state);
        h.run_steps(3);
        assert!(setup::names(&h.state().state.world).is_empty(), "{library:?}: the input state: both setups are gone");
        assert_eq!(owner(&h), None, "{library:?}: the window closed");
        assert!(h.state().state.status.contains("Setup1"), "{library:?}: with a word: {}", *h.state().state.status);
    }
}

#[test]
fn the_machine_editor_of_the_unnamed_setup_applies_to_setup1_after_the_setup_click() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::LoadBuiltinMachine("Doosan DNM 5700".into()));
    st.run(CommandKind::EditMachineDialog);
    let editor = st.machine_editor.as_mut().expect("the editor is open");
    editor.machine.model = "Edited unnamed".into();
    let (path, edited) = (editor.path.clone(), editor.machine.clone());
    assert!(setup::names(&st.world).is_empty(), "the input state: no named setup");
    setup_click(&mut h);
    let st = &mut h.state_mut().state;
    assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "the input state");
    st.run(CommandKind::EditMachineApply { path, machine: Box::new(edited) });
    assert_eq!(machine::of_setup(&st.world, Some("Setup1")).1.map(|m| m.model), Some("Edited unnamed".into()), "Setup1 has the edit");
    assert_ne!(machine::of_setup(&st.world, Some("Setup2")).1.map(|m| m.model), Some("Edited unnamed".into()), "Setup2 does not");
}

#[test]
fn a_fixtures_dialog_of_the_unnamed_setup_belongs_to_setup1_after_the_setup_click() {
    let mut h = shell();
    h.state_mut().state.open_fixture_library_insert(String::new());
    setup_click(&mut h);
    let Some(crate::state::FixtureLibDialog::Insert(d)) = h.state().state.fixture_lib.as_ref() else { panic!("the dialog stays open") };
    assert_eq!(d.setup, "Setup1", "the draft names the setup that took over the unnamed one");
}

#[test]
fn a_machine_type_question_of_the_unnamed_document_asks_again_after_the_setup_click() {
    let mut h = shell();
    crate::machine_modes::set_machine_mode(&mut h.state_mut().state, machine::Kind::Lathe);
    let asked = h.state().state.mode_prompt.as_ref().map(|p| p.facts.target.clone());
    assert_eq!(asked, Some(None), "the input state: the question is for the document");
    setup_click(&mut h);
    let st = &mut h.state_mut().state;
    crate::machine_modes::resolve_machine_mode(st, true);
    st.drain_actions();
    assert!(machine::of_setup(&st.world, Some("Setup2")).1.is_none_or(|m| machine::kind(Some(&m)) != machine::Kind::Lathe), "Setup2 was not switched");
    assert_eq!(st.mode_prompt.as_ref().map(|p| p.facts.target.clone()), Some(Some("Setup2".into())), "it asks again, for Setup2");
}

/// The Save dialog of the Fixtures library, opened for the unnamed setup.
#[test]
fn a_fixtures_save_dialog_of_the_unnamed_setup_belongs_to_setup1_after_the_setup_click() {
    let mut h = shell();
    h.state_mut().state.open_fixture_library_save(String::new());
    setup_click(&mut h);
    let Some(crate::state::FixtureLibDialog::Save(d)) = h.state().state.fixture_lib.as_ref() else { panic!("the dialog stays open") };
    assert_eq!(d.setup, "Setup1");
}

/// Setups that appear while a window stands open, and not by the Setup step: the redo of a Setup
/// click, with the windows opened for the unnamed setup in between.
#[test]
fn a_window_of_the_unnamed_setup_belongs_to_setup1_after_a_redo() {
    let mut h = shell();
    setup_click(&mut h);
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert!(setup::names(&st.world).is_empty(), "the input state: no setup");
    st.open_machines_window("");
    st.open_post_window("");
    st.open_fixture_library_insert(String::new());
    crate::actions::redo(st);
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "the input state: redo made them");
    assert_eq!(st.machines_pane.window.as_deref(), Some("Setup1"));
    assert_eq!(st.post_window.as_deref(), Some("Setup1"));
    assert_eq!(st.fixture_lib.as_ref().map(|d| d.setup().to_owned()), Some("Setup1".into()));
}

/// Second guard: setups that an agent makes (no Setup step) while the editor stands open for the
/// unnamed setup: Apply lands on the first setup, never on the active one.
#[test]
fn the_machine_editor_of_the_unnamed_setup_never_applies_to_the_active_setup() {
    use camcraft_app::commands::CreateSetup;
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::LoadBuiltinMachine("Doosan DNM 5700".into()));
    st.run(CommandKind::EditMachineDialog);
    let editor = st.machine_editor.as_mut().expect("open");
    editor.machine.model = "Edited unnamed".into();
    let (path, edited) = (editor.path.clone(), editor.machine.clone());
    st.execute_edit(CreateSetup::new(&st.world, None, None).expect("Setup1"));
    st.execute_edit(CreateSetup::new(&st.world, None, Some("Setup1")).expect("Setup2"));
    assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "the input state");
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup2"), "the input state: Setup2 is active");
    st.run(CommandKind::EditMachineApply { path, machine: Box::new(edited) });
    assert_eq!(machine::of_setup(&st.world, Some("Setup1")).1.map(|m| m.model), Some("Edited unnamed".into()), "Setup1 has the edit");
    assert_ne!(machine::of_setup(&st.world, Some("Setup2")).1.map(|m| m.model), Some("Edited unnamed".into()), "Setup2 does not");
}

/// Second guard: the row never keeps a window of the unnamed setup once the document names setups
/// (made without the Setup step): it belongs to the first setup, not to the active one.
#[test]
fn the_library_row_does_not_keep_an_unnamed_window_once_setups_exist() {
    use camcraft_app::commands::CreateSetup;
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.open_machines_window("");
    st.execute_edit(CreateSetup::new(&st.world, None, None).expect("Setup1"));
    st.execute_edit(CreateSetup::new(&st.world, None, Some("Setup1")).expect("Setup2"));
    library_menu::open_in(st, Library::Machines);
    assert_eq!(st.machines_pane.window.as_deref(), Some("Setup1"), "the first setup, not the unnamed one and not the active one");
}

/// A New document ends the windows of the old one: a same name in the new document is not the same
/// setup.
#[test]
fn a_new_document_ends_the_windows_of_the_old_one() {
    let mut h = shell();
    setup_click(&mut h);
    let st = &mut h.state_mut().state;
    st.open_machines_window("Setup1");
    st.open_fixture_library_insert("Setup1".into());
    st.new_document();
    st.drain_actions();
    assert!(st.machines_pane.window.is_none(), "the Machines window is gone");
    assert!(st.fixture_lib.is_none(), "the fixture dialog is gone");
}

/// The same for the blank page that a New document reuses: its open sequence ends them too.
#[test]
fn a_new_document_on_a_blank_page_ends_the_windows_too() {
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.open_machines_window("Setup1");
    st.open_fixture_library_insert("Setup1".into());
    st.new_document();
    st.drain_actions();
    assert!(st.machines_pane.window.is_none() && st.fixture_lib.is_none(), "both are gone");
}
