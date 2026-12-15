//! #4457: the holder form's rail of holders grouped by spindle taper - the
//! order, the switch to an editable or a read-only holder, and the draft
//! that stays until Apply. (Moved out of `tool_library_holder_form.rs`:
//! the 400-line law.)
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree; no HSMWorks
//! material involved.

use camcraft_app::commands::UpsertDocumentComponent;
use camcraft_app::component::{ADAPTIVE_PORT, ToolComponent};
use camcraft_app::holder_library::{CAT40, HolderShape};
use egui::accesskit::Role;

use super::tool_library_components::{done, lib_dir, shell, shows};
use super::tool_library_editor::{H, click_window_button, library_window};
use super::tool_library_holder_form::{BUILTIN_ROW, OTHER_ID, draft, holder_shop, open_holders, set_filter, shrink20};
use super::*;
use crate::egui_app::tool_library_dialog::{frame, holder_form, holders};
use crate::state::{ComponentDraft, State};

fn open_holder_with_peer(dir: &std::path::Path) -> H {
    let mut h = shell(dir);
    holder_shop(&mut h);
    let s = HolderShape { taper: CAT40, ..shrink20() };
    let other = ToolComponent::new(OTHER_ID, "Second holder", s.kind().expect("codes")).expect("holder");
    let st = &mut h.state_mut().state;
    let cmd = UpsertDocumentComponent::new(&st.world, other, s.geometry(ADAPTIVE_PORT).expect("outline")).expect("upsert");
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    h.run_steps(2);
    open_holders(&mut h);
    set_filter(&mut h, "shrink 20");
    click_window_button(&mut h, "Shrink 20");
    h
}

fn activate_rail_holder(h: &mut H, label: &str) {
    use egui_kittest::kittest::NodeT;

    let row = library_window(h).get_by_role_and_label(Role::Button, label);
    assert!(!row.accesskit_node().is_disabled(), "{label} offers activation");
    // The tree includes rows outside the scroll clip. Send the button's
    // accessibility action so the draft test cannot pass on a missed click.
    row.click_accesskit();
    h.run_steps(3);
}

fn active_draft(h: &H) -> &ComponentDraft {
    h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).expect("editable holder")
}

#[test]
fn holder_form_rail_groups_rows_to_the_left_of_the_fields() {
    let h = open_holder_with_peer(&lib_dir("4457-rail-layout"));
    let node = library_window(&h);
    let rect = |label: &str| node.get_by_role_and_label(Role::Label, label).rect();
    let rail = rect(holder_form::rail::HEADING);
    let bt40 = rect("BT40");
    let cat40 = rect("CAT40");
    let user = node.get_by_role_and_label(Role::Button, "Shrink 20").rect();
    let peer = node.get_by_role_and_label(Role::Button, "Second holder").rect();
    let built_in = node.get_by_role_and_label(Role::Button, BUILTIN_ROW).rect();
    let machine = holders::machine_taper(&h.state().state);
    let order = holders::tapers(&holders::rows(), machine.as_deref());
    for pair in order.windows(2) {
        assert!(rect(holders::group_name(pair[0])).top() < rect(holders::group_name(pair[1])).top(), "Holders page order: {pair:?}");
    }
    assert!(bt40.bottom() <= user.top() && user.bottom() <= built_in.top(), "the user and built-in BT40 rows share a group");
    assert!(cat40.bottom() <= peer.top(), "the CAT40 document holder follows its taper heading");
    assert!(rail.right() < rect(holder_form::TAPER).left(), "the rail stands left of the fields");
}

#[test]
fn holder_form_rail_switches_to_editable_and_read_only_holders() {
    let mut h = open_holder_with_peer(&lib_dir("4457-rail-open"));
    let before = done(&h);
    assert!(!shows(&h, holder_form::SWITCH_DIRTY), "the starting draft is clean");
    activate_rail_holder(&mut h, "Second holder");
    assert_eq!(active_draft(&h).id, OTHER_ID, "open the document holder for editing");
    assert!(shows(&h, holder_form::NOSE));
    let row = library_window(&h).get_by_role_and_label(Role::Button, BUILTIN_ROW);
    let bounds = row.rect();
    assert!(
        h.ctx.interactive_rects_last_pass().iter().any(|hit| hit.contains(bounds.center()) && hit.min.distance(bounds.min) < 1.0),
        "{BUILTIN_ROW} has a live pointer target at {bounds:?}"
    );
    row.click();
    h.run_steps(3);
    let view = h.state().state.tool_library.as_ref().expect("tool library");
    assert!(view.component_edit.is_none(), "the editable draft closes");
    assert_eq!(view.holders.open.as_deref(), Some("BT40 ER32"));
    assert!(shows(&h, holders::READ_ONLY));
    assert!(library_window(&h).query_all_by_role_and_label(Role::Button, frame::APPLY).next().is_none(), "a built-in holder has no Apply");
    assert_eq!(done(&h), before, "navigation does not change the document");
}

#[test]
fn holder_form_rail_keeps_dirty_draft_until_applied() {
    let mut h = open_holder_with_peer(&lib_dir("4457-rail-dirty"));
    let before = done(&h);
    let groups = State::holder_group_builds();
    draft(&mut h, |d| d.name = "Shrink 20 revised".to_owned());
    let dirty = active_draft(&h).clone();
    assert!(shows(&h, holder_form::SWITCH_DIRTY), "the edit made the draft dirty");
    for target in ["Second holder", BUILTIN_ROW] {
        activate_rail_holder(&mut h, target);
        assert_eq!(active_draft(&h), &dirty, "{target} cannot replace the draft");
        assert!(shows(&h, holder_form::SWITCH_DIRTY), "the form tells the user how to switch");
    }
    assert_eq!(done(&h), before, "a refused switch does not apply the draft");
    click_window_button(&mut h, frame::APPLY);
    assert_eq!(done(&h), before + 1, "only Apply changes the holder");
    assert!(!shows(&h, holder_form::SWITCH_DIRTY), "the applied draft is clean");
    assert!(State::holder_group_builds() > groups, "the applied name updates the rail");
    assert!(library_window(&h).query_all_by_role_and_label(Role::Button, "Shrink 20 revised").next().is_some());
    activate_rail_holder(&mut h, "Second holder");
    assert_eq!(active_draft(&h).id, OTHER_ID, "the same switch works once the draft is clean");
}
