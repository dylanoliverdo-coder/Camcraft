//! #1119: the census of unnamed widgets. Each named layout test
//! (`layout_page_*`, `layout_window_*`) calls `census` on the page or
//! window that it opened. The census fails the test when an input, a
//! button, a check box or a radio button has no accessible name: the
//! row's label (`labelled_by`) or a name of its own. egui_kittest 0.37
//! fails a test on such a widget (#658). The splitters of the dock and
//! of egui are not ours to name, so they are only listed: when
//! `CAMCRAFT_NAME_CENSUS` names a file, the census appends one line for
//! each unnamed widget (splitters too) to that file.
//! Run: `CAMCRAFT_NAME_CENSUS=/tmp/census.tsv cargo test -p camcraft-ui
//! --lib layout_`.
//! Provenance: our own accessibility law over the AccessKit tree.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use std::io::Write as _;

/// The roles that a screen reader must be able to name.
fn needs_name(role: Role) -> bool {
    matches!(
        role,
        Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::ComboBox
            | Role::Slider
            | Role::CheckBox
            | Role::RadioButton
            | Role::Button
            | Role::Splitter
    )
}

/// The unnamed widgets of the harness, as `role \t nearest text on the
/// left \t value`. The nearest text is the row that the widget sits on,
/// so that a reader of the census can find it.
pub(super) fn unnamed<S>(h: &Harness<'static, S>) -> Vec<String> {
    let texts: Vec<(egui::Rect, String)> = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label)
        .filter_map(|n| {
            let node = n.accesskit_node();
            let b = node.bounding_box()?;
            let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            node.value().map(|v| (r, v.to_string()))
        })
        .collect();
    let mut out = Vec::new();
    for n in h.root().children_recursive() {
        let node = n.accesskit_node();
        if !needs_name(node.role()) {
            continue;
        }
        let named = node.labelled_by().next().is_some() || node.label().is_some_and(|l| !l.trim().is_empty());
        if named {
            continue;
        }
        let row = node
            .bounding_box()
            .and_then(|b| {
                let (y, left) = ((b.y0 + b.y1) as f32 / 2.0, b.x0 as f32);
                texts
                    .iter()
                    .filter(|(r, _)| (r.center().y - y).abs() < 9.0 && r.right() <= left + 1.0)
                    .min_by(|a, b| (left - a.0.right()).total_cmp(&(left - b.0.right())))
                    .map(|(_, t)| t.clone())
            })
            .unwrap_or_default();
        let value = node.value().map(|v| v.to_string()).unwrap_or_default();
        out.push(format!("{:?}\t{row}\t{value}", node.role()));
    }
    out
}

/// Fail on an unnamed widget of `who` that is ours (not a splitter), and
/// append all its unnamed widgets to the census file, if one is set.
pub(super) fn census<S>(h: &Harness<'static, S>, who: &str) {
    let all = unnamed(h);
    if let Ok(path) = std::env::var("CAMCRAFT_NAME_CENSUS") {
        let lines: String = all.iter().map(|l| format!("{who}\t{l}\n")).collect();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(lines.as_bytes());
        }
    }
    let ours: Vec<&String> = all.iter().filter(|l| !l.starts_with("Splitter\t")).collect();
    assert!(ours.is_empty(), "{who}: widgets without an accessible name (role, row, value): {ours:#?}");
}

/// The census guard fails on an unnamed field: a bare `DragValue` beside
/// a label, with no `labelled_by`, is caught; the same field drawn by
/// `grid_row` is named by its label.
#[test]
fn census_catches_a_field_without_a_name() {
    let mut a = 1.0_f64;
    // The harness has its own unnamed-widget check (test_harness.rs), which
    // panics on this deliberately unnamed field before the census counts it.
    let h = Harness::builder().with_accessibility_check(false).build_ui(move |ui| {
        ui.horizontal(|ui| {
            ui.label("Bare");
            ui.add(egui::DragValue::new(&mut a));
        });
    });
    let found = unnamed(&h);
    assert_eq!(found.len(), 1, "one unnamed spin: {found:?}");
    assert!(found[0].starts_with("SpinButton\tBare"), "the row label locates it: {found:?}");
    let mut b = 1.0_f64;
    let h = Harness::new_ui(move |ui| {
        crate::egui_app::layout::prop_grid(ui, "census_pin", |ui| {
            crate::egui_app::layout::grid_row(ui, "Named", |ui| crate::egui_app::fields::num_plain(ui, &mut b));
        });
    });
    assert!(unnamed(&h).is_empty(), "grid_row names its field: {:?}", unnamed(&h));
}
