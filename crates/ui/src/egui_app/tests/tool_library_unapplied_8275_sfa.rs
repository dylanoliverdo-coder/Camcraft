//! #8275 (pre-review round 2 of #8307): a holder pick read before a body
//! or a stack landed is read again from the tool, so the footer cannot
//! land it over that body later; a holder and an emptied stack (Detach)
//! land together; the doors from outside the editor show the Tools page
//! and leave the tab of the tool that stays open alone.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_summary, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;

use super::super::tool_library_assembly::{body, holder, open_body, pick, reference, tall_window, window};
use super::super::tool_library_components::{A, INSERT, done, lib_dir, shell, shop};
use super::super::tool_library_editor::{H, click_window_button, two_tools};
use super::super::*;
use super::{TOOL, open_tool};
use crate::egui_app::tool_library_dialog::frame::APPLY;
use crate::egui_app::tool_library_dialog::stack;
use crate::state::{CommandKind, ComponentAction, LibraryPage, StackDraft};

fn landed(h: &H, name: &str) -> Option<camcraft_app::schema::ToolBody> {
    let st = &h.state().state;
    model::find_by_name(&st.world, name).and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
}

fn stored_stack(h: &H, name: &str) -> Option<Vec<AssemblyLink>> {
    let st = &h.state().state;
    model::find_by_name(&st.world, name).and_then(|e| ta::assembly_of(&st.world, &e)).map(|a| a.0)
}

fn drafts(h: &H) -> Vec<&'static str> {
    h.state().state.unapplied_drafts()
}

/// The stack draft of tool A: the links of `wants`, in order.
fn draft_stack(h: &mut H, wants: &[&str]) -> Vec<AssemblyLink> {
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in wants {
        let offer = stack::candidates(&links, &table);
        let found = offer.iter().find(|(_, l)| l.component == *want).map(|(_, l)| l.clone());
        assert!(found.is_some(), "{want} is offered: {offer:?}");
        links.extend(found);
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(StackDraft { tool: A.to_owned(), synced: doc, links: links.clone() });
    }
    h.run_steps(2);
    links
}

fn page(h: &H) -> Option<LibraryPage> {
    h.state().state.tool_library.as_ref().map(|v| v.page)
}

/// SF-A: holder pick and stack refused; the user follows the refusal and
/// applies the stack with its own button. The pick is then read again from
/// the tool (nothing unapplied), and a later footer Apply does not replace
/// the stack's holder body with the old pick.
#[test]
fn applying_the_stack_reads_the_holder_again() {
    let dir = lib_dir("unapplied8275sfa");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in(&mut h);
    let links = draft_stack(&mut h, &["bt40-cyl20", "fly-25", INSERT]);
    pick(&mut h, "BT40 ER32");
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(drafts(&h).len(), 2, "refused, both stay: {:?}", drafts(&h));
    let set = CommandKind::Component(ComponentAction::SetStack { tool: A.to_owned(), links: Some(links.clone()) });
    h.state_mut().state.pending.push_back(set);
    h.run_steps(4);
    assert_eq!(stored_stack(&h, A).as_ref(), Some(&links), "Apply stack landed; status: {}", h.state().state.status);
    assert!(drafts(&h).is_empty(), "the holder pick is read again from the tool: {:?}", drafts(&h));
    assert_ne!(holder(&mut h).library.as_deref(), Some("BT40 ER32"), "the old pick is gone");
    let status = h.state().state.status.to_string();
    assert!(status.contains("replaced its unapplied edits in the holder"), "the pick does not go without a word: {status}");
    let facets = landed(&h, A).map(|b| b.facets);
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(done(&h), before, "the footer has nothing to land; status: {}", h.state().state.status);
    assert_eq!(reference(&h, A), None, "no holder replaced the stack's body");
    let now = landed(&h, A).map(|b| b.facets);
    assert!(facets.zip(now).is_some_and(|(a, b)| std::sync::Arc::ptr_eq(&a, &b)), "the stack's body stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SF-A: the same with an imported body and its own Apply body.
#[test]
fn applying_the_body_reads_the_holder_again() {
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let path = super::super::tool_body::temp_stl("unapplied8275sfb");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(drafts(&h).len(), 2, "refused, both stay: {:?}", drafts(&h));
    h.state_mut().state.with_library_draft(|st, _| st.queue_apply_tool_body());
    let apply = h.state_mut().state.pending.pop_back();
    assert!(matches!(apply, Some(CommandKind::SetToolBody { .. })), "Apply body queued its command: {apply:?}");
    if let Some(apply) = apply {
        h.state_mut().state.run(apply);
    }
    // Before the next draw reads the holder draft again, a pick read
    // before the body landed is not unapplied either.
    assert!(drafts(&h).is_empty(), "no frame yet: {:?}", drafts(&h));
    h.run_steps(4);
    assert_eq!(landed(&h, TOOL).map(|b| b.source), Some("holder.stl".to_owned()), "status: {}", h.state().state.status);
    assert!(drafts(&h).is_empty(), "the holder pick is read again from the tool: {:?}", drafts(&h));
    assert_eq!(holder(&mut h).library, None, "the old pick is gone");
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(done(&h), before, "the footer has nothing to land; status: {}", h.state().state.status);
    assert_eq!(reference(&h, TOOL), None, "no holder replaced the imported body");
    assert_eq!(body(&mut h).source, "holder.stl", "the imported body stays");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// NIT-1: an emptied stack lands as Detach, which writes no body, so a
/// holder pick beside it is not refused: both land as one undo step.
#[test]
fn a_holder_and_an_emptied_stack_land_together() {
    let dir = lib_dir("unapplied8275sfc");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in(&mut h);
    assert!(stored_stack(&h, A).is_some_and(|s| !s.is_empty()), "the tool has a stack");
    draft_stack(&mut h, &[]);
    pick(&mut h, "BT40 ER32");
    assert_eq!(drafts(&h).len(), 2, "{:?}", drafts(&h));
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    let status = h.state().state.status.clone();
    assert!(!status.contains("each replace"), "not refused: {status}");
    assert_eq!(done(&h), before + 1, "one undo step; status: {status}");
    assert_eq!(reference(&h, A).map(|r| r.entry), Some("BT40 ER32".to_owned()), "the holder landed");
    assert_eq!(stored_stack(&h, A), None, "the stack was detached");
    assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Review of #8822: a command that leaves the tool as it was keeps a stack
/// draft too, with nothing said.
#[test]
fn another_command_keeps_the_stack_draft() {
    let dir = lib_dir("unapplied8822stack");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in(&mut h);
    let links = draft_stack(&mut h, &["bt40-cyl20", "fly-25", INSERT]);
    two_tools(&mut h);
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    let kept = h.state().state.tool_library.as_ref().and_then(|v| v.stack.as_ref()).map(|d| d.links.clone());
    assert_eq!(kept.as_ref(), Some(&links), "the draft stays");
    assert_eq!(drafts(&h).len(), 1, "and still waits for Apply: {:?}", drafts(&h));
    assert!(!h.state().state.status.contains("replaced its"), "{}", h.state().state.status);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Review of #8822: a stack draft that the user emptied is an edit too. A
/// command that gives the tool another stack says that it went.
#[test]
fn an_emptied_stack_draft_does_not_go_without_a_word() {
    let dir = lib_dir("unapplied8822empty");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in(&mut h);
    let mut links = stored_stack(&h, A).expect("the tool has a stack");
    draft_stack(&mut h, &[]);
    assert_eq!(drafts(&h), ["the component stack"]);
    let turned = links.get_mut(1).and_then(|l| l.mount.as_mut()).expect("the cutter head on its arbor");
    turned.z_rot_deg = 90.0;
    let set = CommandKind::Component(ComponentAction::SetStack { tool: A.to_owned(), links: Some(links.clone()) });
    h.state_mut().state.pending.push_back(set);
    h.run_steps(4);
    let status = h.state().state.status.to_string();
    assert_eq!(stored_stack(&h, A), Some(links), "{status}");
    assert!(status.contains("replaced its unapplied edits in the component stack"), "{status}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The links of the editor's stack draft, when it is a draft of tool A.
fn draft_links(h: &H) -> Option<Vec<AssemblyLink>> {
    let v = h.state().state.tool_library.as_ref()?;
    v.stack.as_ref().filter(|d| d.tool == A).map(|d| d.links.clone())
}

/// #9230: a stack draft that nobody edited follows the tool while the Holder
/// section is folded, so no later command reports it as lost. The tool starts
/// with a stack, and without one.
#[test]
fn an_unedited_stack_draft_is_not_reported_as_lost() {
    use super::super::tool_library_editor::show_section;
    use crate::state::ToolSection;
    for stacked in [true, false] {
        let dir = lib_dir("unapplied9230");
        let mut h = shell(&dir);
        shop(&mut h, true);
        let mut links = stored_stack(&h, A).expect("the shop gives a stack");
        if !stacked {
            let detach = CommandKind::Component(ComponentAction::SetStack { tool: A.to_owned(), links: None });
            h.state_mut().state.pending.push_back(detach);
            h.run_steps(4);
            assert_eq!(stored_stack(&h, A), None, "{}", h.state().state.status);
        }
        open_in(&mut h);
        show_section(&mut h, ToolSection::Holder);
        show_section(&mut h, ToolSection::Tool);
        let start = stored_stack(&h, A).unwrap_or_default();
        assert_eq!(draft_links(&h), Some(start), "the stack draft was read before the fold");
        for turn in [90.0, 180.0] {
            let mount = links.get_mut(1).and_then(|l| l.mount.as_mut()).expect("the cutter head on its arbor");
            mount.z_rot_deg = turn;
            let before = done(&h);
            let set = CommandKind::Component(ComponentAction::SetStack { tool: A.to_owned(), links: Some(links.clone()) });
            h.state_mut().state.pending.push_back(set);
            h.run_steps(4);
            let status = h.state().state.status.to_string();
            assert_eq!(done(&h), before + 1, "SetStack ran: {status}");
            assert_eq!(stored_stack(&h, A).as_ref(), Some(&links), "{status}");
            assert!(!status.contains("replaced its"), "stacked {stacked}, turn {turn}: {status}");
            assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
        }
        assert_eq!(draft_links(&h).as_ref(), Some(&links), "the draft was read again");
        h.state_mut().state.doc_version += 1;
        h.run_steps(3);
        assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// #9088: a holder set after the body's Apply takes no unapplied edit, and the
/// status line says no loss.
#[test]
fn a_holder_after_an_applied_body_names_no_loss() {
    let path = super::super::tool_body::temp_stl("applied9230body");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let top = super::super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(4);
    assert_eq!(landed(&h, TOOL).map(|b| b.source), Some("holder.stl".to_owned()), "{}", h.state().state.status);
    let set = CommandKind::SetToolHolder { name: TOOL.into(), entry: "BT30 ER20".into(), gauge: None, projection: None };
    h.state_mut().state.pending.push_back(set);
    h.run_steps(4);
    let status = h.state().state.status.to_string();
    assert_eq!(reference(&h, TOOL).map(|r| r.entry), Some("BT30 ER20".to_owned()), "{status}");
    assert!(!status.contains("replaced its"), "{status}");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// Review of #8822: the same for an imported body. The body that its own Apply
/// lands says nothing of a lost edit.
#[test]
fn an_imported_body_draft_does_not_go_without_a_word() {
    let path = super::super::tool_body::temp_stl("unapplied8822body");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    for own in [true, false] {
        let mut h = tall_window(TOOL);
        open_body(&mut h);
        let top = super::super::tool_body::shank_top(&h.state().state);
        h.state_mut().state.with_library_draft(|st, _| {
            st.import_tool_body_from(&path);
            st.tool_body_ui.offset = top;
        });
        h.run_steps(2);
        assert_eq!(drafts(&h), ["the body"]);
        if own {
            click_window_button(&mut h, APPLY);
        } else {
            h.state_mut().state.pending.push_back(CommandKind::SetToolHolder { name: TOOL.into(), entry: "BT30 ER20".into(), gauge: None, projection: None });
        }
        h.run_steps(4);
        let status = h.state().state.status.to_string();
        assert_eq!(landed(&h, TOOL).is_some_and(|b| b.source == "holder.stl"), own, "{status}");
        assert_eq!(status.contains("replaced its unapplied edits in the body"), !own, "{status}");
        assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
    }
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// A tool that is deleted under its editor takes both drafts along, and the
/// status line names them.
#[test]
fn a_deleted_tool_names_the_body_and_the_stack_that_went() {
    let dir = lib_dir("unapplied8822gone");
    let path = super::super::tool_body::temp_stl("unapplied8822gone");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in(&mut h);
    draft_stack(&mut h, &[]);
    h.state_mut().state.with_library_draft(|st, _| st.import_tool_body_from(&path));
    h.run_steps(2);
    assert_eq!(drafts(&h), ["the body", "the component stack"]);
    h.state_mut().state.pending.push_back(CommandKind::DeleteTool(A.to_owned()));
    h.run_steps(4);
    let status = h.state().state.status.to_string();
    assert!(status.contains("is gone, and its unapplied edits in the body, the component stack went with it"), "{status}");
    for d in [dir.as_path(), path.parent().unwrap_or(std::path::Path::new("."))] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// NIT-2: a door from the Holders page that asks shows the Tools page
/// first, so Keep editing finds the editor and its drafts.
#[test]
fn a_door_from_the_holders_page_shows_the_tools_page() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    pick(&mut h, "BT30 ER20");
    h.state_mut().state.open_holder_in_library(Some("BT30 ER20"));
    h.run_steps(3);
    assert_eq!(page(&h), Some(LibraryPage::Holders));
    crate::egui_app::tool_library_dialog::leave::open_tool(&mut h.state_mut().state, &other);
    h.run_steps(3);
    assert_eq!(page(&h), Some(LibraryPage::Tools));
    assert_eq!(open_tool(&h), Some(other));
    assert_eq!(reference(&h, TOOL), Some(super::bt30()));
}

fn open_in(h: &mut H) {
    super::super::tool_library_editor::open_in_window(h, A);
}
