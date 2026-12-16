//! #7023: the Catalog list at the window's initial width keeps its Add
//! button whole and each category apart from its count. The pins read
//! the rects that the kit publishes through AccessKit and the clip that
//! egui holds for each widget; they scroll nothing.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::categories::{ALL, GROUPS, label};
use crate::egui_app::tool_library_dialog::list::ADD;
use crate::state::ToolSource;

/// The shell at 1280 x 720 with the library window open on its Catalog.
fn catalog_at_initial_width() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(2);
    h.state_mut().state.close_tool_in_library();
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.source = ToolSource::Catalog;
    }
    h.run_steps(4);
    h
}

/// The clip that egui held for the widget in the frame just drawn.
fn clip_of(h: &H, id: egui::accesskit::NodeId) -> Option<egui::Rect> {
    h.ctx.viewport(|v| {
        v.prev_pass.widgets.layers().flat_map(|(_, ws)| ws.iter()).find(|w| w.id.accesskit_id() == id).map(|w| w.interact_rect)
    })
}

/// The Add button of the first Catalog row stands whole inside the window
/// and egui does not clip it, with no scroll.
#[test]
fn the_catalog_add_button_is_whole_at_the_initial_width() {
    let h = catalog_at_initial_width();
    let win = library_window(&h).rect();
    let add = h.query_all_by_role_and_label(Role::Button, ADD).next().unwrap_or_else(|| panic!("a Catalog row has Add"));
    let (rect, id) = (add.rect(), add.accesskit_node().locate().0);
    let heads: Vec<String> = crate::egui_app::tool_library_dialog::list::heads(camcraft_app::units::Unit::Millimeters)
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| format!("{t}:{:?}", h.query_all_by_label(t).next().map(|n| n.rect())))
        .collect();
    assert!(rect.width() >= 24.0, "Add {rect:?} is wide enough to read and press");
    assert!(win.contains_rect(rect), "Add {rect:?} stands inside the window {win:?}");
    let clip = clip_of(&h, id).unwrap_or_else(|| panic!("Add is drawn"));
    assert!(clip.expand(1.0).contains_rect(rect), "the clip {clip:?} leaves Add {rect:?} whole; window {win:?}; heads {heads:?}");
}

/// The "in document" mark of a row the document has stands whole too.
#[test]
fn the_in_document_mark_is_whole_at_the_initial_width() {
    let h = catalog_at_initial_width();
    let mark = h.query_all_by_label(crate::egui_app::tool_library_dialog::list::IN_DOCUMENT).next().unwrap_or_else(|| panic!("a Catalog row is in the document"));
    let (rect, id) = (mark.rect(), mark.accesskit_node().locate().0);
    let clip = clip_of(&h, id).unwrap_or_else(|| panic!("the mark is drawn"));
    assert!(clip.expand(1.0).contains_rect(rect), "the clip {clip:?} leaves the mark {rect:?} whole");
}

/// The rect of the first label that reads as a two-digit number, on the
/// row of `name_rect`, right of the name.
fn two_digit_count(h: &H, name_rect: egui::Rect) -> Option<(usize, egui::Rect, egui::accesskit::NodeId)> {
    (10..=99_usize).find_map(|n| {
        h.query_all_by_label(&n.to_string())
            .find(|x| (x.rect().center().y - name_rect.center().y).abs() < name_rect.height() / 2.0 && x.rect().left() > name_rect.center().x && x.rect().left() < name_rect.right() + 200.0)
            .map(|x| (n, x.rect(), x.accesskit_node().locate().0))
    })
}

/// A two-digit count (the Done-means case) stands right of its name, whole
/// and unclipped inside the window. Flat end mills and the long
/// "Thread, T-slot, undercut" row both have one in the catalog.
#[test]
fn a_two_digit_count_stands_whole_right_of_its_name_at_the_initial_width() {
    use crate::state::ToolCategory;
    let h = catalog_at_initial_width();
    let win = library_window(&h).rect();
    for cat in [ToolCategory::FlatEndMills, ToolCategory::ThreadSlotForm] {
        let name = label(cat);
        let b = h.query_all_by_role_and_label(Role::Button, name).next().unwrap_or_else(|| panic!("the row {name:?}")).rect();
        let (n, c, id) = two_digit_count(&h, b).unwrap_or_else(|| panic!("{name:?} shows a two-digit count"));
        assert!(c.left() >= b.right() - 0.5, "the count {n} {c:?} overlaps {name:?} {b:?}");
        assert!(win.contains_rect(c), "the count {n} {c:?} stands inside the window {win:?}");
        let clip = clip_of(&h, id).unwrap_or_else(|| panic!("the count is drawn"));
        assert!(clip.expand(1.0).contains_rect(c), "the clip {clip:?} leaves the count {n} {c:?} whole");
    }
}

/// The long category name is cut to its room, and its hover shows the
/// whole name.
#[test]
fn the_hover_of_a_cut_category_name_shows_the_whole_name() {
    use crate::state::ToolCategory;
    let mut h = catalog_at_initial_width();
    let name = label(ToolCategory::ThreadSlotForm);
    assert_eq!(h.query_all_by_label(name).count(), 1, "before the hover only the row has the name");
    h.query_all_by_role_and_label(Role::Button, name).next().unwrap_or_else(|| panic!("the row {name:?}")).hover();
    h.run_steps(8);
    assert!(h.query_all_by_label(name).count() >= 2, "the tooltip shows the whole name {name:?}");
}

/// The least width of a flexible column is its head's width, for any room
/// and for a head wider than its wish; the spare room goes to the name
/// first, and no column goes over its wish.
#[test]
fn a_flexible_column_never_goes_under_its_head_width() {
    use crate::egui_app::tool_library_dialog::list::flex_mins;
    let floors = [60.0, 50.0, 66.0];
    let wanted = [120.0, 70.0, 60.0];
    for room in [-500.0, 0.0, 100.0, 176.0, 200.0, 240.0, 1000.0, f32::MAX] {
        let m = flex_mins(room, floors, wanted);
        for i in 0..3 {
            assert!(m[i] >= floors[i], "room {room}: column {i} is {} under its head width {}", m[i], floors[i]);
            assert!(m[i] <= wanted[i].max(floors[i]), "room {room}: column {i} is {} over its wish", m[i]);
        }
    }
    // The holder's head (66) is wider than its wish (60): it keeps 66.
    assert_eq!(flex_mins(1000.0, floors, wanted)[2], 66.0);
    // Little spare room: the name takes it before the type does.
    let m = flex_mins(floors.iter().sum::<f32>() + 20.0, floors, wanted);
    assert_eq!((m[0], m[1]), (80.0, 50.0), "the name gets the spare room first");
}

/// Each category row keeps its count right of its name, apart from it and
/// inside the column and the window.
#[test]
fn each_category_count_is_apart_from_its_name_at_the_initial_width() {
    let h = catalog_at_initial_width();
    let win = library_window(&h).rect();
    let names: Vec<&str> = std::iter::once(ALL).chain(GROUPS.iter().flat_map(|(_, cats)| cats.iter().map(|c| label(*c)))).collect();
    let mut with_count = 0;
    for name in names {
        let Some(btn) = h.query_all_by_role_and_label(Role::Button, name).next() else { continue };
        let b = btn.rect();
        let count = (1..=400_usize)
            .flat_map(|n| h.query_all_by_label(&n.to_string()).map(|x| x.rect()).collect::<Vec<_>>())
            .find(|r| (r.center().y - b.center().y).abs() < b.height() / 2.0 && r.left() > b.center().x && r.right() < b.right() + 400.0 && r.left() < win.center().x);
        let Some(c) = count else { continue };
        with_count += 1;
        assert!(c.left() >= b.right() - 0.5, "the count {c:?} overlaps the name {name:?} {b:?}");
        assert!(win.contains_rect(c), "the count {c:?} of {name:?} stands inside the window {win:?}");
        assert!(b.left() < c.left(), "the count of {name:?} stands right of it");
    }
    assert!(with_count >= 5, "the column shows counts for its rows, found {with_count}");
}

/// A click on Add adds one tool; Undo removes it.
#[test]
fn a_click_on_add_adds_one_tool_and_undo_removes_it() {
    let mut h = catalog_at_initial_width();
    let before = h.state().state.tool_names().len();
    h.query_all_by_role_and_label(Role::Button, ADD).next().unwrap_or_else(|| panic!("Add")).click();
    h.run_steps(4);
    assert_eq!(h.state().state.tool_names().len(), before + 1, "one click on Add adds one tool");
    {
        let st = &mut h.state_mut().state;
        assert!(st.history.undo(&st.world), "the Add is undoable");
    }
    h.run_steps(3);
    assert_eq!(h.state().state.tool_names().len(), before, "Undo removes it");
}

/// Screenshot capture for the PR (run by hand with CAMCRAFT_7023_SHOT).
#[ignore = "screenshot capture for #7023, run by hand with CAMCRAFT_7023_SHOT set"]
#[test]
fn the_catalog_shot_is_written_for_the_pr() {
    let Some(out) = std::env::var_os("CAMCRAFT_7023_SHOT") else { return };
    let mut h = catalog_at_initial_width();
    h.render().expect("render the shell").save(out).expect("save the shot");
}
