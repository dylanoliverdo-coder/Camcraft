//! The bodies of the Setup home (flow slice 7) that came from the old
//! Settings page (#1440): the stock source, how the part sits, the largest
//! speed of a chuck, the sheet job, and the setup's actions, now in the
//! header menu. Structural: labels, order and coarse placement, no pixels.
//! Provenance: our own page law.

use super::*;
use egui_kittest::kittest::NodeT;
use crate::egui_app::setup_home::MENU_NAME;
use crate::egui_app::setup_settings_page::{HOLDING_GROUP, ORIENTATION, ORIENT_HELP};
use crate::egui_app::setup_workholding_row::ROW_LABEL;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

const ALIGN: &str = "    Part alignment";
const TURN: &str = "      Turn";
const ABOUT: &str = "      about";
const RELATIVE: &str = "    Relative to previous setup";
const TURN_PREV: &str = "      Turn from previous";
const PLANE: &str = "    Lay on a plane - pick a face";
const POINTS: &str = "    Lay on a plane - pick three points";
const AXES: &str = "    Part axes - pick an edge or two points for +Y and +X; +Z follows by the right-hand rule";
/// The group under the part orientation.
const AFTER: &str = "Set WCS from features";
/// The first line under the Tools header.
const TOOLS_BODY: &str = "No operation in this setup uses a tool yet.";
/// The first line under the Workholding header.
const HOLDING_BODY: &str = crate::egui_app::fixtures_page::NONE_YET;

/// Tall, so the whole page is on screen and every control is hit-testable.
fn tall() -> H {
    let mut sh = ShellUi::blank();
    sh.state.setup_groups.all = true;
    Harness::builder().with_size(Vec2::new(1800.0, 4200.0)).build_ui_state(frame, sh)
}

pub(super) fn setups(n: usize, active: &str) -> H {
    let mut h = tall();
    for _ in 0..n {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        h.state_mut().state.drain_actions();
    }
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(active.into())));
    h.state_mut().state.drain_actions();
    h
}

pub(super) fn open(h: &mut H, setup: &str) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(setup.into(), SetupPage::Settings));
    h.run_steps(3);
}

/// #771: the plane orientation dropdown's current entry is `from`; pick
/// `to` (the other methods' rows wait behind it).
fn plane_method(h: &mut H, from: &str, to: &str) {
    let combo = h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() == Some("Plane orientation"));
    assert_eq!(combo.accesskit_node().value().as_deref(), Some(from));
    let at = combo.rect();
    combo.click();
    h.run_steps(3);
    // The page has other controls with these words: take the row of the menu.
    let in_menu = |r: egui::Rect| r.top() >= at.bottom() - 1.0 && at.x_range().contains(r.center().x);
    h.query_all_by_label(to)
        .filter(|n| in_menu(n.rect()))
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the method is in the menu")
        .click();
    h.run_steps(3);
}

fn rect(h: &H, label: &str) -> egui::Rect {
    let all: Vec<egui::Rect> = h.query_all_by_label(label).map(|n| n.rect()).collect();
    assert_eq!(all.len(), 1, "{label:?} drawn exactly once: {all:?}");
    all[0]
}

fn top(h: &H, label: &str) -> f32 {
    rect(h, label).top()
}

fn gone(h: &H, label: &str) {
    assert!(h.query_all_by_label(label).next().is_none(), "{label:?} is not drawn here");
}

/// Every label drawn once, each below the group title before it and above
/// the next one, and never above the one before it in the list.
fn assert_group(h: &H, title: &str, next: &str, labels: &[&str]) {
    assert_between(h, title, top(h, next), labels);
}

fn assert_between(h: &H, title: &str, hi: f32, labels: &[&str]) {
    let lo = top(h, title);
    let mut last = lo;
    for l in labels {
        let t = top(h, l);
        assert!(t > lo && t < hi, "{l:?} sits in {title:?} (between {lo} and {hi}), at {t}");
        assert!(t + 4.0 >= last, "{l:?} keeps its order in {title:?}: {t} after {last}");
        last = t;
    }
}

/// Pick an item of the setup's "..." menu.
fn menu(h: &mut H, item: &str) {
    h.get_by_label(MENU_NAME).click();
    h.run_steps(3);
    h.get_by_label(item).click();
    h.run_steps(3);
}

/// A second setup that is the active one: where its stock comes from, and how
/// the part sits, with each way to orient it behind the one dropdown.
#[test]
fn a_later_setup_has_its_stock_source_and_its_part_orientation() {
    let mut h = setups(2, "Setup2");
    open(&mut h, "Setup2");
    assert!(top(&h, "Its own stock") < top(&h, "What Setup1 leaves behind"));
    assert!(top(&h, "What Setup1 leaves behind") < top(&h, ORIENTATION), "the stock is above the work zero");
    // #771: the two dropdowns head the group; Axes (the default) shows its rows.
    assert_group(
        &h,
        ORIENTATION,
        AFTER,
        &[
            ORIENT_HELP, "Plane orientation", AXES, "      +Y", "+Y by Edge", "+Y by Two points", "Pick +Y edge", "Flip +Y", "      +X",
            "+X by Edge", "+X by Two points", "Pick +X edge", "Flip +X", "Orientation point", RELATIVE, TURN_PREV,
        ],
    );
    for gone_label in [ALIGN, PLANE, POINTS] {
        gone(&h, gone_label);
    }
    // The other methods draw their own rows behind the dropdown.
    plane_method(&mut h, "Axes", "Face");
    assert_group(&h, ORIENTATION, AFTER, &["Plane orientation", PLANE, "Pick a face", "Face down", "Face to plane level", RELATIVE]);
    plane_method(&mut h, "Face", "Points");
    assert_group(
        &h,
        ORIENTATION,
        AFTER,
        &["Plane orientation", POINTS, "Pick three points", "Points down", "Point 1 to plane level", "3-2-1 frame", RELATIVE],
    );
    // The relative Apply is drawn; the alignment one waits behind Manual (#771).
    assert_eq!(h.query_all_by_label("Apply").count(), 2, "relative and the features each have Apply");
    plane_method(&mut h, "Points", "Manual");
    assert_group(&h, ORIENTATION, AFTER, &["Plane orientation", ALIGN, TURN, ABOUT, RELATIVE]);
    assert_eq!(h.query_all_by_label("Apply").count(), 3, "alignment too");
}

/// The first setup has no setup before it: no carry choice, no relative row.
#[test]
fn the_first_setups_page_has_no_previous_setup_rows() {
    let mut h = setups(1, "Setup1");
    open(&mut h, "Setup1");
    for absent in [RELATIVE, TURN_PREV, "What Setup1 leaves behind", "Its own stock"] {
        gone(&h, absent);
    }
    assert_eq!(h.query_all_by_label("Apply").count(), 1, "the features' Apply: Axes waits for a pick, the relative row is absent");
    plane_method(&mut h, "Axes", "Manual");
    assert_eq!(h.query_all_by_label("Apply").count(), 2, "and the alignment Apply");
}

/// The page of a setup that is not the active one draws no editor, since the
/// editors change the active setup. One click activates it.
#[test]
fn an_inactive_setups_page_offers_to_activate_it() {
    let mut h = setups(2, "Setup1");
    open(&mut h, "Setup2");
    for editor in [ORIENTATION, TOOLS_BODY, "Work offset", crate::egui_app::setup_sheet_job_row::APPLY] {
        gone(&h, editor);
    }
    h.get_by_label("Activate Setup2").click();
    h.run_steps(3);
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
    top(&h, ORIENTATION);
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("Setup1"));
}

/// An older project that names no setup has the same page. "New setup" gives a
/// second setup beside it, one undo step, and the one setup cannot go.
#[test]
fn the_page_of_the_unnamed_setup_offers_a_new_setup() {
    let mut h = tall();
    open(&mut h, "");
    top(&h, TOOLS_BODY);
    assert!(camcraft_app::setup::names(&h.state().state.world).is_empty());
    h.get_by_label(MENU_NAME).click();
    h.run_steps(3);
    assert!(h.get_by_label("Delete setup").accesskit_node().is_disabled());
    h.get_by_label("New setup").click();
    h.run_steps(3);
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), ["Setup1", "Setup2"]);
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one undo step");
    assert!(camcraft_app::setup::names(&st.world).is_empty());
}

/// A turning setup has the largest speed of its chuck under Workholding, and
/// its controls still queue the undoable command.
#[test]
fn a_lathe_setup_draws_the_largest_speed() {
    let mut h = setups(1, "Setup1");
    open(&mut h, "Setup1");
    gone(&h, HOLDING_GROUP);
    {
        let st = &mut h.state_mut().state;
        let lathe = camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() };
        let load = camcraft_app::commands::LoadMachine::new(&st.world, "lathe.mch".into(), Some(lathe));
        st.history.execute(&st.world, load.expect("a lathe"));
    }
    h.run_steps(3);
    let row = ROW_LABEL.trim_end();
    assert!(top(&h, HOLDING_BODY) < top(&h, HOLDING_GROUP), "under the fixtures");
    assert_between(&h, HOLDING_GROUP, f32::INFINITY, &[row, "Apply rpm", "      No workholding limit stated"]);
    gone(&h, "Clear rpm");
    h.get_by_label("Apply rpm").click();
    h.run_steps(3);
    assert_between(&h, HOLDING_GROUP, f32::INFINITY, &[row, "Apply rpm", "Clear rpm", "      Stated: 2000 rpm"]);
}

/// Arming each pick draws its extra controls inside "Part orientation" - the rows that appear only once armed.
#[test]
fn the_armed_pick_rows_stay_inside_their_groups() {
    let mut h = setups(2, "Setup2");
    open(&mut h, "Setup2");
    plane_method(&mut h, "Axes", "Face");
    h.get_by_label("Pick a face").click();
    h.run_steps(3);
    assert_group(&h, ORIENTATION, AFTER, &[PLANE, "Stop picking", "Face down", "      Picked: nothing picked yet", "Apply face"]);
    plane_method(&mut h, "Face", "Points");
    h.get_by_label("Pick three points").click();
    h.run_steps(3);
    assert_group(
        &h,
        ORIENTATION,
        AFTER,
        &[POINTS, "Stop picking points", "Points down", "      Point 1: click a corner in the viewport", "      Point 2: -", "      Point 3: -",
          "Remove last", "Clear points", "Apply points"],
    );
    h.get_by_label("Stop picking points").click(); // one armed pick at a time
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Apply").count(), 2, "the relative one and the features' one");
}

/// The setup's menu has the commands of the old page and of the setups list.
#[test]
fn the_setup_menu_runs_the_setup_commands() {
    let mut h = setups(2, "Setup1");
    open(&mut h, "Setup2");
    menu(&mut h, "Make active");
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
    menu(&mut h, "Delete setup");
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), ["Setup1"], "Delete removed Setup2");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(camcraft_app::setup::names(&st.world).len(), 2, "undo restores it");
}

/// "New setup with this stock and work zero" copies the setup of the page,
/// also when another one is active.
#[test]
fn a_new_setup_can_take_the_stock_and_the_zero_of_this_one() {
    use camcraft_app::stock::StockShape;
    let mut h = setups(2, "Setup2");
    {
        let st = &mut h.state_mut().state;
        let shape = StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 };
        st.run(CommandKind::SetStock { shape, pos: [0.0; 3], yaw_deg: 0.0 });
        st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    }
    open(&mut h, "Setup2");
    menu(&mut h, "New setup with this stock and work zero");
    let w = &h.state().state.world;
    assert_eq!(camcraft_app::setup::names(w), ["Setup1", "Setup2", "Setup3"]);
    let e = camcraft_app::setup::stock_entity(w, Some("Setup3")).expect("the copied stock");
    assert_eq!(model::stock_def_of(w, &e), Some(StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 }));
}

/// #6877: the allowance field starts empty; type `mm` and commit by Enter.
pub(super) fn state_allowance(h: &mut H, mm: &str) {
    use crate::egui_app::setup_sheet_job_row::ALLOWANCE_LABEL;
    let field = h.query_all_by_label(ALLOWANCE_LABEL).find(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput);
    let field = field.map(|n| n.accesskit_node().id()).unwrap_or_else(|| panic!("an empty allowance field"));
    h.get_by(|n| n.id() == field).click();
    h.run_steps(2);
    h.get_by(|n| n.id() == field).type_text(mm);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// #3070: a milling setup's page carries the "Sheet job" checklist with the
/// stock, the allowance row always shown; Apply lands ONE undoable `SetSheetJob` (stock, WCS, record),
/// Clear shows once a job is stated, and one undo puts it all back.
#[test]
fn the_sheet_job_checklist_applies_one_undoable_step() {
    use crate::egui_app::setup_sheet_job_row::{ALLOWANCE_LABEL, APPLY, CLEAR, GROUP};
    let mut h = setups(1, "Setup1");
    open(&mut h, "Setup1");
    assert_group(&h, GROUP, ORIENTATION, &["    Sheet length (X)", ALLOWANCE_LABEL, APPLY]);
    assert!(h.query_by_label_contains("No sheet job stated").is_some());
    gone(&h, CLEAR);
    state_allowance(&mut h, "0.3");
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let world = &h.state().state.world;
    let job = camcraft_app::sheet_job::of(world, "Setup1");
    assert_eq!(job.map(|j| j.allowance), Some(0.3), "the stated allowance, applied: {}", h.state().state.status);
    assert!(camcraft_app::model::stock_world_aabb_for(world, Some("Setup1")).is_some(), "the sheet is the stock");
    assert!(h.query_by_label_contains("Stated: Z0 on the sheet top").is_some());
    assert!(h.query_by_label(CLEAR).is_some(), "Clear shows once stated");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(camcraft_app::sheet_job::of(&st.world, "Setup1"), None);
    assert!(camcraft_app::model::stock_world_aabb_for(&st.world, Some("Setup1")).is_none(), "the same undo removes the stock it made");
}

/// #2410: the Sheet job group is a router option. A router machine shows
/// it, a mill hides it, and a stated job stays shown on the mill (a stated
/// option is never hidden). The page reads `router_offer`, as MCP does.
#[test]
fn the_sheet_job_group_shows_on_a_router_and_not_on_a_mill() {
    use crate::egui_app::setup_sheet_job_row::{APPLY, GROUP};
    use camcraft_app::commands::{LoadMachine, SetSheetJob};
    let mount = |h: &mut H, name: &str| {
        let st = &mut h.state_mut().state;
        let cmd = LoadMachine::builtin(&st.world, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        st.history.execute(&st.world, cmd);
    };
    let mut h = setups(1, "Setup1");
    mount(&mut h, "Tormach 24R");
    open(&mut h, "Setup1");
    assert!(h.query_by_label(GROUP).is_some(), "a router shows the Sheet job group");
    state_allowance(&mut h, "0.3");
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    mount(&mut h, "VMC 3-axis");
    open(&mut h, "Setup1");
    assert!(h.query_by_label(GROUP).is_some(), "a stated job stays shown on a mill");
    let st = &mut h.state_mut().state;
    let clear = SetSheetJob::clear(&st.world).unwrap_or_else(|e| panic!("clear: {e}"));
    st.history.execute(&st.world, clear);
    open(&mut h, "Setup1");
    gone(&h, GROUP);
    gone(&h, APPLY);
}
