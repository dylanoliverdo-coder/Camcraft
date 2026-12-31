//! #5465 in the shell: a setup whose machine turns the work on a rotary
//! shows its WCS origin from the rotary pivot under the rotary rows. Not
//! stated is its own state, named with the post's need; the check box
//! states [0, 0, 0] or clears the figure, and each committed X, Y or Z is
//! one undoable `SetSetupWcsFromPivot`. Text that is no finite number, and
//! a figure past the command's 100000 mm, are refused at the field with
//! their reason and queue nothing. End to end: the shipped first 4-axis
//! part without its figure is refused at post by name, and posts its own
//! program once the page states the figure.
//! Provenance: our own tests over our own shell, command and example.

use super::*;
use crate::egui_app::setup_rotary_pivot::{NEEDED, NOT_NEEDED, NOT_STATED, ON_PIVOT, STATE_PIVOT, field_name};
use crate::state::SetupPage;
use camcraft_app::posting::swing_pivot::{self, PIVOT_NOT_STATED};
use egui::accesskit::Role;

const ARC4: &str = "Tormach 770MX + microARC 4";
type H = Harness<'static, ShellUi>;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn stated(h: &H) -> Option<[f64; 3]> {
    swing_pivot::stated(&h.state().state.world, Some("Setup1"))
}

fn done(h: &H) -> usize {
    h.state().state.history.done_len()
}

/// The microARC 4 (a level A that turns the work) with Setup1 on its
/// Machine page, tall enough for the rows under the rotary rows.
fn arc4_page(value: Option<[f64; 3]>) -> H {
    machine_page(ARC4, value)
}

fn machine_page(machine: &str, value: Option<[f64; 3]>) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::LoadBuiltinMachine(machine.into()));
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        if value.is_some() {
            st.pending.push_back(CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value });
        }
    }
    h.run_steps(3);
    open_machine_page(&mut h);
    h
}

fn open_machine_page(h: &mut H) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.run_steps(3);
    h.get_by_label(STATE_PIVOT).scroll_to_me();
    h.run_steps(6);
}

fn click_state_box(h: &mut H) {
    h.get_by_label(STATE_PIVOT).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(STATE_PIVOT).click();
    h.run_steps(3);
}

/// Type `text` into the `axis` field the way a user does, and press Enter.
fn type_into(h: &mut H, axis: &str, text: &str) {
    let name = field_name(axis);
    h.get_by_role_and_label(Role::SpinButton, &name).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::SpinButton, &name).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, &name).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(3);
}

#[test]
fn the_figure_is_one_undoable_command_and_clears_to_none() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let figure = |s: &State| swing_pivot::stated(&s.world, Some("Setup1"));
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: Some([1.0, -2.0, 30.0]) });
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]));
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: Some([f64::NAN, 0.0, 0.0]) });
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]), "a non-finite figure is refused by the command");
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: None });
    assert_eq!(figure(&state), None, "clear is the same command with None");
    run(&mut state, CommandKind::Undo);
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]), "undo restores the cleared figure");
    run(&mut state, CommandKind::Undo);
    assert_eq!(figure(&state), None, "one step for each edit");
}

#[test]
fn the_page_states_edits_undoes_and_clears_the_figure() {
    let mut h = arc4_page(None);
    assert!(h.query_by_label(NOT_STATED).is_some(), "not stated is shown as its own state");
    assert!(h.query_by_label(NEEDED).is_some(), "the hint says the post needs it");
    assert!(h.query_by_label(&field_name("X")).is_none(), "no fields until the setup states a figure");

    let before = done(&h);
    click_state_box(&mut h);
    assert_eq!(stated(&h), Some([0.0; 3]), "the box states the origin on the pivot");
    assert_eq!(done(&h), before + 1, "one step");
    assert!(h.query_by_label(ON_PIVOT).is_some(), "the zero figure is said in words");
    assert!(h.query_by_label(NOT_STATED).is_none());

    type_into(&mut h, "Z", "-12.5");
    assert_eq!(stated(&h), Some([0.0, 0.0, -12.5]), "the typed Z lands through the command");
    assert_eq!(done(&h), before + 2, "one step for the edit");
    assert!(h.query_by_label(ON_PIVOT).is_none());

    run(&mut h.state_mut().state, CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(stated(&h), Some([0.0; 3]), "undo restores the figure");

    click_state_box(&mut h);
    assert_eq!(stated(&h), None, "clearing the box clears the figure");
    assert_eq!(done(&h), before + 2, "clear is one step");
    assert!(h.query_by_label(NOT_STATED).is_some(), "back to not stated");
}

#[test]
fn non_finite_and_too_large_input_is_refused_at_the_field() {
    const FIGURE: [f64; 3] = [1.0, 2.0, 3.0];
    let mut h = arc4_page(Some(FIGURE));
    let before = done(&h);

    for text in ["inf", "NaN", "1e400"] {
        type_into(&mut h, "X", text);
        assert_eq!(stated(&h), Some(FIGURE), "{text}: the figure is kept");
        assert_eq!(done(&h), before, "{text}: no command");
        assert!(h.query_by_label("Enter a finite number; previous value kept.").is_some(), "{text}: the field says why");
    }

    type_into(&mut h, "Y", "200000");
    assert_eq!(stated(&h), Some(FIGURE), "past 100000 mm: the figure is kept");
    assert_eq!(done(&h), before, "past 100000 mm: no command");
    assert!(h.state().state.pending.is_empty(), "nothing queued");
    let why = "Refused: X, Y and Z must each be finite and within ±100000 mm. The stated figure is kept.";
    assert!(h.query_by_label_contains(why).is_some(), "the field says why");

    type_into(&mut h, "Y", "-7.25");
    assert_eq!(stated(&h), Some([1.0, -7.25, 3.0]), "a figure in range lands");
    assert_eq!(done(&h), before + 1);
    assert!(h.query_by_label_contains(why).is_none(), "the refusal goes with the next figure that lands");
}

/// The executable lines of an NC program (its comments name the file).
fn program(path: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().filter(|l| !l.starts_with('(')).map(str::to_owned).collect()
}

fn post(h: &mut H, out: &std::path::Path) -> Option<String> {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(out.to_path_buf()));
    h.run_steps(3);
    h.state().state.post_refusal.as_ref().map(|r| r.reason.clone())
}

/// The shipped first 4-axis part with its figure removed, as a UI user
/// had it before the page could state one: refused at post by name, and
/// once the page's check box states the origin on the A line (it is
/// there: G54 Y0 Z0 on the centreline) it posts the shipped program.
#[test]
fn a_rotary_project_without_the_figure_posts_once_the_page_states_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("examples/first-4axis-part.camproj")).expect("the shipped example");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("the example parses");
    let setup = doc["entities"]
        .as_array_mut()
        .and_then(|es| es.iter_mut().find(|e| e["name"] == "Setup1"))
        .and_then(|e| e["setup"].as_object_mut())
        .expect("the example's Setup1");
    assert!(setup.remove("wcs_from_pivot").is_some(), "the example states its figure");
    let dir = std::env::temp_dir().join(format!("camcraft-5465-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let project = dir.join("no-pivot.camproj");
    std::fs::write(&project, serde_json::to_string_pretty(&doc).expect("json")).expect("write the project");
    let out = dir.join("first-4axis-part.nc");
    let _ = std::fs::remove_file(&out);

    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(project));
    h.run_steps(3);
    assert_eq!(stated(&h), None, "the project states no figure");
    let why = post(&mut h, &out).expect("refused at post");
    assert!(why.contains(PIVOT_NOT_STATED) && why.contains("Setup1"), "refused by name: {why}");
    assert!(!out.exists(), "a refused post writes nothing");

    open_machine_page(&mut h);
    assert!(h.query_by_label(NOT_STATED).is_some());
    click_state_box(&mut h);
    assert_eq!(stated(&h), Some([0.0; 3]));
    assert_eq!(post(&mut h, &out), None, "posts once stated (status: {})", h.state().state.status);
    assert!(h.state().state.status.starts_with("posted"), "{}", h.state().state.status);
    assert_eq!(program(&out), program(&root.join("examples/first-4axis-part.nc")), "the shipped program");
    let _ = std::fs::remove_dir_all(&dir);
}

/// One drag of a field is one command and one undo step (#5465 review: the
/// seam field writes on each drag frame; the rows hold a draft until the
/// drag stops).
#[test]
fn one_drag_of_a_field_is_one_undo_step() {
    let mut h = arc4_page(Some([0.0; 3]));
    let before = done(&h);
    let at = h.get_by_role_and_label(Role::SpinButton, &field_name("X")).rect().center();
    h.drag_at(at);
    h.run();
    for dx in [10.0, 20.0, 30.0, 40.0] {
        h.hover_at(at + Vec2::new(dx, 0.0));
        h.run();
    }
    assert_eq!(done(&h), before, "no command while the field is dragged");
    assert_eq!(stated(&h), Some([0.0; 3]), "the drag is a draft");
    h.drop_at(at + Vec2::new(40.0, 0.0));
    h.run_steps(3);
    let x = stated(&h).map(|v| v[0]).unwrap_or_default();
    assert!(x > 1.0, "the drag moved X: {x}");
    assert_eq!(done(&h), before + 1, "one drag, one undo step");
    run(&mut h.state_mut().state, CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(stated(&h), Some([0.0; 3]), "one undo restores the figure");
}

/// The fields are in the document unit: the shipped first 4-axis part is
/// an inch document, and 0.375 typed in Z is 9.525 mm.
#[test]
fn an_inch_document_stores_the_typed_figure_in_mm() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(root.join("examples/first-4axis-part.camproj")));
    h.run_steps(3);
    assert_eq!(h.state().state.units(), Unit::Inches, "the shipped project is in inches");
    assert_eq!(stated(&h), Some([0.0; 3]), "the shipped project states the origin on the pivot");
    open_machine_page(&mut h);
    type_into(&mut h, "Z", "0.375");
    let v = stated(&h).expect("stated");
    assert_eq!((v[0], v[1]), (0.0, 0.0), "X and Y keep their bits");
    assert!((v[2] - 9.525).abs() < 1e-9, "0.375 in is 9.525 mm: {}", v[2]);
}

/// A machine whose rotary the swing checks do not judge: not stated is
/// shown weak, and the page says the post does not ask for the figure.
#[test]
fn a_machine_the_swing_checks_do_not_judge_says_the_post_does_not_ask() {
    let h = machine_page("AC trunnion 5-axis (Mach4, example)", None);
    assert!(h.query_by_label(NOT_STATED).is_some(), "not stated is still shown");
    assert!(h.query_by_label(NOT_NEEDED).is_some(), "the page says the post does not ask for it");
    assert!(h.query_by_label(NEEDED).is_none(), "no claim that the post refuses");
}

/// Press ArrowUp `n` times in the `axis` field, then Enter.
fn step_up(h: &mut H, name: &str, n: usize) {
    h.get_by_role_and_label(Role::SpinButton, name).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::SpinButton, name).click();
    h.run();
    for _ in 0..n {
        h.key_press(Key::ArrowUp);
        h.run();
    }
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// The value text a field shows.
fn shown(h: &H, name: &str) -> String {
    h.get_by_role_and_label(Role::SpinButton, name).value().unwrap_or_default()
}

/// #5465 delta review: the seam field writes an arrow step while it has
/// focus; the step commits at once (one command each), as main's rows did,
/// and is never dropped on Enter.
#[test]
fn an_arrow_step_commits_at_once() {
    let mut h = arc4_page(Some([0.0; 3]));
    let before = done(&h);
    step_up(&mut h, &field_name("X"), 2);
    let x = stated(&h).map(|v| v[0]).unwrap_or_default();
    assert!((x - 0.2).abs() < 1e-9, "two steps of 0.1 mm land: {x}");
    assert_eq!(done(&h), before + 2, "one command for each step");
}

/// #5268: a field that is neither focused nor dragged holds no draft, so a
/// figure written by a command (MCP, undo) shows at once.
#[test]
fn a_field_left_shows_a_figure_a_command_writes() {
    let mut h = arc4_page(Some([0.0; 3]));
    let x = field_name("X");
    h.get_by_role_and_label(Role::SpinButton, &x).click();
    h.run();
    h.key_press(Key::Tab);
    h.run_steps(2);
    run(&mut h.state_mut().state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: Some([7.0, 8.0, 9.0]) });
    h.run_steps(3);
    assert!(shown(&h, &x).starts_with('7'), "X shows the written figure: {}", shown(&h, &x));
}

/// The drafts are kept per setup: a draft of Setup1's X never shows on
/// Setup2's page.
#[test]
fn a_draft_stays_with_its_setup() {
    let mut h = arc4_page(Some([0.0; 3]));
    let x = field_name("X");
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::SetupWcsFromPivot { setup: "Setup2".into(), value: Some([5.0, 5.0, 5.0]) });
        st.pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
    }
    h.run_steps(3);
    open_machine_page(&mut h);
    assert!(shown(&h, &x).starts_with('0'), "Setup1's own X: {}", shown(&h, &x));
    h.get_by_role_and_label(Role::SpinButton, &x).click();
    h.run();
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup2".into(), SetupPage::Machine));
    h.run_steps(4);
    h.get_by_role_and_label(Role::SpinButton, &x).scroll_to_me();
    h.run_steps(3);
    assert!(shown(&h, &x).starts_with('5'), "Setup2's own X: {}", shown(&h, &x));
}
