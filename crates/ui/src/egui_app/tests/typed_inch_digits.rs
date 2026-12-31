//! #9287: an inch field shows a rounded number. A typed number that reads the
//! same is stored as typed, and stays through later leaves of the field.
//! Provenance: our own keyboard tests over the shipping pages.

use camcraft_app::operation::OpType;
use egui::{Key, Vec2};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::{LEAVES, Leave, click_in_and_out};
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_PASSES};
use crate::egui_app::test_harness::Harness;
use crate::egui_app::tests::{ShellUi, shell_harness};
use camcraft_app::operation::OpParams;
use crate::state::CommandKind;
use camcraft_app::units::Unit;

type Page = Harness<'static, ShellUi>;

#[derive(Clone, Copy)]
struct Number {
    kind: OpType,
    /// The catalog tool that the operation cuts with.
    tool: &'static str,
    tab: usize,
    label: &'static str,
    of: fn(&mut OpParams) -> &mut f64,
}

/// The Drill page calls its plunge feed "Feed".
const PLUNGE: Number = Number {
    kind: OpType::Drill,
    tool: "DR-0600",
    tab: SEC_FEEDS,
    label: "Feed",
    of: |p| match p {
        OpParams::Drill { plunge_feed, .. } => plunge_feed,
        other => panic!("Drill draft, got {other:?}"),
    },
};

const STEPOVER: Number = Number {
    kind: OpType::Face,
    tool: "EM-0400-2FL",
    tab: SEC_PASSES,
    label: "Stepover (Y spacing)",
    of: |p| match p {
        OpParams::Face { stepover, .. } => stepover,
        other => panic!("Face draft, got {other:?}"),
    },
};

/// The page of `n` in an inch document, its draft storing `stored` mm.
fn page(n: Number, stored: f64) -> Page {
    let mut h = shell_harness();
    h.set_size(Vec2::new(1280.0, 1600.0));
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(name, _)| *name == n.tool).expect("catalog tool");
    if camcraft_app::model::find_by_name(&s.world, name).is_none() {
        s.history.execute(&s.world, camcraft_app::commands::AddTool::new(&s.world, name, tool).expect("tool"));
    }
    crate::actions::add_operation_with(s, n.kind.ordinal(), name);
    s.drain_actions();
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    assert_eq!(s.op_ui.params.kind(), n.kind, "{}", s.status);
    *(n.of)(&mut s.op_ui.params) = stored;
    s.op_groups.show_only(n.kind, n.tab);
    s.op_tab = n.tab;
    h.run_steps(3);
    h
}

fn stored(h: &Page, n: Number) -> f64 {
    *(n.of)(&mut h.state().state.op_ui.params.clone())
}

fn typed(h: &mut Page, n: Number, text: &str) {
    let field = |h: &Page, f: &dyn Fn(&egui_kittest::Node<'_>)| f(&h.get_by_role_and_label(Role::SpinButton, n.label));
    field(h, &|n| n.scroll_to_me());
    h.run_steps(3);
    field(h, &|n| n.focus());
    h.run();
    field(h, &|n| n.type_text(text));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// Type `text` over `from`: `want` is stored, and stays through each leave of
/// the field and through `shown` typed again.
fn finer_is_stored(n: Number, from: f64, text: &str, want: f64, shown: &str) {
    let mut h = page(n, from);
    typed(&mut h, n, text);
    let got = stored(&h, n);
    assert!((got - want).abs() < 1e-6, "{}: typed {text}, stored {got}", n.label);
    for leave in LEAVES {
        if !matches!(leave, Leave::ClickAway) {
            click_in_and_out(&mut h, n.label, 0, leave, "");
            assert_eq!(stored(&h, n).to_bits(), got.to_bits(), "{} {leave:?}", n.label);
        }
    }
    typed(&mut h, n, shown);
    assert_eq!(stored(&h, n).to_bits(), got.to_bits(), "{}: {shown} typed again", n.label);
}

#[test]
fn a_typed_inch_feed_that_reads_as_the_stored_one_is_stored() {
    finer_is_stored(PLUNGE, 25.4, "1.004", 25.5016, "1.00");
}

#[test]
fn a_typed_inch_stepover_that_reads_as_the_stored_one_is_stored() {
    finer_is_stored(STEPOVER, 1.27, "0.05004", 1.271_016, "0.0500");
}

#[test]
fn a_typed_inch_number_that_reads_differently_is_stored() {
    for (n, from, text, want) in [(PLUNGE, 25.4, "1.02", 25.908), (STEPOVER, 1.27, "0.051", 1.2954)] {
        let mut h = page(n, from);
        typed(&mut h, n, text);
        assert!((stored(&h, n) - want).abs() < 1e-6, "{}: {}", n.label, stored(&h, n));
    }
}

#[test]
fn an_untouched_inch_number_with_more_digits_than_shown_keeps_its_bits() {
    for (n, from) in [(PLUNGE, 25.400_123_456), (STEPOVER, 1.270_012_345)] {
        let mut h = page(n, from);
        for leave in [Leave::Tab, Leave::Enter, Leave::Escape] {
            click_in_and_out(&mut h, n.label, 0, leave, "");
            assert_eq!(stored(&h, n).to_bits(), from.to_bits(), "{} {leave:?}", n.label);
        }
    }
}
