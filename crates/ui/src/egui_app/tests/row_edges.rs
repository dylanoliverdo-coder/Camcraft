//! The rows of a card are tidy: each field and value starts at one left edge, and no text is cut off.
//! `faults` reads a drawn page and names each row that is not. A label that is wider than the column of
//! `layout::card` moves its own field, so a longer label shows here.
//! Structural only: no golden PNG. Provenance: our own shell harness tests over our own layout rules.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use serde_json::json;

use super::super::feeds_another_kind::mcp;
use super::super::new_operation_feeds::document;
use super::super::*;
use crate::egui_app::layout;
use crate::state::State;

/// The text that a node shows.
fn text(n: &Node<'_>) -> String {
    let n = n.accesskit_node();
    n.value().or_else(|| n.label()).unwrap_or_default()
}

/// The rows of a drawn page that are not tidy, in words. A row is a text in the leftmost column with
/// something at its right; the edge is the one that the most rows have.
fn faults<S>(h: &Harness<'_, S>) -> Vec<String> {
    let font = egui::FontId::proportional(solidcraft_theme::Tokens::get().font_label);
    let wide = |words: &str| h.ctx.fonts_mut(|f| f.layout_no_wrap(words.to_owned(), font.clone(), egui::Color32::WHITE).size().x);
    // Other nodes (a line of a text) have no place of their own.
    let drawn = |n: &Node<'_>| matches!(n.accesskit_node().role(), Role::Label | Role::SpinButton | Role::TextInput | Role::ComboBox | Role::Button | Role::CheckBox);
    let shown: Vec<(Role, String, egui::Rect)> = h.root().children_recursive().filter(drawn).map(|n| (n.accesskit_node().role(), text(&n), n.rect())).filter(|(_, t, r)| !t.is_empty() && r.is_positive()).collect();
    let labels = || shown.iter().filter(|(role, ..)| *role == Role::Label);
    let first = labels().map(|(.., r)| r.left()).fold(f32::INFINITY, f32::min);
    let mut out = Vec::new();
    let mut rows: Vec<(&str, f32)> = Vec::new();
    for (_, name, label) in labels().filter(|(.., r)| (r.left() - first).abs() < 1.0) {
        let beside = shown.iter().filter(|(.., r)| r.left() > label.right() && r.y_range().contains(label.center().y));
        let Some((role, words, control)) = beside.min_by(|a, b| a.2.left().total_cmp(&b.2.left())) else { continue };
        rows.push((name, control.left()));
        if wide(name) > label.width() + 1.0 {
            out.push(format!("the label {name:?} is cut off"));
        }
        if matches!(role, Role::SpinButton | Role::TextInput) && wide(words) > control.width() {
            out.push(format!("{name}: {words:?} is cut off in its field"));
        }
    }
    // A box with its own words has no label, and stands in the column of the fields.
    let boxes = shown.iter().filter(|(role, _, r)| *role == Role::CheckBox && r.left() > first + 1.0);
    rows.extend(boxes.map(|(_, name, r)| (name.as_str(), r.left())));
    let on = |x: f32| rows.iter().filter(|(_, y)| (x - y).abs() < 0.6).count();
    let edge = rows.iter().map(|(_, x)| *x).max_by_key(|x| on(*x)).unwrap_or_default();
    out.extend(rows.iter().filter(|(_, x)| (x - edge).abs() >= 0.6).map(|(name, x)| format!("{name}: starts at {x:.1}, the other rows at {edge:.1}")));
    out
}

/// Draw a card with the faces of the window: a label is as wide as there. The first pass only binds them.
fn card(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    let bound = egui::Id::unique("row_edges.bound");
    if ui.data(|d| d.get_temp::<bool>(bound)).is_none() {
        theme::apply(ui.ctx());
        ui.data_mut(|d| d.insert_temp(bound, true));
        ui.ctx().request_repaint();
        return;
    }
    layout::card(ui, draw);
}

/// "Cutting data" of a pocket, in a card `width` wide.
fn cutting_data(width: f32, inch: bool, own: Option<f64>, as_vc: bool) -> Harness<'static, State> {
    let mut st = document();
    if inch {
        mcp(&mut st, "set_units", json!({ "unit": "inch" }));
    }
    st.pending.push_back(CommandKind::Select(Some("P".into())));
    st.ui_target = UiTarget::Operation("P".into());
    st.drain_actions();
    st.sync_ops_ui();
    st.op_ui.spindle_rpm = own;
    st.spindle_as_vc = as_vc;
    let mut h = Harness::builder().with_size(egui::Vec2::new(width, 1200.0)).build_ui_state(
        |ui, st: &mut State| {
            layout::field_find::on_page(ui.ctx(), "P");
            card(ui, |ui| crate::egui_app::feeds_page::cutting_group(ui, st, "P"));
        },
        st,
    );
    h.run_steps(4);
    h
}

#[test]
fn the_rows_of_the_cutting_data_are_tidy() {
    for inch in [false, true] {
        for own in [None, Some(4800.0)] {
            for as_vc in [false, true] {
                // The panel at 1366 x 768, a wide one, and the least that keeps the label column.
                for width in [274.0, 460.0, 226.0] {
                    let h = cutting_data(width, inch, own, as_vc);
                    let at = format!("inch {inch}, own speed {own:?}, surface speed {as_vc}, {width} wide");
                    let field = |name: &str| h.get_by_role_and_label(Role::SpinButton, name).rect();
                    for name in ["Spindle speed", "Operation spindle speed", "Feed per tooth (fz)", "Plunge fz"] {
                        assert!((field(name).left() - field("Plunge fz").left()).abs() < 0.6 && field(name).right() <= width, "{name}: {:?}, {at}", field(name));
                    }
                    let found = faults(&h);
                    assert!(found.is_empty(), "{at}: {found:#?}");
                    assert_eq!(h.query_all_by_role_and_label(Role::Button, "Clear").count(), usize::from(own.is_some()), "{at}");
                }
            }
        }
    }
}

/// Each label of the group says on a hover what the value is.
#[test]
fn each_label_of_the_cutting_data_explains_itself() {
    let mut h = cutting_data(274.0, false, None, false);
    for (label, words) in [
        ("Tool material", "What the cutting edge is made of"),
        ("Flutes", "number of cutting edges"),
        ("Spindle speed", "A change is for the tool"),
        ("Operation speed", "does not change the tool"),
        ("Surface speed", "How fast the cutting edge moves"),
        ("Feed per tooth", "How much material one cutting edge takes"),
        ("Plunge fz", "a move down into the material"),
        ("Suggested", "Start values from the chip table"),
        ("Suggested speed", "The speed that this operation runs now"),
        ("Suggested feed", "The feed that this operation runs now"),
    ] {
        h.get_by_role_and_label(Role::Label, label).hover();
        h.run_steps(60);
        assert!(h.query_by_label_contains(words).is_some(), "{label} has no help");
        h.event(egui::Event::PointerGone);
        h.run_steps(3);
    }
}

/// A label that is too long for the column, and a text that is too long for its field, are named.
#[test]
fn a_row_that_is_not_tidy_is_named() {
    let rows = |labels: [&'static str; 3]| {
        let mut h = Harness::builder().with_size(egui::Vec2::new(274.0, 300.0)).build_ui(move |ui| {
            card(ui, |ui| labels.iter().for_each(|l| { layout::prop_row(ui, l, |ui| layout::list_row(ui, "7")); }));
        });
            h.run_steps(3);
        faults(&h)
    };
    assert_eq!(rows(["Feed", "Flutes", "Plunge fz"]), Vec::<String>::new());
    let found = rows(["Feed", "Flutes", "A label that is too long"]);
    assert!(found.len() == 1 && found[0].starts_with("A label that is too long: starts at"), "{found:?}");
}

/// The two buttons of the suggestion stand side by side.
#[test]
fn the_two_buttons_share_a_line() {
    let h = cutting_data(274.0, false, None, false);
    let button = |name: &str| h.get_by_role_and_label(Role::Button, name).rect();
    let (one, two) = (button("Use suggestion"), button("Save in the tool"));
    assert!((one.top() - two.top()).abs() < 0.6 && one.right() < two.left() && two.right() <= 274.0, "{one:?} {two:?}");
}

/// The surface speed that the field shows is rounded: typed again, it leaves an own speed as it is.
#[test]
fn a_shown_surface_speed_typed_again_keeps_the_own_speed() {
    let mut h = cutting_data(274.0, false, Some(4800.0), true);
    let shown = h.get_by_role_and_label(Role::SpinButton, "Operation spindle speed").accesskit_node().value().unwrap_or_default();
    let number = shown.split(' ').next().unwrap_or_default().to_owned();
    let mut give = |number: &str| {
        let f = h.get_by_role_and_label(Role::SpinButton, "Operation spindle speed");
        f.focus();
        f.type_text(number);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        h.state().op_ui.spindle_rpm
    };
    assert_eq!(give(&number), Some(4800.0), "{shown}");
    assert!(give("100").is_some_and(|rpm| (rpm - 4800.0).abs() > 1.0));
}

/// "Show field" knows the row of the operation's speed by its long name.
#[test]
fn show_field_finds_the_row_with_the_short_label() {
    let mut h = cutting_data(274.0, false, None, false);
    let before = layout::field_find::hits();
    layout::field_find::request_row(&h.ctx, "Operation spindle speed", "P");
    h.run_steps(3);
    assert_eq!(layout::field_find::hits(), before + 1);
}

/// The rows of the Stock group, with each state of the material.
#[test]
fn the_rows_of_the_stock_are_tidy() {
    use camcraft_app::tools::WorkMaterial;
    for (of_stock, of_document) in [(None, None), (None, Some(WorkMaterial::Acrylic)), (Some(WorkMaterial::MildSteel), None)] {
        for width in [274.0, 460.0, 226.0] {
            let mut st = document();
            for c in [CommandKind::SetStockMaterial(of_stock), CommandKind::SetWorkMaterial(of_document)] {
                st.pending.push_back(c);
            }
            st.drain_actions();
            let mut h = Harness::builder().with_size(egui::Vec2::new(width, 1200.0)).build_ui_state(
                |ui, st: &mut State| card(ui, |ui| crate::egui_app::stock_page::stock_body(ui, st)),
                st,
            );
                    h.run_steps(4);
            let at = format!("{of_stock:?}, {of_document:?}, {width} wide");
            let found = faults(&h);
            assert!(found.is_empty(), "{at}: {found:#?}");
            let field = h.get_by_role_and_label(Role::ComboBox, "Workpiece material").rect();
            assert!(field.right() <= width, "{at}: {field:?}");
            // The long name of a document material is cut, and the hover has all of it.
            if of_document.is_some() {
                let all = |h: &Harness<'_, State>| h.query_all_by(|n| n.role() == Role::Label && (n.label().as_deref() == Some("Acrylic (PMMA) (document)") || n.value().as_deref() == Some("Acrylic (PMMA) (document)"))).count();
                let before = all(&h);
                h.get_by_role_and_label(Role::ComboBox, "Workpiece material").hover();
                h.run_steps(60);
                assert_eq!(all(&h) > before, width < 460.0, "{at}");
            }
            if width == 274.0 {
                h.get_by_role_and_label(Role::Label, "Material").hover();
                h.run_steps(60);
                assert!(h.query_by_label_contains("What the workpiece of this setup is made of").is_some(), "{at}");
            }
        }
    }
}

/// "Override finish feed" stands with its words in the column of the fields.
#[test]
fn the_finish_feed_of_a_contour_is_tidy() {
    use camcraft_app::units::Unit;
    for given in [None, Some(600.0)] {
        for width in [274.0, 460.0] {
            let mut h = Harness::builder().with_size(egui::Vec2::new(width, 300.0)).build_ui_state(
                |ui, finish: &mut Option<f64>| {
                    card(ui, |ui| {
                        layout::prop_row(ui, "Feed", |ui| crate::egui_app::fields::num_feed(ui, Unit::Millimeters, &mut 1200.0));
                        crate::egui_app::contour_finish_rows::feed_rows(ui, Unit::Millimeters, 1200.0, finish);
                    });
                },
                given,
            );
                    h.run_steps(4);
            let (found, seen) = (faults(&h), h.query_all_by_role_and_label(Role::CheckBox, "Override finish feed").count());
            assert!(found.is_empty() && seen == 1, "{given:?}, {width} wide: {found:#?}");
        }
    }
}
