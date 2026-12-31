//! #5960: the fixture profile editors' vertices (the spun half-profile
//! and the extruded closed profile, in "Add profile / DXF fixture..." and
//! in a placed fixture's row) are kit grid rows - a value typed into a
//! cell lands in the draft (no command), bad text is refused by the
//! cell's name and changes nothing, Insert and Apply profile take a value
//! still being typed (or refuse it by name), a degenerate profile typed
//! in the cells is still refused by the command, a draft replaced under
//! an open cell drops the edit, the grid's registry never outgrows the
//! grids on screen, and the actions stay reachable at 1280 x 720.
//! Gate map: covers ui::egui_app::fixture_profile_dialog, ui::egui_app::fixture_profile_rows.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use super::super::*;
use crate::egui_app::fixture_profile_dialog::points;
use crate::state::{FixtureLibDialog, FixtureProfileDraft, ProfileKindChoice};
use camcraft_app::fixture;
use camcraft_app::fixture_profile::{ExtrudeAxis, FixtureProfile, ProfilePoint, SpunPoint};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use solidcraft_ui_kit::Grid;

type H = Harness<'static, State>;
const SPUN: &str = "profile-dlg-spun";
const EXT: &str = "profile-dlg-ext";
const ROW: &str = "row-ext-Parallel block";

fn dialog(kind: ProfileKindChoice) -> H {
    let mut st = State::new();
    st.pending.push_back(CommandKind::ProfileFixtureDialog(String::new()));
    // The kit's fonts take effect from the second frame.
    let mut themed = false;
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(
        move |ui, st: &mut State| {
            if !themed {
                theme::apply(ui.ctx());
                themed = true;
                return;
            }
            st.drain_actions();
            crate::egui_app::fixture_library_dialog::window(ui.ctx(), st);
        },
        st,
    );
    h.run();
    with_mut(&mut h, |d| {
        d.kind = kind;
        d.name = "Jig".into();
    });
    h.run_steps(2);
    h
}

fn read<T>(h: &H, f: impl Fn(&FixtureProfileDraft) -> T) -> T {
    match &h.state().fixture_lib {
        Some(FixtureLibDialog::Profile(d)) => f(d),
        _ => panic!("the profile dialog is open"),
    }
}

fn with_mut(h: &mut H, f: impl FnOnce(&mut FixtureProfileDraft)) {
    match h.state_mut().fixture_lib.as_mut() {
        Some(FixtureLibDialog::Profile(d)) => f(d),
        _ => panic!("the profile dialog is open"),
    }
}

fn spun(h: &H) -> Vec<SpunPoint> {
    read(h, |d| d.spun_points.clone())
}

fn error(h: &H) -> String {
    read(h, |d| d.error.clone()).unwrap_or_default()
}

fn placed(h: &H) -> Option<FixtureProfile> {
    let st = h.state();
    model::find_by_name(&st.world, "Jig").and_then(|e| fixture::def_of(&st.world, &e)).and_then(|d| d.profile)
}

/// The kit's accessible name of a cell: "{column}, {row}".
fn cell(head: &str, k: usize) -> String {
    format!("{head}, {}", points::row_key(k))
}

/// Open point `k`'s cell `col` (1, 2, 3) of grid `id` as a double-click
/// does and type `text` into it (no Enter).
fn start_typing(h: &mut H, id: &str, head: &str, k: usize, col: usize, text: &str) {
    let ctx = h.ctx.clone();
    points::open_cell(&ctx, id, k, col, String::new());
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, &cell(head, k)).type_text(text);
    h.run_steps(1);
}

fn type_into(h: &mut H, id: &str, head: &str, k: usize, col: usize, text: &str) {
    start_typing(h, id, head, k, col, text);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

fn shows(h: &H, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn a_value_typed_into_a_vertex_cell_lands_in_the_draft_and_bad_text_is_refused_by_name() {
    let mut h = dialog(ProfileKindChoice::Spun);
    let mut want = spun(&h);
    type_into(&mut h, SPUN, "R", 2, 2, "17.5");
    want[1].r = 17.5;
    assert_eq!(spun(&h), want, "the typed radius lands in the draft");
    assert!(h.state().pending.is_empty() && placed(&h).is_none(), "a typed value is no command; Insert is");
    type_into(&mut h, SPUN, "Z", 2, 1, "abc");
    assert!(shows(&h, "Point 2 z: \"abc\" is not a length in mm"), "the refusal names the cell");
    assert_eq!(spun(&h), want, "a refused value changes nothing");
    // One step past main's range (any finite number) is refused by name.
    type_into(&mut h, SPUN, "Bulge", 3, 3, "1e309");
    assert!(shows(&h, "Point 3 bulge must be a finite number"), "a number past the largest is refused by name");
    assert_eq!(spun(&h), want, "and changes nothing");
    type_into(&mut h, SPUN, "Bulge", 3, 3, "0.5");
    want[2].bulge = 0.5;
    assert_eq!(spun(&h), want, "a bulge is a plain number");

    let mut h = dialog(ProfileKindChoice::Extruded);
    let mut want = read(&h, |d| d.extrude_points.clone());
    type_into(&mut h, EXT, "V", 3, 2, "22");
    want[2].v = 22.0;
    assert_eq!(read(&h, |d| d.extrude_points.clone()), want, "the typed V lands in the draft");
    type_into(&mut h, EXT, "U", 2, 1, "1e309");
    assert!(shows(&h, "Point 2 u must be a finite length in mm"), "refused by the column's name");
    assert_eq!(read(&h, |d| d.extrude_points.clone()), want);
}

#[test]
fn insert_takes_a_value_still_being_typed_or_refuses_it_by_name() {
    let mut h = dialog(ProfileKindChoice::Spun);
    start_typing(&mut h, SPUN, "R", 2, 2, "abc");
    h.get_by_label("Insert").click();
    h.run_steps(3);
    assert!(error(&h).contains("profile not inserted") && error(&h).contains("Point 2 r"), "{}", error(&h));
    assert!(placed(&h).is_none(), "a refused value lands nothing");
    type_into(&mut h, SPUN, "R", 3, 2, "25");
    start_typing(&mut h, SPUN, "R", 2, 2, "25");
    h.get_by_label("Insert").click();
    h.run_steps(3);
    let Some(FixtureProfile::Spun { points }) = placed(&h) else {
        panic!("the fixture was inserted: {}", error(&h));
    };
    assert_eq!((points[1].r, points[2].r), (25.0, 25.0), "the value being typed lands with Insert");
}

#[test]
fn a_degenerate_profile_typed_into_the_cells_is_still_refused() {
    let mut h = dialog(ProfileKindChoice::Extruded);
    for k in 2..=4 {
        type_into(&mut h, EXT, "U", k, 1, "0");
        type_into(&mut h, EXT, "V", k, 2, "0");
    }
    h.get_by_label("Insert").click();
    h.run_steps(3);
    assert!(placed(&h).is_none(), "nothing lands");
    assert!(!error(&h).is_empty(), "the refusal is named in the dialog");
}

/// Replace the spun draft as a DXF load, a kind switch or Reset does:
/// points 2 and 3 at radius 25 (a valid profile that differs).
fn replace_draft(h: &mut H) {
    with_mut(h, |d| {
        d.spun_points[1].r = 25.0;
        d.spun_points[2].r = 25.0;
    });
    h.run_steps(2);
}

#[test]
fn an_open_cell_never_lands_its_text_on_a_replaced_draft() {
    let mut h = dialog(ProfileKindChoice::Spun);
    start_typing(&mut h, SPUN, "R", 2, 2, "33");
    replace_draft(&mut h);
    h.get_by_label("Insert").click();
    h.run_steps(3);
    let Some(FixtureProfile::Spun { points }) = placed(&h) else {
        panic!("the new draft landed: {}", error(&h));
    };
    assert_eq!((points[1].r, points[2].r), (25.0, 25.0), "the text typed for the old draft is dropped");
}

#[test]
fn a_refusal_of_a_replaced_draft_is_dropped_and_never_blocks_insert() {
    let mut h = dialog(ProfileKindChoice::Spun);
    type_into(&mut h, SPUN, "Z", 2, 1, "abc");
    assert!(points::refused(&h.ctx, SPUN).is_some(), "the refusal stands");
    replace_draft(&mut h);
    assert_eq!(points::refused(&h.ctx, SPUN), None, "a new draft drops the old reason");
    h.get_by_label("Insert").click();
    h.run_steps(3);
    assert!(placed(&h).is_some(), "Insert is not blocked by the old reason: {}", error(&h));
}

#[test]
fn the_bin_removes_a_vertex_and_is_greyed_at_the_least_number() {
    let mut h = dialog(ProfileKindChoice::Extruded);
    assert_eq!(read(&h, |d| d.extrude_points.len()), 4);
    h.get_by_label(&points::remove_label(2)).click();
    h.run_steps(2);
    assert_eq!(read(&h, |d| d.extrude_points.len()), 3, "the bin removes the vertex");
    assert!(h.get_by_label(&points::remove_label(1)).accesskit_node().is_disabled(), "a closed profile keeps three");
    let mut h = dialog(ProfileKindChoice::Spun);
    for _ in 0..2 {
        h.get_by_label(&points::remove_label(1)).click();
        h.run_steps(5);
    }
    assert_eq!(spun(&h).len(), 2);
    assert!(h.get_by_label(&points::remove_label(1)).accesskit_node().is_disabled(), "a half-profile keeps two");
}

#[test]
fn the_registry_never_outgrows_the_grids_on_screen_and_a_reopened_dialog_starts_clean() {
    let mut h = dialog(ProfileKindChoice::Extruded);
    assert_eq!(points::registry_len(&h.ctx), 1);
    with_mut(&mut h, |d| d.kind = ProfileKindChoice::Spun);
    h.run_steps(4);
    assert_eq!(points::registry_len(&h.ctx), 1, "the grid that is no longer drawn is dropped");
    start_typing(&mut h, SPUN, "R", 2, 2, "9");
    assert!(Grid::editing(&h.ctx, points::state(SPUN)).is_some());
    h.state_mut().fixture_lib = None;
    h.run_steps(4);
    h.state_mut().pending.push_back(CommandKind::ProfileFixtureDialog(String::new()));
    h.run_steps(3);
    with_mut(&mut h, |d| d.kind = ProfileKindChoice::Spun);
    h.run_steps(3);
    assert!(Grid::editing(&h.ctx, points::state(SPUN)).is_none(), "the open cell did not survive the close");
    assert_eq!(points::registry_len(&h.ctx), 1);
}

#[test]
fn the_dialog_actions_are_reachable_at_the_minimum_window() {
    for kind in [ProfileKindChoice::Spun, ProfileKindChoice::Extruded] {
        let mut h = dialog(kind);
        h.set_size(Vec2::new(1280.0, 720.0));
        h.run_steps(3);
        let room = h.ctx.content_rect();
        super::super::fit_rule::assert_reachable(&mut h, "fixture profile dialog", room, &["Insert", "Cancel", "Add point"]);
    }
}

fn row_harness() -> H {
    let mut st = State::new();
    let profile = FixtureProfile::Extruded {
        points: vec![ProfilePoint::line(0.0, 0.0), ProfilePoint::line(50.0, 0.0), ProfilePoint::line(50.0, 25.0), ProfilePoint::line(0.0, 25.0)],
        axis: ExtrudeAxis::Z,
        depth: 15.0,
    };
    st.pending.push_back(CommandKind::InsertProfileFixture { setup: None, name: "Parallel block".into(), profile, pos: [0.0; 3], yaw_deg: 0.0 });
    let mut themed = false;
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(
        move |ui, st: &mut State| {
            if !themed {
                theme::apply(ui.ctx());
                themed = true;
                return;
            }
            st.drain_actions();
            egui::ScrollArea::vertical().show(ui, |ui| crate::egui_app::fixtures_page::fixtures_section(ui, st, None));
        },
        st,
    );
    h.run_steps(3);
    h
}

fn row_points(h: &H) -> Vec<ProfilePoint> {
    let st = h.state();
    match model::find_by_name(&st.world, "Parallel block").and_then(|e| fixture::def_of(&st.world, &e)).and_then(|d| d.profile) {
        Some(FixtureProfile::Extruded { points, .. }) => points,
        _ => panic!("the placed fixture has an extruded profile"),
    }
}

fn row_error(h: &H) -> String {
    h.state().profile_edits.get("Parallel block").and_then(|d| d.error.clone()).unwrap_or_default()
}

#[test]
fn apply_profile_of_a_placed_row_takes_a_value_still_being_typed_or_refuses_it_by_name() {
    let mut h = row_harness();
    let before = row_points(&h);
    start_typing(&mut h, ROW, "U", 2, 1, "abc");
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    assert!(row_error(&h).contains("profile not changed") && row_error(&h).contains("Point 2 u"), "{}", row_error(&h));
    assert_eq!(row_points(&h), before, "a refused value lands nothing");
    type_into(&mut h, ROW, "V", 3, 2, "30");
    start_typing(&mut h, ROW, "V", 4, 2, "30");
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    let landed = row_points(&h);
    assert_eq!((landed[2].v, landed[3].v), (30.0, 30.0), "the value being typed lands with Apply profile: {}", row_error(&h));
    assert_eq!(points::registry_len(&h.ctx), 1);
}

#[test]
fn the_row_actions_are_reachable_at_the_minimum_window() {
    let mut h = row_harness();
    let room = h.ctx.content_rect();
    super::super::fit_rule::assert_reachable(&mut h, "fixture profile row", room, &["Apply profile", "Reset", "Add point"]);
}

fn builds() -> (usize, usize) {
    (points::DRAFT_REWRITES.with(|c| c.get()), points::ID_BUILDS.with(|c| c.get()))
}

#[test]
fn idle_frames_of_the_dialog_build_nothing_and_an_edit_builds_once() {
    let mut h = dialog(ProfileKindChoice::Spun);
    h.run_steps(3);
    let idle = builds();
    h.run_steps(30);
    assert_eq!(builds(), idle, "30 idle frames: no draft rewrite, no id build");
    type_into(&mut h, SPUN, "R", 2, 2, "17.5");
    h.run_steps(3);
    let after = builds();
    assert_eq!(after.0, idle.0 + 1, "one edit rewrites the seen draft once");
    h.run_steps(30);
    assert_eq!(builds(), after, "and the frames after it build nothing");
}

#[test]
fn idle_frames_of_a_profile_row_build_no_id_and_no_draft() {
    let mut h = row_harness();
    h.run_steps(3);
    let idle = builds();
    h.run_steps(30);
    assert_eq!(builds(), idle, "30 idle frames of the row: the id text is built once");
    assert_eq!(&*points::row_id(&h.ctx, "row-ext", "Parallel block"), ROW);
    assert_eq!(builds(), idle, "asking again builds nothing");
}
