//! #5960: the kit rows (`kit_rows`): heads, names, picks, folds, keys
//! and the keyboard path.
//! Provenance: our own structural tests; no HSMWorks material involved.

use super::*;
use crate::egui_app::test_harness::Harness;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

const HEADS: [&str; 3] = ["Name", "Kind", "Used by"];

fn row(id: &str, name: &str) -> Row {
    Row { id: id.to_owned(), cells: vec![name.to_owned(), "Holder".to_owned(), "-".to_owned()] }
}

fn sections() -> Vec<Section> {
    vec![
        Section { key: "a".to_owned(), label: "BT40".to_owned(), rows: vec![row("id:1", "First"), row("id:2", "Second")] },
        Section { key: "b".to_owned(), label: "HSK63A".to_owned(), rows: (3..12).map(|i| row(&format!("id:{i}"), &format!("Row {i}"))).collect() },
    ]
}

/// The picked id of the last frame, the selected id, and whether the
/// kit's weight faces are installed (they bind on the next frame).
#[derive(Default)]
struct Probe {
    picked: Option<String>,
    selected: Option<String>,
    faces: bool,
}

/// The kit row named `name`: the widest button of that name (a name
/// cell is clickable too, and is named by the name alone).
fn row_of<'a>(h: &'a Harness<'static, Probe>, name: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by(move |n| n.role() == Role::Button && n.label().as_deref() == Some(name))
        .max_by(|a, b| a.rect().width().total_cmp(&b.rect().width()))
        .unwrap_or_else(|| panic!("a kit row is named {name:?}"))
}

fn harness(height: f32, sections: Vec<Section>) -> Harness<'static, Probe> {
    Harness::builder().with_size(egui::vec2(520.0, height)).build_ui_state(
        move |ui, p: &mut Probe| {
            if !std::mem::replace(&mut p.faces, true) {
                solidcraft_ui_kit::type_face::install_weight_families(ui.ctx());
                ui.ctx().request_repaint();
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                let spec = Spec { id: "t", heads: &HEADS, selected: p.selected.as_deref(), hint: "open this row", empty: "No rows." };
                if let Some(id) = rows(ui, &spec, &sections) {
                    p.picked = Some(id);
                }
            });
        },
        Probe::default(),
    )
}

/// Each head shows once; each row is one kit row button named by the
/// record's name; the selected id draws as the selected row.
#[test]
fn the_heads_show_and_each_row_is_a_button_named_by_its_record() {
    let mut h = harness(600.0, sections());
    h.state_mut().selected = Some("id:2".to_owned());
    h.run();
    for head in HEADS {
        assert!(h.query_by_label(head).is_some(), "the head {head:?} shows");
    }
    assert_eq!(row_of(&h, "Second").accesskit_node().is_selected(), Some(true), "the selected id is the selected row");
    assert_ne!(row_of(&h, "First").accesskit_node().is_selected(), Some(true), "another row is not selected");
}

/// A click on a row gives its id to the caller; so does Enter on the
/// focused row.
#[test]
fn a_click_or_enter_on_a_row_picks_its_id() {
    let mut h = harness(600.0, sections());
    h.run();
    row_of(&h, "Second").click();
    h.run();
    assert_eq!(h.state().picked.as_deref(), Some("id:2"), "a click picks the row");
    h.state_mut().picked = None;
    row_of(&h, "First").focus();
    h.run_steps(2);
    h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(h.state().picked.as_deref(), Some("id:1"), "Enter on the focused row picks it");
}

/// Space on the focused row picks it, as Enter does.
#[test]
fn space_on_a_focused_row_picks_it() {
    let mut h = harness(600.0, sections());
    h.run();
    row_of(&h, "Second").focus();
    h.run_steps(2);
    h.event(egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(h.state().picked.as_deref(), Some("id:2"), "Space on the focused row picks it");
}

/// A section heading folds its rows and opens them again; the fold is
/// view state and picks nothing.
#[test]
fn a_section_heading_folds_and_opens_its_rows() {
    let mut h = harness(600.0, sections());
    h.run();
    assert!(h.query_all_by_label("First").next().is_some(), "the rows show");
    h.get_by_role_and_label(Role::DisclosureTriangle, "BT40").click();
    h.run();
    assert!(h.query_all_by_label("First").next().is_none(), "the folded section hides its rows");
    assert!(h.query_all_by_label("Row 3").next().is_some(), "the other section keeps its rows");
    assert_eq!(h.state().picked, None, "a fold picks no row");
    h.get_by_role_and_label(Role::DisclosureTriangle, "BT40").click();
    h.run();
    assert!(h.query_all_by_label("First").next().is_some(), "the section opens again");
}

/// Two shown records with one name get "name (id)" row names, so their
/// rows do not share an egui id; a unique name stays as it is.
#[test]
fn rows_that_share_a_name_are_told_apart_by_their_id() {
    let mut h = harness(400.0, vec![Section::plain(vec![row("id:a", "Same"), row("id:b", "Same"), row("id:c", "Other")])]);
    h.run();
    assert!(h.query_by_label("Same (id:a)").is_some() && h.query_by_label("Same (id:b)").is_some(), "both rows have their own name");
    let _ = row_of(&h, "Other");
}

/// With no row, the table says its empty text.
#[test]
fn an_empty_table_says_its_empty_text() {
    let mut h = harness(300.0, vec![Section::plain(Vec::new())]);
    h.run();
    assert!(h.query_by_label_contains("No rows.").is_some(), "the empty text shows");
}

/// A row that takes the keyboard below the fold of a short pane scrolls
/// into view.
#[test]
fn a_focused_row_below_the_fold_is_scrolled_into_view() {
    let mut h = harness(140.0, sections());
    h.run();
    let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(520.0, 140.0));
    let last = || "Row 11";
    assert!(!view.contains(row_of(&h, last()).rect().center()), "the last row starts below the fold");
    row_of(&h, last()).focus();
    h.run_steps(10);
    assert!(view.contains(row_of(&h, last()).rect().center()), "the focused row scrolled into view");
}
