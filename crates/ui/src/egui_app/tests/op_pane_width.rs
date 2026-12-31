//! #5962 slice 8: the operation page keeps to the width of its pane. On
//! every operation page tab, at 1280x720 and 1366x768, each verb of the
//! action bar and each input lies inside the Properties pane: a row wider
//! than the pane must wrap or shrink, never widen the content rect (which
//! cut off "Delete operation" at the right edge and ran fields past the pane).
//! Gate map: covers ui::egui_app::op_page::actions, ui::egui_app::layout.
//! Provenance: our own layout law over the AccessKit tree.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

const VERBS: [&str; 6] = ["Generate", "Apply", "Clear toolpath", "Close", "Delete operation", "Export Agie inspection setup"];

/// The dock clips its pane 2 pt past the pane rect, so a control that fills
/// the visible pane ends at most this far past the rect.
const CLIP_SLACK: f32 = 2.5;

fn is_input(role: Role) -> bool {
    matches!(role, Role::SpinButton | Role::TextInput | Role::MultilineTextInput | Role::ComboBox | Role::Slider)
}

fn rect_of(n: &egui_kittest::Node<'_>) -> Option<egui::Rect> {
    let b = n.accesskit_node().bounding_box()?;
    Some(egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))
}

/// The verbs and inputs of the Properties pane that lie past its right
/// edge (or left of its left edge), as "label: rect".
fn outside_pane(h: &Harness<'static, ShellUi>) -> (Vec<String>, usize) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let Some(room) = rect_of(&pane) else { return (vec!["the pane has no rect".to_owned()], 0) };
    let (mut bad, mut seen) = (Vec::new(), 0);
    for n in pane.children_recursive() {
        let node = n.accesskit_node();
        let label = node.label().unwrap_or_default();
        let verb = node.role() == Role::Button && VERBS.contains(&label.as_str());
        if !(verb || is_input(node.role())) {
            continue;
        }
        let Some(r) = rect_of(&n) else { continue };
        if r.width() <= 0.0 {
            continue;
        }
        seen += 1;
        if r.right() > room.right() + CLIP_SLACK || r.left() < room.left() - CLIP_SLACK {
            bad.push(format!("{:?} {label:?}: x {:.0}..{:.0} not inside x {:.0}..{:.0}", node.role(), r.left(), r.right(), room.left(), room.right()));
        }
    }
    (bad, seen)
}

fn harness_at(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.run();
    h
}

fn walk(size: Vec2) {
    let mut harness = harness_at(size);
    let secs = super::super::op_tabs::SECTIONS;
    let (mut bad, mut seen, mut tabs) = (Vec::<String>::new(), 0, 0);
    for (ki, k) in camcraft_app::operation::KindInfo::ALL.iter().enumerate() {
        let cur = harness.state().state.op_ui.params.clone();
        let retyped = crate::operations::retype(&cur, ki);
        let kind = retyped.kind();
        harness.state_mut().state.op_ui.params = retyped;
        if crate::op_groups::plan_b(kind) {
            for (sec, _) in super::super::op_page::names_of(kind) {
                harness.state_mut().state.op_groups.set_open(kind, sec, true);
            }
            harness.run_steps(3);
            let (b, s) = outside_pane(&harness);
            (seen, tabs) = (seen + s, tabs + 1);
            bad.extend(b.into_iter().map(|b| format!("{} / groups: {b}", k.label)));
            continue;
        }
        for (si, sname) in secs.iter().enumerate() {
            if !super::super::op_tabs::has_section(kind, si) {
                continue;
            }
            harness.state_mut().state.op_tab = si;
            harness.run_steps(3);
            let (b, s) = outside_pane(&harness);
            (seen, tabs) = (seen + s, tabs + 1);
            bad.extend(b.into_iter().map(|b| format!("{} / {sname}: {b}", k.label)));
        }
    }
    assert!(tabs > 50 && seen > 500, "the walk reached only {tabs} tabs and {seen} controls");
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} controls lie outside the pane at {size:?}:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn every_operation_page_tab_keeps_its_verbs_and_fields_in_the_pane_at_1280() {
    walk(Vec2::new(1280.0, 720.0));
}

#[test]
fn every_operation_page_tab_keeps_its_verbs_and_fields_in_the_pane_at_1366() {
    walk(Vec2::new(1366.0, 768.0));
}

#[test]
fn every_operation_page_tab_keeps_its_verbs_and_fields_in_the_narrowest_pane() {
    walk(Vec2::new(730.0, 720.0));
}

fn page_at(h: &mut Harness<'static, ShellUi>, label: &str, tab: &str) {
    let ki = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == label).expect("operation kind");
    let cur = h.state().state.op_ui.params.clone();
    h.state_mut().state.op_ui.params = crate::operations::retype(&cur, ki);
    h.state_mut().state.op_tab = super::super::op_tabs::SECTIONS.iter().position(|s| *s == tab).expect("tab");
    h.run_steps(4);
}

/// "Generate", the primary verb at the right edge, is enabled, lies inside
/// the pane (the rect that the page notes before it draws) and inside the
/// window, and "Close" beside it closes the page.
#[test]
fn the_footer_lies_in_the_pane_and_close_closes_the_page() {
    let mut h = harness_at(Vec2::new(1280.0, 720.0));
    page_at(&mut h, "Parting", "Passes");
    let pane = rect_of(&h.get_by_role_and_label(Role::Pane, "Properties")).expect("pane rect");
    let generate = h.get_by_role_and_label(Role::Button, "Generate");
    assert!(!generate.accesskit_node().is_disabled(), "Generate is enabled");
    let r = rect_of(&generate).expect("Generate rect");
    assert!(r.right() <= pane.right() + CLIP_SLACK && r.right() <= 1280.0 && r.left() >= pane.left(), "{r:?} not inside {pane:?}");
    let close = h.query_all_by_role_and_label(Role::Button, "Close").find(|n| rect_of(n).is_some_and(|r| pane.contains_rect(r))).expect("Close of the page");
    close.click();
    h.run_steps(4);
    assert!(!matches!(h.state().state.pane_target(), UiTarget::Operation(_)), "the click closed the page");
}

struct Wide {
    wide: bool,
    v: f64,
    w: f64,
}

/// A host at `rect` with its own clip, a row and, when `wide`, a block that
/// is wider than the host and widens its content.
fn host(ui: &mut egui::Ui, rect: egui::Rect, wide: bool, label: &str, v: &mut f64) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        // The block is always there (it takes a widget id); only its width changes.
        ui.allocate_space(Vec2::new(if wide { rect.width() + 200.0 } else { 10.0 }, 10.0));
        super::super::layout::prop_row(ui, label, |ui| super::super::fields::num(ui, camcraft_app::units::Unit::Millimeters, v));
    });
}

/// The row keeps its focus when the page is widened and narrows again: the
/// row draws in the same child ui on both sides of the pane edge.
#[test]
fn a_focused_field_keeps_its_focus_when_the_page_crosses_the_pane_edge() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::new(300.0, 300.0));
    let mut h = Harness::builder().with_size(Vec2::new(700.0, 400.0)).build_ui_state(
        move |ui, f: &mut Wide| host(ui, rect, f.wide, "Stepdown", &mut f.v),
        Wide { wide: false, v: 1.0, w: 0.0 },
    );
    h.run();
    h.get_by_label("Stepdown").click();
    h.run_steps(2);
    let id = h.ctx.memory(|m| m.focused());
    assert!(id.is_some(), "the click focused the field");
    for wide in [true, false, true] {
        h.state_mut().wide = wide;
        h.run_steps(1);
        assert_eq!(h.ctx.memory(|m| m.focused()), id, "first frame, wide = {wide}");
        h.run_steps(3);
        assert_eq!(h.ctx.memory(|m| m.focused()), id, "settled, wide = {wide}");
    }
    assert!(h.state().w == 0.0);
}

/// A host to the right of a narrow, widened one (a dialog beside a docked
/// pane) keeps its own width: no edge of the first host cuts its rows.
#[test]
fn a_host_beside_a_widened_pane_keeps_its_own_width() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(200.0, 150.0));
    let dialog = egui::Rect::from_min_size(egui::pos2(400.0, 0.0), Vec2::new(500.0, 150.0));
    let mut h = Harness::builder().with_size(Vec2::new(920.0, 200.0)).build_ui_state(
        move |ui, f: &mut Wide| {
            host(ui, pane, true, "Pane field", &mut f.v);
            host(ui, dialog, false, "Dialog field", &mut f.w);
        },
        Wide { wide: true, v: 1.0, w: 2.0 },
    );
    h.run_steps(3);
    let r = rect_of(&h.get_by_label("Dialog field")).expect("dialog field");
    assert!(r.right() > 800.0 && r.right() <= 900.5, "the dialog field fills its own host: {r:?}");
    let p = rect_of(&h.get_by_label("Pane field")).expect("pane field");
    assert!(p.right() <= 200.5, "the pane field stays in the pane: {p:?}");
}

/// A dropdown name that the column cuts shows in full on hover.
#[test]
fn a_dropdown_name_that_the_column_cuts_shows_in_full_on_hover() {
    const LONG: &str = "A very long option name that no narrow column shows";
    let mut h = Harness::builder().with_size(Vec2::new(300.0, 120.0)).build_ui_state(
        |ui, i: &mut usize| {
            ui.allocate_ui(Vec2::new(110.0, 30.0), |ui| {
                super::super::layout::kit_dropdown(ui, "cut_name", i, &["Short", LONG], 96.0);
            });
        },
        1usize,
    );
    h.run_steps(2);
    let shown = |h: &Harness<'_, usize>| h.query_all_by(|n| n.value().as_deref() == Some(LONG)).count();
    let before = shown(&h);
    h.get_by_role(Role::ComboBox).hover();
    h.run_steps(4);
    assert!(shown(&h) > before, "the hover shows the full name ({before} before)");
}

/// A row of several controls (the Heights row) takes its label width from
/// the visible pane, not from the widened page: its controls keep their room.
#[test]
fn a_wide_controls_row_keeps_its_controls_in_a_widened_page() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::new(300.0, 200.0));
    let mut h = Harness::builder().with_size(Vec2::new(700.0, 300.0)).build_ui_state(
        move |ui, v: &mut f64| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(rect);
                ui.allocate_space(Vec2::new(rect.width() + 200.0, 10.0));
                super::super::layout::prop_row_wide(ui, "Reference", 150.0, |ui| super::super::fields::num(ui, camcraft_app::units::Unit::Millimeters, v));
            });
        },
        1.0,
    );
    h.run_steps(3);
    let r = rect_of(&h.get_by_label("Reference")).expect("field");
    assert!(r.right() <= rect.right() + 0.5 && r.width() >= 60.0, "{r:?} keeps its room in {rect:?}");
}
