//! #6137: the Recipes tab says which of the feed and the chip load an
//! rpm edit keeps. Hold feed (the default) keeps the stored feed; Hold
//! chip load keeps fz and moves the feed; the choice never changes by
//! itself. The pure examples (120, 60 mm/min, 0.015 mm/tooth) are pinned
//! in `recipes_held`.
//! #6889: an edit over the machine's stated spindle maximum is refused
//! by name and put back - the stated limits, not `Limits::default()`.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests over the AccessKit tree; no
//! HSMWorks material involved.

use super::super::tool_library_editor::{H, click_window_button, draft, library_window};
use super::super::*;
use super::{brass, open};
use egui::accesskit::Role;

/// Drag a spindle rpm field 40 px right; the Brass row's is the one
/// whose drag changes the Brass row. Returns the Brass row after it.
fn drag_rpm(h: &mut H) -> camcraft_app::tool_cutting_rows::CuttingRow {
    let before = brass(h);
    let n = library_window(h).get_all_by_role_and_label(Role::SpinButton, "Spindle rpm").count();
    for i in 0..n {
        let at = library_window(h).get_all_by_role_and_label(Role::SpinButton, "Spindle rpm").nth(i).map(|n| n.rect().center());
        let Some(at) = at else { continue };
        h.drag_at(at);
        h.run_steps(1);
        h.hover_at(at + egui::Vec2::new(40.0, 0.0));
        h.run_steps(1);
        h.drop_at(at + egui::Vec2::new(40.0, 0.0));
        h.run_steps(3);
        if brass(h).rpm != before.rpm {
            break;
        }
    }
    brass(h)
}

fn has_text(h: &H, needle: &str) -> bool {
    library_window(h).query_all_by_label_contains(needle).next().is_some()
}

#[test]
fn an_rpm_edit_keeps_the_held_value_and_the_page_says_which() {
    let mut h = shell_harness();
    open(&mut h);
    assert!(has_text(&h, "keeps the feed"), "the rule reads before any edit");
    let row0 = brass(&mut h);
    let row1 = drag_rpm(&mut h);
    assert!(row1.rpm != row0.rpm, "the drag changes the rpm");
    assert_eq!(row1.feed, row0.feed, "Hold feed keeps the feed");
    assert!(has_text(&h, "held; chip load derived"), "the line names the held feed");

    library_window(&h).get_by_role_and_label(Role::Button, "Hold chip load").click();
    h.run_steps(2);
    let (r, z) = (row1.rpm, f64::from(draft(&mut h).flutes.unwrap_or(1)));
    let fz = row1.feed / (r * z);
    let row2 = drag_rpm(&mut h);
    assert!(row2.rpm != row1.rpm, "the second drag changes the rpm");
    assert!((row2.feed - fz * z * row2.rpm).abs() < 1e-6, "Hold chip load keeps fz: {} for fz {fz}", row2.feed);
    assert!(has_text(&h, "Chip load held; feed derived"), "the line names the held chip load");
}

/// Drag the base row's spindle rpm field 40 px right. The base row is the
/// lowest "Spindle rpm" field: it stands under the table and its buttons.
fn drag_base_rpm(h: &mut H) {
    let lowest = |h: &H| {
        library_window(h)
            .get_all_by_role_and_label(Role::SpinButton, "Spindle rpm")
            .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
            .map(|n| n.rect().center())
    };
    // The base row can stand below the visible part of the tab: scroll to it first.
    if let Some(n) = library_window(h)
        .get_all_by_role_and_label(Role::SpinButton, "Spindle rpm")
        .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
    {
        n.scroll_to_me();
    }
    h.run_steps(4);
    let Some(at) = lowest(h) else { panic!("the Recipes tab has a base Spindle rpm field") };
    h.drag_at(at);
    h.run_steps(1);
    h.hover_at(at + egui::Vec2::new(40.0, 0.0));
    h.run_steps(1);
    h.drop_at(at + egui::Vec2::new(40.0, 0.0));
    h.run_steps(3);
}

#[test]
fn a_base_row_rpm_edit_keeps_the_held_chip_load_and_says_so() {
    let mut h = shell_harness();
    open(&mut h);
    {
        let d = draft(&mut h);
        d.rpm = 8000.0;
        d.feed = 1200.0;
    }
    h.run_steps(2);
    click_window_button(&mut h, "Hold chip load");
    let z = f64::from(draft(&mut h).flutes.unwrap_or(1));
    let fz = 1200.0 / (8000.0 * z);
    drag_base_rpm(&mut h);
    let (rpm, feed) = (draft(&mut h).rpm, draft(&mut h).feed);
    assert!(rpm != 8000.0, "the drag changes the base rpm");
    assert!((feed - fz * z * rpm).abs() < 1e-6, "Hold chip load keeps fz on the base row: {feed} for fz {fz} at {rpm}");
    assert!(has_text(&h, "Chip load held; feed derived"), "the line names the held chip load");
}

#[test]
fn a_base_row_rpm_edit_that_cannot_keep_the_held_value_is_put_back() {
    let mut h = shell_harness();
    open(&mut h);
    {
        let d = draft(&mut h);
        d.rpm = 8000.0;
        d.feed = 1200.0;
        d.flutes = None;
    }
    h.run_steps(2);
    click_window_button(&mut h, "Hold chip load");
    drag_base_rpm(&mut h);
    assert_eq!((draft(&mut h).rpm, draft(&mut h).feed), (8000.0, 1200.0), "a refused edit is put back, nothing is swapped");
    assert!(has_text(&h, "Refused"), "the page says the edit was refused");
}

/// #6889: the hold judges the machine's stated limits, not empty ones.
/// The seeded document has no machine, so the default machine file
/// states the maximum; a drag over it is refused by name and put back.
#[test]
fn a_base_rpm_over_the_stated_machine_maximum_is_refused_and_put_back() {
    let mut h = shell_harness();
    open(&mut h);
    let (machine, _default) = camcraft_app::cutting_limits::judged_machine(&h.state().state.world, None);
    let hi = camcraft_app::cutting_limits::Limits::of(machine.as_ref())
        .max_rpm
        .expect("the default machine file states a spindle maximum");
    let under = hi - 1.0;
    {
        let d = draft(&mut h);
        d.rpm = under;
        d.feed = 1200.0;
        d.flutes = Some(3);
    }
    h.run_steps(2);
    click_window_button(&mut h, "Hold chip load");
    // The drag moves the field 4 px at 0.1 rpm per point: over the limit.
    drag_base_rpm(&mut h);
    assert_eq!(draft(&mut h).rpm, under, "the rpm over the stated maximum is put back");
    assert!(has_text(&h, "Refused") && has_text(&h, "over the limit"), "the refusal names the stated limit");
}

/// The hold is drawn for a rotating tool only; a lathe tool's base rpm edit is never held.
#[test]
fn a_lathe_tools_base_rpm_edit_is_not_held() {
    let mut h = shell_harness();
    open(&mut h);
    click_window_button(&mut h, "Hold chip load");
    {
        let d = draft(&mut h);
        d.kind = 6; // turning insert: the base row still has a Spindle rpm field
        d.rpm = 8000.0;
        d.feed = 1200.0;
        d.flutes = Some(3);
    }
    h.run_steps(3);
    drag_base_rpm(&mut h);
    let (rpm, feed) = (draft(&mut h).rpm, draft(&mut h).feed);
    assert!(rpm != 8000.0, "the drag changes the base rpm");
    assert_eq!(feed, 1200.0, "no hold applies to a lathe tool: the feed is not touched");
    assert!(!has_text(&h, "Chip load held") && !has_text(&h, "Refused"), "no hold line on a lathe tool");
}

/// A stored Unknown row (rpm 6000, feed 900) does not hide the line of the separate base fields
/// (rpm 8100, feed 1300: no table row has that pair, as the Brass row has 8000 and 1200).
fn base_edit_with_unknown_row(flutes: Option<u32>) -> (f64, f64, bool, bool) {
    let mut h = shell_harness();
    open(&mut h);
    {
        let d = draft(&mut h);
        d.rpm = 8100.0;
        d.feed = 1300.0;
        d.flutes = flutes;
        d.cutting.push(camcraft_app::tool_cutting_rows::CuttingRow::plain(None, 6000.0, 900.0));
    }
    h.run_steps(2);
    click_window_button(&mut h, "Hold chip load");
    drag_base_rpm(&mut h);
    let (rpm, feed) = (draft(&mut h).rpm, draft(&mut h).feed);
    (rpm, feed, has_text(&h, "Refused"), has_text(&h, "Chip load held; feed derived"))
}

#[test]
fn a_stored_unknown_row_does_not_hide_the_refusal_of_the_base_rpm() {
    let (rpm, feed, refused, held) = base_edit_with_unknown_row(None);
    assert_eq!((rpm, feed), (8100.0, 1300.0), "no flute count: the edit is put back");
    assert!(refused && !held, "the refusal shows on the page while a stored Unknown row stands");
}

#[test]
fn a_stored_unknown_row_does_not_hide_the_line_of_an_accepted_base_rpm_edit() {
    let (rpm, feed, refused, held) = base_edit_with_unknown_row(Some(3));
    assert!(rpm != 8100.0, "the drag changes the base rpm");
    assert!((feed - 1300.0 / 8100.0 * rpm).abs() < 1e-6, "Hold chip load keeps fz: {feed} at {rpm}");
    assert!(held && !refused, "the held line shows while a stored Unknown row stands");
}
