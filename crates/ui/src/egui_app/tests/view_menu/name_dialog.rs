//! #9758: the name dialog of View > Save current setup... keeps its way (a saved name is
//! replaced with no question) and says so: its button reads "Replace" while the typed name is
//! saved already, and "Save" for each other name.
//! Gate map: covers ui::egui_app::panel_setups.
//! Provenance: our own tests over our own dialog; no vendor material.

use super::super::panel_setups::{harness_with_store, store};
use super::*;

/// Type `name` in the field of the dialog with real key events: the old text is selected and replaced.
fn type_name(h: &mut H, name: &str) {
    super::super::operation_context_menu::enter_text(h, "Name", name);
}

fn is_on(h: &H, word: &str) -> Option<bool> {
    h.query_by_role_and_label(Role::Button, word).map(|b| !b.accesskit_node().is_disabled())
}

#[test]
fn the_name_dialog_says_replace_while_the_typed_name_is_saved() {
    let mut h = harness_with_store(store("replace-word"));
    h.run();
    pick(&mut h, panes::SAVE_SETUP);
    assert!(h.state().state.panel_setups_open, "the row opens the dialog");
    assert_eq!((is_on(&h, "Save"), is_on(&h, "Replace")), (Some(false), None), "no name: Save is off");
    type_name(&mut h, "Bench");
    assert_eq!((is_on(&h, "Save"), is_on(&h, "Replace")), (Some(true), None), "a new name: Save");
    h.get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(3);
    assert_eq!(h.state().state.panel_setups.setups.len(), 1, "one setup saved");
    pick(&mut h, panes::SAVE_SETUP);
    for (typed, replaces) in [("Bench", true), ("  Bench ", true), ("Bench2", false), ("bench", false)] {
        type_name(&mut h, typed);
        let (save, replace) = (is_on(&h, "Save"), is_on(&h, "Replace"));
        if replaces {
            assert_eq!((save, replace), (None, Some(true)), "{typed:?} is saved: the button says Replace");
        } else {
            assert!(save.is_some() && replace.is_none(), "{typed:?} is not saved: the button says Save");
        }
    }
    type_name(&mut h, "Bench");
    h.get_by_role_and_label(Role::Button, "Replace").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.panel_setups.setups.len(), 1, "the name is saved once");
    assert_eq!(&*st.status, "panel setup 'Bench' saved", "replaced with no question");
    assert!(!st.panel_setups_open, "the dialog closes");
}

/// A name of 49 characters is refused: the dialog stays open, keeps the text, says why under the
/// field, and has no Save. After a save that worked it closes, and the next opening starts empty.
#[test]
fn a_refused_name_stays_in_the_dialog_and_a_saved_one_closes_it() {
    use super::super::structural::painted;
    let mut h = harness_with_store(store("refused"));
    h.run();
    pick(&mut h, panes::SAVE_SETUP);
    let long = "n".repeat(49);
    type_name(&mut h, &long);
    assert_eq!(is_on(&h, "Save"), Some(false), "no Save for a name that is too long");
    assert!(painted(&h).iter().any(|(t, _)| t.contains("longer than")), "the reason stands under the field");
    assert!(h.state().state.panel_setups_open && h.state().state.setup_name_draft == long, "the dialog stays and keeps the text");
    type_name(&mut h, "Bench");
    h.get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(4);
    assert!(!h.state().state.panel_setups_open, "a save that worked closes the dialog");
    pick(&mut h, panes::SAVE_SETUP);
    assert_eq!(h.state().state.setup_name_draft, "", "the next opening starts with an empty name");
}

/// A write that fails: the dialog stays open, keeps the name, and shows the reason.
#[test]
fn a_failed_write_keeps_the_dialog_open_with_its_reason() {
    use super::super::structural::painted;
    let dir = store("write-fails").parent().expect("a folder").to_path_buf();
    let file = dir.join("not-a-folder");
    std::fs::write(&file, "x").expect("a file where the folder should be");
    let mut h = harness_with_store(file.join("setups.json"));
    h.run();
    pick(&mut h, panes::SAVE_SETUP);
    type_name(&mut h, "Bench");
    h.get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(5);
    let st = &h.state().state;
    assert!(st.panel_setups_open, "the dialog stays open after a failed write: {:?}", *st.status);
    assert_eq!(st.setup_name_draft, "Bench", "the name is kept");
    assert!(st.issues_view.reasons.get(crate::egui_app::panel_setups::SAVE_AREA).is_some(), "the reason is a row of Issues");
    assert!(painted(&h).iter().any(|(t, _)| Some(t.as_str()) == st.issues_view.reasons.get(crate::egui_app::panel_setups::SAVE_AREA)), "and it stands under the field");
}

/// After a save that worked the dialog is gone in the very frame in which it is closed: no frame
/// paints the window with no body.
#[test]
fn a_saved_name_leaves_no_empty_frame_of_the_dialog() {
    use super::super::structural::painted;
    let mut h = harness_with_store(store("no-empty-frame"));
    h.run();
    pick(&mut h, panes::SAVE_SETUP);
    type_name(&mut h, "Bench");
    h.get_by_role_and_label(Role::Button, "Save").click();
    for frame in 0..8 {
        h.run_steps(1);
        let closed = !h.state().state.panel_setups_open;
        let titled = painted(&h).iter().any(|(t, _)| t == crate::egui_app::panel_setups::TITLE);
        assert!(!(closed && titled), "frame {frame}: the dialog is closed and its title is still painted");
    }
    assert!(!h.state().state.panel_setups_open, "the dialog is closed");
}
