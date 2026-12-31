//! #6302 (slice G3): the holder form's taper and clamp pickers are kit
//! dropdowns on kit rows. A real pointer pick writes the draft, Apply
//! lands it as one undo step, and undo gives the holder back. The picked
//! row keeps its words and its order.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::holder_library::{CAT40, HolderShape, ShapeClamp};

use super::*;
use crate::egui_app::tool_library_dialog::{frame, holder_form};

fn draft_shape(h: &H) -> HolderShape {
    let d = h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).and_then(|d| d.shape);
    d.unwrap_or_else(|| panic!("the holder form is open"))
}

/// Pick `words` in the dropdown that shows `shown`, with the pointer.
fn pick(h: &mut H, shown: &str, words: &str) {
    h.get_by_role_and_label(Role::ComboBox, shown).click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words)).click();
    h.run_steps(2);
}

fn open_shrink20(name: &str) -> H {
    let dir = lib_dir(name);
    let mut h = shell(&dir);
    holder_shop(&mut h);
    open_holders(&mut h);
    set_filter(&mut h, "shrink 20");
    super::tool_library_holders_ui::edit_holder(&mut h, "Shrink 20");
    assert!(shows(&h, holder_form::TAPER) && shows(&h, holder_form::CLAMP), "the rows keep their labels");
    h
}

#[test]
fn the_clamp_dropdown_picks_by_pointer_into_the_draft_only() {
    let mut h = open_shrink20("6302-g3-clamp");
    let n0 = done(&h);
    pick(&mut h, holder_form::CLAMP, "Weldon side lock");
    assert_eq!(draft_shape(&h).clamp, ShapeClamp::Weldon, "the pick writes the clamp into the draft");
    assert_eq!(done(&h), n0, "a pick alone changes no document");
}

#[test]
fn the_taper_dropdown_picks_by_pointer_applies_and_undoes() {
    let mut h = open_shrink20("6302-g3-taper");
    let n0 = done(&h);
    pick(&mut h, holder_form::TAPER, CAT40.name);
    assert_eq!(draft_shape(&h).taper, CAT40, "the pick writes the taper into the draft");
    assert_eq!(done(&h), n0, "a pick alone changes no document");
    click_window_button(&mut h, frame::APPLY);
    assert_eq!(done(&h), n0 + 1, "Apply lands the pick as one undo step");
    undo(&mut h);
    assert_eq!(done(&h), n0, "undo gives the holder back");
}
