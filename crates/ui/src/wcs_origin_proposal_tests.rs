//! #8281, the merge of `main` 78503845ff: the window's queue can end early
//! (a number that is still typed, a page whose edits are refused), and a
//! stock that is only proposed goes to the parts with no click. Each
//! anchored origin that moved is named one time on each of these ways, from
//! where it stood before to where it stands after.
//! Provenance: our own tests over our own page logic; no vendor material.
//! Gate map: covers ui::post_job (drain_window_commands), ui::state (run),
//! ui::state_follow, ui::state_stock_follow, ui::state_stock_pose.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, SetSetupStockSource, SetSetupWcsFromPivot};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup, stock_proposal, wcs_stock_anchor};

use crate::interact;
use crate::op_draft::tests::{depth, open, two_pockets, type_depth};
use crate::state::{CommandKind, State, UiTarget};
use crate::wcs_anchor_z::place_cell;

const SW: usize = 6;
const TOOL: &str = "EM-0600-4FL";

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
    state.sync_setup_ui();
}

fn origin(state: &State, name: Option<&str>) -> [f64; 3] {
    let e = setup::wcs_entity(&state.world, name).expect("a placed WCS");
    let p = model::transform_of(&state.world, &e).expect("its place").pos;
    [p.x, p.y, p.z]
}

/// The SW top corner of the setup's own block.
fn corner(state: &State, name: Option<&str>) -> [f64; 3] {
    let b = model::stock_world_aabb_for(&state.world, name).expect("a stock");
    [b.min.x, b.min.y, b.max.z]
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-6)
}

fn click_corner(state: &mut State) {
    state.wcs_ui.anchor_z = 2;
    let at = interact::anchor_points(state)[SW].0;
    place_cell(state, SW, at);
    state.drain_actions();
    state.sync_setup_ui();
}

fn block(x: f64) -> ImportModel {
    let name = if x == 0.0 { "a" } else { "b" };
    ImportModel::from_mesh(name, cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 40.0, 40.0, 20.0)))
}

/// Setup1 with a 40 x 40 x 20 part and the block that the window proposes;
/// G54 on its SW top cell.
fn proposed() -> State {
    let mut st = State::new();
    st.run(CommandKind::NewDocument);
    let _ = st.import_with_stock(block(0.0), true);
    st.drain_actions();
    st.sync_setup_ui();
    click_corner(&mut st);
    assert!(stock_proposal::of_setup(&st.world, Some("Setup1")), "a proposal");
    assert!(wcs_stock_anchor::of_setup(&st.world, Some("Setup1")).is_some(), "anchored: {}", *st.status);
    assert!(near(origin(&st, None), corner(&st, None)));
    st
}

/// A second part at X-300 lands, as from an import: the next look finds it.
fn second_part(st: &mut State) {
    st.history.execute(&st.world, block(-300.0));
    st.doc_version += 1;
}

fn words(from: [f64; 3], to: [f64; 3]) -> String {
    let xyz = |p: [f64; 3]| format!("X{:.3} Y{:.3} Z{:.3}", p[0], p[1], p[2]);
    format!("G54 moved with the stock from {} to {}", xyz(from), xyz(to))
}

/// The origin went from `from` to the corner of the block, said one time.
fn named_once(st: &State, from: [f64; 3], what: &str) {
    let to = origin(st, None);
    assert!(near(to, corner(st, None)) && !near(to, from), "{what}: {from:?} -> {to:?}, {:?}", corner(st, None));
    assert_eq!(st.status.matches("G54 moved").count(), 1, "{what}, one time: {}", *st.status);
    assert!(st.status.contains(&words(from, to)), "{what}: {}", *st.status);
    assert_eq!(st.origin_notice.text(), words(from, to), "{what}");
}

/// Point 1: the queue stops at a command that waits for a typed number. The
/// origin that the command before it moved is told in that same drain.
#[test]
fn a_queue_that_waits_for_a_typed_number_names_the_origin_that_moved() {
    let mut st = two_pockets();
    click_corner(&mut st);
    let from = origin(&st, None);
    st.op_page.typing = true;
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 80.0, dy: 60.0, dz: 40.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    st.pending.push_back(CommandKind::RegenerateAll);
    st.drain_window_commands();
    assert!(st.op_page.end_typing && st.pending.len() == 1, "the second command waits");
    named_once(&st, from, "the queue waits");
    let serial = st.origin_notice.serial();
    st.drain_window_commands();
    assert_eq!(st.origin_notice.serial(), serial, "not told again while it waits");
}

/// Point 2: `run` applies the open page first. Refused or landed, an origin
/// that moved on the way is named one time.
#[test]
fn a_run_names_a_moved_origin_once_when_the_page_is_refused_and_when_it_lands() {
    for (z, lands) in [(3.0, false), (-8.0, true)] {
        let mut st = proposed();
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
        st.history.execute(&st.world, AddTool::new(&st.world, TOOL, tool).expect("tool"));
        let mut params = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { top_z, bottom_z, .. } = &mut params {
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::of(HeightReference::TopOfStock, -5.0);
        }
        st.history.execute(&st.world, CreateOperation::new(&st.world, "Rough", TOOL, SrcRef::Stock, params).expect("pocket"));
        st.doc_version += 1;
        open(&mut st, "Rough");
        type_depth(&mut st, z);
        let from = origin(&st, None);
        second_part(&mut st);
        st.run(CommandKind::RegenerateAll);
        assert_eq!(depth(&st, "Rough"), if lands { z } else { -5.0 }, "{}", *st.status);
        assert_eq!(st.status.contains("not regenerated"), !lands, "{}", *st.status);
        named_once(&st, from, if lands { "the page lands" } else { "the page is refused" });
        let serial = st.origin_notice.serial();
        st.drain_actions();
        assert_eq!(st.origin_notice.serial(), serial, "the drain does not tell it again");
    }
}

/// The law of point 2 as it stands in the source: no page edit moves an
/// origin today, so no test can see the order. A later one may.
#[test]
fn the_watch_of_a_run_is_taken_before_the_page_is_applied() {
    let text = include_str!("state.rs");
    let start = text.find("fn run(&mut self, action: CommandKind) {").expect("State::run");
    let body = &text[start..start + text[start..].find("\n    }\n").expect("its end")];
    let at = |s: &str| body.find(s).unwrap_or_else(|| panic!("no {s} in {body}"));
    assert!(at("OriginWatch::take") < at("self.run_queued(action)") && at("self.run_queued(action)") < at("self.tell_moved_origins"), "{body}");
    assert!(!body.contains("flush_open_page") && !body.contains("return"), "{body}");
    assert!(!include_str!("state_follow.rs").contains("self.run(action)"), "the drain watches the whole queue");
}

/// Point 3: only the proposal changes. The anchored origin stays on its point
/// of it, which is where a click on that cell puts it; undo takes both back,
/// and a typed origin stays where it was typed.
#[test]
fn an_anchored_origin_goes_with_a_proposal_and_a_typed_one_stays() {
    let mut st = proposed();
    let from = origin(&st, None);
    let steps = st.history.done_len();
    second_part(&mut st);
    st.drain_actions();
    named_once(&st, from, "a second part");
    assert_eq!(st.history.done_len(), steps + 1, "the import is the one step");
    let there = origin(&st, None);
    click_corner(&mut st);
    assert!(near(origin(&st, None), there), "a click on the cell gives the same place");
    run(&mut st, CommandKind::Undo);
    run(&mut st, CommandKind::Undo);
    named_once(&st, there, "the undo of the import");
    assert!(near(origin(&st, None), from));
    run(&mut st, CommandKind::Redo);
    named_once(&st, from, "its redo");
    // "Use this stock" states the same block: the origin stands on it.
    let (shape, pos, rot) = (st.stock_ui.draft_shape(), [st.stock_ui.x, st.stock_ui.y, st.stock_ui.z], st.stock_ui.draft_rot().expect("a turn"));
    run(&mut st, CommandKind::SetStockPose { shape, pos, rot });
    assert!(!stock_proposal::of_setup(&st.world, Some("Setup1")) && near(origin(&st, None), there), "{}", *st.status);

    let mut st = proposed();
    let typed = [from[0], from[1], from[2] + 1.0];
    run(&mut st, CommandKind::SetWcs { pos: typed, roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    second_part(&mut st);
    st.drain_actions();
    assert!(near(origin(&st, None), typed) && st.origin_notice.text().is_empty(), "{}", *st.status);
}

/// A setup that takes what Setup1 leaves stands on the proposal of Setup1.
#[test]
fn a_carried_setup_goes_with_the_proposal_it_stands_on() {
    let mut st = proposed();
    run(&mut st, CommandKind::CreateSetup { name: Some("B".into()), datum_from: Some("Setup1".into()) });
    st.history.execute(&st.world, SetSetupStockSource::new(&st.world, "B", StockSource::FromPrevious).expect("carried"));
    st.doc_version += 1;
    st.drain_actions();
    second_part(&mut st);
    st.drain_actions();
    assert!(near(origin(&st, Some("B")), corner(&st, Some("Setup1"))), "{:?}: {}", origin(&st, Some("B")), *st.status);
    assert!(near(origin(&st, Some("Setup1")), corner(&st, Some("Setup1"))));
    // Back on its own block, which went to the parts too.
    st.history.execute(&st.world, SetSetupStockSource::new(&st.world, "B", StockSource::Own).expect("own"));
    assert!(near(origin(&st, Some("B")), corner(&st, Some("B"))), "{:?}", origin(&st, Some("B")));
}

/// `main` puts the proposal around the parts whatever the origin does. A
/// rotary pivot that the move of the origin would push out of range holds the
/// origin, not the block.
#[test]
fn a_proposal_goes_to_the_parts_where_the_origin_cannot() {
    let mut st = proposed();
    let from = origin(&st, None);
    st.history.execute(&st.world, SetSetupWcsFromPivot::new(&st.world, "Setup1", Some([-99_900.0, 0.0, 0.0])).expect("a figure near the limit"));
    second_part(&mut st);
    st.drain_actions();
    assert_eq!(camcraft_app::stock_fit::holds_parts(&st.world, Some("Setup1")), Some(true), "the block is around both parts");
    assert!(near(origin(&st, None), from), "{:?}", origin(&st, None));
    assert!(st.status.contains("G54 stayed: moved off its point"), "{}", *st.status);
}

/// A lathe's bar turns with the part, and is then laid upright around it
/// again: two changes of one click, one word.
#[test]
fn a_turned_part_in_a_proposed_bar_names_the_origin_once() {
    let mut st = proposed();
    run(&mut st, CommandKind::LoadBuiltinMachine("Lathe".into()));
    click_corner(&mut st);
    let from = origin(&st, None);
    run(&mut st, CommandKind::MoveModel { name: "a".into(), pos: [10.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 90.0, yaw_deg: 0.0 });
    let (to, at) = (origin(&st, None), corner(&st, None));
    assert!(near(to, at) && !near(to, from), "{to:?} {at:?}: {}", *st.status);
    assert_eq!(st.status.matches("G54 moved").count(), 1, "{}", *st.status);
    assert!(st.origin_notice.text().starts_with(&words(from, to)), "{}", st.origin_notice.text());
}

/// The look at the end of a frame finds a change that no command brought.
#[test]
fn a_change_from_outside_the_queue_is_told_at_the_end_of_the_frame() {
    let mut st = proposed();
    let from = origin(&st, None);
    second_part(&mut st);
    st.follow_the_document();
    named_once(&st, from, "the end of the frame");
    let serial = st.origin_notice.serial();
    st.follow_the_document();
    st.drain_actions();
    assert_eq!(st.origin_notice.serial(), serial, "one time");
}

/// The zero that went with the proposal changes a typed height in the same
/// frame, and the status line says so then.
#[test]
fn a_zero_that_went_with_a_proposal_says_the_fixed_heights_in_that_frame() {
    let mut st = proposed();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    st.history.execute(&st.world, AddTool::new(&st.world, TOOL, tool).expect("tool"));
    let mut params = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { top_z, bottom_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::fixed(4.0);
    }
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Rough", TOOL, SrcRef::Stock, params).expect("pocket"));
    st.doc_version += 1;
    st.drain_actions();
    let tall = ImportModel::from_mesh("tall", cube(Point3::new(60.0, 0.0, 0.0), Point3::new(80.0, 40.0, 50.0)));
    st.history.execute(&st.world, tall);
    st.doc_version += 1;
    st.follow_the_document();
    assert!(st.status.contains("G54 moved") && st.status.contains("1 fixed height keeps its place in the part"), "{}", *st.status);
}

/// #9215 with #8281: a click on a marker in the view is a command round another
/// one in the queue. The command before it in the batch changes the parts, and
/// the proposed block goes to them after that command, or in it (a move). The
/// origin is named one time, from before the batch to after it, and the click
/// is one undo step: its undo puts back the origin that the click found.
#[test]
fn a_picked_zero_in_a_batch_names_the_origin_once_and_is_one_undo_step() {
    const NE: usize = 2;
    let mut bad = Vec::new();
    for (what, two, found, step) in [
        ("an undo of an import", true, 0.0, CommandKind::Undo),
        ("a delete", true, 0.0, CommandKind::DeleteByName("b".into())),
        ("a move", false, 25.0, CommandKind::MoveModel { name: "a".into(), pos: [25.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 }),
    ] {
        let mut st = proposed();
        if two {
            second_part(&mut st);
            st.drain_actions();
            st.sync_setup_ui();
        }
        let from = origin(&st, None);
        st.viewport_rect = ([0.0, 0.0], [800.0, 600.0]);
        st.wcs_ui.pick_anchor = true;
        let uv = interact::project_uv(&st.cam.mvp(800.0 / 600.0), interact::anchor_points(&st)[NE].0).expect("in the view");
        st.pending.push_back(step);
        assert!(crate::wcs_circle_pick::take_click(&mut st, [uv[0] * 800.0, uv[1] * 600.0]));
        assert!(matches!(st.pending.back(), Some(CommandKind::PickedZero { .. })), "{what}: the click is in the queue");
        st.drain_actions();
        st.sync_setup_ui();
        let (to, b) = (origin(&st, None), model::stock_world_aabb_for(&st.world, None).expect("the block"));
        let steps = st.history.done_len();
        let placed = near(to, [b.max.x, b.max.y, b.max.z]) && !near(to, from);
        let told = st.status.matches("G54 moved").count();
        let whole = st.status.contains(&words(from, to)) && st.origin_notice.text() == words(from, to);
        let status = st.status.to_string();
        run(&mut st, CommandKind::Undo);
        let back = st.history.done_len() + 1 == steps && near(origin(&st, None), [from[0] + found, from[1], from[2]]);
        run(&mut st, CommandKind::Redo);
        let again = st.history.done_len() == steps && near(origin(&st, None), to);
        if !(placed && told == 1 && whole && back && again) {
            bad.push(format!("{what}: placed={placed} told={told} whole={whole} undo={back} redo={again} {from:?} -> {to:?}: {status}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// #9107 with #8281: behind another page the draft of the operation page is
/// brought up to the document at the end of a frame. The proposed block that
/// goes to the parts in that frame is a change of the document too, so it goes
/// first: the draft is marked with the version that stands after it.
#[test]
fn the_left_page_is_up_to_date_with_the_block_that_moved_in_that_frame() {
    let mut st = proposed();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    st.history.execute(&st.world, AddTool::new(&st.world, TOOL, tool).expect("tool"));
    let params = seed_params(OpType::Pocket.ordinal());
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Rough", TOOL, SrcRef::Stock, params).expect("pocket"));
    st.doc_version += 1;
    open(&mut st, "Rough");
    crate::actions::target(&mut st, UiTarget::Stock);
    st.drain_actions();
    assert_eq!((st.pane_target(), st.op_ui.name.as_str()), (UiTarget::Stock, "Rough"));
    let from = origin(&st, None);
    second_part(&mut st);
    let version = st.doc_version;
    st.follow_the_document();
    named_once(&st, from, "the end of the frame");
    assert!(st.doc_version > version, "the block that moved is a change of the document");
    assert_eq!(st.op_synced, (String::new(), st.doc_version), "the draft is marked with the last version");
}
