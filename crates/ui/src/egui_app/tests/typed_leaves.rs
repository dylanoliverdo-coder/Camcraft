//! A number that is typed on the page of one operation belongs to that
//! operation, whatever way the user leaves: two operations of one kind draw
//! the same fields in the same place, and neither the typed text, nor the
//! first number shown, nor a refusal may pass to the other. The text lands
//! in its own operation as with a mouse click, or the page stays and says why.
//! Gate map: covers ui::egui_app::page_id, ui::egui_app::fields_numeric,
//! ui::egui_app::panes (run_cmd) and ui::actions (target).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpType, seed_params};

use super::*;
use crate::egui_app::op_tabs::SEC_PASSES;

type H = Harness<'static, ShellUi>;

/// The ways to leave the page of the first operation for the second.
#[derive(Clone, Copy, Debug)]
enum Door {
    Mouse,
    AccessKit,
    Key,
    /// A call from outside the window: the target and the selection.
    Outside,
    /// Another document opens (held like the others).
    Document,
}

const DOORS: [Door; 5] = [Door::Mouse, Door::AccessKit, Door::Key, Door::Outside, Door::Document];

/// Two operations of one kind with their own number in the field.
pub(super) struct Pair {
    pub(super) first: &'static str,
    pub(super) second: &'static str,
    kind: OpType,
    pub(super) label: &'static str,
    numbers: (f64, f64),
    get: fn(&OpParams) -> f64,
}

pub(super) fn contour_leave(p: &OpParams) -> f64 {
    match p {
        OpParams::Contour { stock_to_leave, .. } => *stock_to_leave,
        other => panic!("a contour, not {other:?}"),
    }
}

pub(super) fn pocket_stepover(p: &OpParams) -> f64 {
    match p {
        OpParams::Pocket { stepover, .. } => *stepover,
        other => panic!("a pocket, not {other:?}"),
    }
}

pub(super) const CONTOURS: Pair = Pair { first: "Contour1", second: "Contour2", kind: OpType::Contour, label: "Stock to leave", numbers: (0.0, 0.3), get: contour_leave };
pub(super) const POCKETS: Pair = Pair { first: "P1", second: "P2", kind: OpType::Pocket, label: "Stepover", numbers: (2.0, 3.0), get: pocket_stepover };

pub(super) fn params_of(h: &H, name: &str) -> OpParams {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).unwrap_or_else(|| panic!("no {name}")).params
}

pub(super) fn stored(h: &H, pair: &Pair, name: &str) -> f64 {
    (pair.get)(&params_of(h, name))
}

pub(super) fn with_number(mut params: OpParams, number: f64) -> OpParams {
    match &mut params {
        OpParams::Contour { stock_to_leave, .. } => *stock_to_leave = number,
        OpParams::Pocket { stepover, .. } => *stepover = number,
        other => panic!("{other:?}"),
    }
    params
}

/// The two operations, and the page of the first open at its Passes group.
pub(super) fn pair_page(pair: &Pair) -> H {
    pair_page_in(shell_harness(), pair)
}

/// The same in the window `h`.
pub(super) fn pair_page_in(mut h: H, pair: &Pair) -> H {
    let st = &mut h.state_mut().state;
    let (tool, src) = {
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's operation");
        let op = model::operation_of(&st.world, &e).expect("an operation");
        (op.tool, op.src)
    };
    if matches!(pair.kind, OpType::Contour) {
        let base = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("Contour1").params;
        st.run(CommandKind::EditOperationParams { name: "Contour1".into(), params: with_number(base.clone(), pair.numbers.0) });
        st.run(CommandKind::CreateOperation { name: pair.second.into(), tool, src, params: with_number(base, pair.numbers.1) });
    } else {
        for (name, number) in [(pair.first, pair.numbers.0), (pair.second, pair.numbers.1)] {
            let params = with_number(seed_params(pair.kind.ordinal()), number);
            st.run(CommandKind::CreateOperation { name: name.into(), tool: tool.clone(), src: SrcRef::Stock, params });
        }
    }
    open(&mut h, pair, pair.first);
    h
}

pub(super) fn open(h: &mut H, pair: &Pair, name: &str) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(name.into()));
    st.pending.push_back(CommandKind::Select(Some(name.into())));
    st.op_groups.show_only(pair.kind, SEC_PASSES);
    st.op_tab = SEC_PASSES;
    h.run_steps(4);
}

/// Type into the field and leave the caret in it.
pub(super) fn type_in(h: &mut H, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, label).type_text(text);
    h.run_steps(2);
}

fn leave(h: &mut H, pair: &Pair, door: Door) {
    let row = format!("Browser: {}", pair.second);
    match door {
        Door::Mouse => h.get_by_label(&row).click(),
        Door::AccessKit => h.get_by_label(&row).click_accesskit(),
        Door::Key => {
            h.get_by_label(&row).focus();
            h.run_steps(2);
            h.key_press(Key::Enter);
        }
        Door::Outside => {
            let st = &mut h.state_mut().state;
            crate::actions::target(st, UiTarget::Operation(pair.second.into()));
            st.pending.push_back(CommandKind::Select(Some(pair.second.into())));
        }
        Door::Document => h.state_mut().state.pending.push_back(CommandKind::NewDocument),
    }
    h.run_steps(8);
}

pub(super) fn page(h: &H) -> UiTarget {
    h.state().state.pane_target()
}

/// Nothing of what was typed for the first operation reaches the second, and
/// the typed number is in the first one or still in its field.
#[test]
fn a_typed_number_stays_with_its_operation_on_every_door() {
    for pair in [CONTOURS, POCKETS] {
        for door in DOORS {
            let mut h = pair_page(&pair);
            let first_document = h.state().state.document_id();
            type_in(&mut h, pair.label, "0.7");
            leave(&mut h, &pair, door);
            let case = format!("{} by {door:?}", pair.label);
            if matches!(door, Door::Document) {
                assert!(h.state_mut().state.activate_document(first_document), "{case}: back to the first document");
                h.run_steps(3);
            }
            assert_eq!(stored(&h, &pair, pair.second), pair.numbers.1, "{case}: the second operation was never edited");
            let landed = stored(&h, &pair, pair.first) == 0.7;
            let still_typing = matches!(door, Door::Key) && page(&h) == UiTarget::Operation(pair.first.into());
            assert!(landed || still_typing, "{case}: the number is nowhere ({})", *h.state().state.status);
            if !matches!(door, Door::Key) {
                assert!(landed, "{case}: it lands in its own operation as with a mouse click: {}", *h.state().state.status);
            }
        }
    }
}

/// The page that opens after the leave is the second operation's, with its own
/// number and no word of the first one's field.
#[test]
fn the_page_that_opens_has_the_numbers_of_its_own_operation() {
    for pair in [CONTOURS, POCKETS] {
        let mut h = pair_page(&pair);
        type_in(&mut h, pair.label, "0.7");
        leave(&mut h, &pair, Door::AccessKit);
        assert_eq!(page(&h), UiTarget::Operation(pair.second.into()), "{}", *h.state().state.status);
        assert_eq!((pair.get)(&h.state().state.op_ui.params), pair.numbers.1, "{}: its draft", pair.label);
        assert!(!h.state().state.has_page_edits(), "{}: nothing to apply on it", pair.label);
    }
}

/// An edit that the document refuses keeps the first page open, with the
/// reason, and the second operation is not touched.
#[test]
fn a_refused_edit_keeps_the_first_page_on_every_door() {
    for door in [Door::AccessKit, Door::Key, Door::Outside] {
        let mut h = pair_page(&POCKETS);
        if let OpParams::Pocket { bottom_z, .. } = &mut h.state_mut().state.op_ui.params {
            bottom_z.offset = 30.0; // over the top: no cut
        }
        type_in(&mut h, "Stepover", "0.7");
        leave(&mut h, &POCKETS, door);
        assert_eq!(stored(&h, &POCKETS, "P2"), 3.0, "{door:?}");
        if !matches!(door, Door::Key) {
            assert_eq!(page(&h), UiTarget::Operation("P1".into()), "{door:?}: the page stays");
            assert!(h.state().state.status.contains("not applied"), "{door:?}: {}", *h.state().state.status);
        }
    }
}

/// Inches: the number of the first operation is not the "first number shown" of
/// the second, and nothing is stored in the second.
#[test]
fn an_inch_number_stays_with_its_operation() {
    let mut h = pair_page(&POCKETS);
    h.state_mut().state.run(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    type_in(&mut h, "Stepover", "0.5");
    leave(&mut h, &POCKETS, Door::AccessKit);
    assert_eq!(stored(&h, &POCKETS, "P2"), 3.0);
    assert!((stored(&h, &POCKETS, "P1") - 12.7).abs() < 1e-9, "{}", stored(&h, &POCKETS, "P1"));
    type_in(&mut h, "Stepover", "0.5");
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(h.state().state.op_ui.name == "P2" && (pocket_stepover(&h.state().state.op_ui.params) - 12.7).abs() < 1e-9);
    assert!((stored(&h, &POCKETS, "P1") - 12.7).abs() < 1e-9, "P1 is not written from P2's field");
}

/// Text that is no number: it cannot land and says so; the second page shows
/// no refusal of the first one's field.
#[test]
fn text_that_is_no_number_stays_with_its_operation() {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "abc");
    leave(&mut h, &POCKETS, Door::AccessKit);
    assert_eq!(stored(&h, &POCKETS, "P1"), 2.0);
    assert_eq!(stored(&h, &POCKETS, "P2"), 3.0);
    assert!(h.query_by_label("Enter a finite number; previous value kept.").is_none(), "no refusal on the other page");
    assert!(h.state().state.status.contains("Stepover: not applied"), "{}", *h.state().state.status);
}

/// "abc" over a number, then Save: the file is written, with the number that
/// stands, and the status says that the field was not applied.
#[test]
fn save_with_text_that_is_no_number_says_what_was_not_applied() {
    let mut h = pair_page(&CONTOURS);
    let path = std::env::temp_dir().join(format!("camcraft-typed-{}.camproj", std::process::id()));
    type_in(&mut h, "Stock to leave", "abc");
    h.key_press(Key::Tab);
    h.run_steps(3);
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    h.run_steps(4);
    assert!(path.exists(), "never keep a user from saving: {}", *h.state().state.status);
    let status = h.state().state.status.clone();
    assert!(status.contains("saved") && status.contains("Stock to leave: not applied"), "{status}");
    let _ = std::fs::remove_file(path);
}

/// Every cell of the ribbon and every row of the menus that reads the page or
/// leaves it waits for the field that is typed in, by one door (`run_cmd`): the
/// command is held and runs after the number is in the draft.
#[test]
fn every_command_that_reads_the_page_waits_for_the_typed_number() {
    use crate::egui_app::panes::{Cmd, TABLE};
    let cmds: Vec<Cmd> = TABLE.iter().map(|r| r.cmd).chain([Cmd::Activate(0), Cmd::Create(0), Cmd::Copy, Cmd::Paste, Cmd::Quit]).collect();
    for cmd in cmds {
        let mut h = pair_page(&CONTOURS);
        type_in(&mut h, "Stock to leave", "0.7");
        assert!(h.state().state.op_page.typing, "a number is typed");
        let before = h.state().state.history.done_len();
        crate::egui_app::panes::run_cmd(cmd, &mut h.state_mut().state);
        let held = !h.state().state.op_page.held.is_empty();
        // The doors that open another page are held by the target (`actions::target`).
        let opens_a_page = matches!(cmd, Cmd::Stock | Cmd::Origin | Cmd::Tools);
        assert_eq!(held, cmd.reads_the_page() || opens_a_page, "{cmd:?}: held while a number is typed");
        if held {
            assert_eq!(h.state().state.history.done_len(), before, "{cmd:?}: nothing ran in the frame of the press");
            assert!(h.state().state.op_page.end_typing, "{cmd:?}: the field ends first");
        }
    }
}

/// The menu of the ribbon's Setup group makes another setup active: the typed
/// number is in its operation before the page goes to that setup.
#[test]
fn another_setup_from_the_ribbon_waits_for_the_typed_number() {
    let mut h = shell_harness();
    for _ in 0..2 {
        h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.state_mut().state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    open(&mut h, &CONTOURS, "Contour1");
    type_in(&mut h, "Stock to leave", "0.7");
    crate::egui_app::panes::run_cmd(crate::egui_app::panes::Cmd::Activate(1), &mut h.state_mut().state);
    h.run_steps(8);
    assert_eq!(stored(&h, &CONTOURS, "Contour1"), 0.7, "{}", *h.state().state.status);
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
}

/// Simulate pressed by a screen reader while a number is typed plays the path of
/// that number, not the old one.
#[test]
fn simulate_by_a_screen_reader_plays_the_typed_number() {
    let mut h = pair_page(&CONTOURS);
    type_in(&mut h, "Stock to leave", "0.7");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Simulate").click_accesskit();
    h.run_steps(12);
    assert_eq!(stored(&h, &CONTOURS, "Contour1"), 0.7, "{}", *h.state().state.status);
    let state = &h.state().state;
    assert!(state.sim.is_some(), "the transport plays: {}", *state.status);
    let name = "Contour1";
    let e = model::find_by_name(&state.world, name).expect("Contour1");
    assert_eq!(camcraft_app::operation::status_of(&state.world, &e), camcraft_app::operation::OpStatus::Ok, "its path is of the new number");
}

/// A page that changes by a door that no hold covers (the target set from
/// outside, an undo): the number typed on the other page is not in any draft,
/// and the status line says so.
#[test]
fn a_number_left_on_a_page_by_a_door_without_a_hold_is_named() {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "0.7");
    h.state_mut().state.ui_target = UiTarget::Operation("P2".into());
    h.run_steps(10);
    assert!(h.state().state.status.contains("P1: the number that was typed there was not applied"), "{}", *h.state().state.status);
    assert_eq!(stored(&h, &POCKETS, "P2"), 3.0);
}

/// The field state is of the entity: a new operation made under the name of a
/// deleted one does not get its typed text.
#[test]
fn a_new_operation_under_an_old_name_does_not_inherit_the_typed_text() {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "0.7");
    let key_before = crate::egui_app::pages::page_id::of(&h.state().state);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::DeleteOperation("P1".into()));
    let (tool, src) = {
        let e = model::find_by_name(&st.world, "P2").expect("P2");
        let op = model::operation_of(&st.world, &e).expect("P2");
        (op.tool, op.src)
    };
    st.run(CommandKind::CreateOperation { name: "P1".into(), tool, src, params: with_number(seed_params(OpType::Pocket.ordinal()), 5.0) });
    open(&mut h, &POCKETS, "P1");
    h.run_steps(4);
    assert_ne!(crate::egui_app::pages::page_id::of(&h.state().state), key_before, "the page of the new operation has another id");
    assert_eq!(stored(&h, &POCKETS, "P1"), 5.0);
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 5.0, "the page of the new operation has its own number");
    assert!(!h.state().state.has_page_edits(), "and no edit that nobody typed there");
}

/// An agent that selects another operation while a number is typed ends the
/// field first: the number is in the draft of its page when the selection runs.
#[test]
fn a_selection_from_outside_waits_for_the_typed_number() {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "0.7");
    h.state_mut().state.pending.push_back(CommandKind::Select(Some("P2".into())));
    h.run_steps(6);
    assert!(!h.state().state.op_page.typing, "the field ended");
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 0.7, "its number is in the draft of its page");
    assert_eq!(stored(&h, &POCKETS, "P2"), 3.0);
}

/// Only the number fields take the owner into their ids: a fold that the user
/// opened on one operation is open on the next one of its kind, as on main.
#[test]
fn a_fold_opened_on_one_page_is_open_on_the_next() {
    for (pair, row) in [(CONTOURS, "Arc turns at corners"), (POCKETS, "Arc turns at corners and links")] {
        let mut h = pair_page(&pair);
        assert_eq!(h.query_all_by_label(row).count(), 0, "{}: folded at the start", pair.first);
        h.get_by_label("Advanced").click();
        h.run_steps(3);
        assert!(h.query_all_by_label(row).count() > 0, "{}: Advanced opened", pair.first);
        leave(&mut h, &pair, Door::AccessKit);
        assert_eq!(page(&h), UiTarget::Operation(pair.second.into()));
        assert!(h.query_all_by_label(row).count() > 0, "{}: open on the next page too", pair.second);
    }
}
