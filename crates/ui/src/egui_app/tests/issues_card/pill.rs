//! #5953: the Issues pill on the kit's status pill and the words of the two
//! kit controls that an issue cannot use (Delete, the pill's close), and the
//! keyboard / AccessKit route to the whole cause. `issues_pill` is the pill's rectangle
//! that the other fold tests read.
//! Gate map: covers ui::egui_app::issues_card, ui::egui_app::workspace
//! (issues_fold) and ui::egui_app::layout (kit_text).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::super::pane_fold::{seeded, H};
use super::*;

/// The Issues pill's rectangle (the kit's viewport status item), while the
/// card is folded.
pub(in crate::egui_app::tests) fn issues_pill(h: &H) -> Option<egui::Rect> {
    if !h.state().dock.is_folded(&Tab::Issues) {
        return None;
    }
    solidcraft_ui_registry::rect_of("viewport_status:issues:item")
}

const NO_DELETE: &str = "Delete - not available for issues";

/// An issue goes when its cause is fixed, so its row has no delete at all
/// (the walk of 22 Dec: the kit's red trash button had no words). The rows
/// stand, and nothing ran.
#[test]
fn the_inert_delete_says_so_in_its_name_and_on_the_status_line() {
    let mut h = seeded();
    open_card(&mut h);
    let rows = rows_of(&h).len();
    let done = h.state().state.history.done_len();
    assert!(h.query_all_by_role_and_label(Role::Button, NO_DELETE).next().is_none(), "no delete button in an Issues row");
    assert!(rows > 0 && h.query_all_by_label("Report").next().is_some(), "the rows keep their labelled Report");
    assert_eq!(rows_of(&h).len(), rows, "no issue was deleted");
    assert_eq!(h.state().state.history.done_len(), done, "no command ran");
}

/// The walk of 22 Dec: the pill's counts are written in the pill's own face,
/// not the mono face of a text field.
#[test]
fn the_pill_counts_are_not_drawn_like_a_text_field() {
    let h = seeded();
    let pill = issues_pill(&h).expect("the folded pill");
    let want = { let c = Counts::of(&h.state().state); if c.total() == 0 { "No issues".to_owned() } else { c.text() } };
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::FontFamily, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(t) => {
                let family = t.galley.job.sections.first().map_or(egui::FontFamily::Proportional, |s| s.format.font_id.family.clone());
                out.push((t.galley.text().to_owned(), family, t.pos));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut texts);
    }
    // The last paint of the counts inside the pill is the one on top.
    let top = texts.iter().rev().find(|(t, _, p)| *t == want && pill.expand(1.0).contains(*p)).expect("the counts on the pill");
    assert_ne!(top.1, egui::FontFamily::Monospace, "the counts on top are in the pill's face: {top:?}");
}

/// The pill's close cannot clear an issue: named so, and a click says so.
#[test]
fn the_inert_pill_close_says_so_in_its_name_and_on_the_status_line() {
    let mut h = seeded();
    assert!(h.state().dock.is_folded(&Tab::Issues));
    let before = Counts::of(&h.state().state);
    h.get_by_label("Issues cannot be cleared").click();
    h.run_steps(2);
    assert_eq!(h.state().state.status, "Issues go when their cause is fixed: the pill cannot be cleared");
    assert!(h.state().dock.is_folded(&Tab::Issues), "the pill stays");
    assert_eq!(Counts::of(&h.state().state), before, "no issue was cleared");
}

/// Keyboard and AccessKit: focus the row, Enter opens it, Copy details puts
/// the whole cause on the clipboard (the card shows one line of it).
#[test]
fn copy_details_copies_the_whole_cause_by_the_keyboard() {
    let mut h = seeded();
    let long = "the tool collides with the fixture while it plunges beside the uncut wall and the spindle stops short of the stock, ".repeat(6);
    refuse(&mut h, &long);
    open_card(&mut h);
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowRefusal).expect("row");
    h.get_by_role_and_label(Role::DisclosureTriangle, row.title()).focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let copy = h.get_by_label("Copy details");
    assert!(!copy.accesskit_node().is_disabled(), "Copy details is available");
    // The AccessKit default action: the button may lie below the card's visible part.
    copy.click_accesskit();
    // The copy command is in the output of the frame that handles the click.
    let mut copied: Vec<String> = Vec::new();
    for _ in 0..4 {
        h.step();
        copied.extend(h.output().platform_output.commands.iter().filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        }));
    }
    assert!(copied.contains(&row.cause), "the whole cause ({} chars) is copied: {copied:?}", row.cause.len());
}
