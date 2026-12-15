//! #5176: the viewport Measure tool, structurally. A plate with a round
//! through hole (centre_pick_tests.rs's): Measure is armed through the
//! Display menu's entry, picks are taken as a viewport click hands them to
//! `measure_pick::take`, and the panel is read through the kittest tree -
//! the gap of two parallel faces, the hole's diameter and depth, a reading
//! that follows a move and drops a deleted pick, no History step, and
//! Escape (left to an open Display menu first) closing the tool.
//!
//! Provenance: our own fixture and assertions; no vendor material.

use egui::{Event, Key, Modifiers, Rect, Vec2, pos2};
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature::FaceKind};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};

use crate::egui_app::display_menu as menu;
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, GeoPick, State};

const TOP: f64 = 10.0;
const HALF: f64 = 20.0;
const SEGS: usize = 32;
const CX: f64 = 5.0;
const CY: f64 = -3.0;
const R: f64 = 4.0;

/// A `2*HALF` square plate, z 0..TOP, centred on (CX, CY), with a round
/// through hole of radius `R` in [`SEGS`] chords.
fn holed_plate() -> Mesh {
    let ang = |k: usize| std::f64::consts::TAU * (k % SEGS) as f64 / SEGS as f64;
    let outer = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        let m = HALF / c.abs().max(s.abs());
        Point3::new(CX + m * c, CY + m * s, z)
    };
    let inner = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        Point3::new(CX + R * c, CY + R * s, z)
    };
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for k in 0..SEGS {
        let n = k + 1;
        quad(outer(k, TOP), outer(n, TOP), inner(n, TOP), inner(k, TOP));
        quad(inner(k, 0.0), inner(n, 0.0), outer(n, 0.0), outer(k, 0.0));
        quad(outer(k, 0.0), outer(n, 0.0), outer(n, TOP), outer(k, TOP));
        quad(inner(k, TOP), inner(n, TOP), inner(n, 0.0), inner(k, 0.0));
    }
    Mesh::from_facets(f)
}

/// The pane the view fills and the Display button under it.
const PANE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1000.0, 900.0) };
const BUTTON: Rect = Rect { min: pos2(480.0, 860.0), max: pos2(520.0, 890.0) };

/// The Display menu and the Measure panel as the shell draws them, with the
/// command queue drained at the start of each frame (as `shell_web` does).
fn harness() -> Harness<'static, State> {
    let mut state = State::new();
    state.history.execute(&state.world, ImportModel::from_mesh("plate", holed_plate()));
    state.doc_version += 1;
    state.geo_pick = GeoPick::Model;
    // The Display menu is the kit's menu popup: it paints in the kit's
    // faces, so the harness installs them once, as the app's theme does.
    let mut fonts = false;
    Harness::builder().with_size(Vec2::new(1000.0, 900.0)).build_ui_state(
        move |ui, st: &mut State| {
            if !fonts {
                solidcraft_look::fonts::install(ui.ctx());
                fonts = true;
            }
            st.drain_actions();
            menu::draw(ui, st, BUTTON, PANE);
        },
        state,
    )
}

/// Arm Measure through the Display menu's entry, as the user does.
fn arm(h: &mut Harness<'static, State>) {
    h.state_mut().display_menu_open = true;
    h.run_steps(2);
    h.get_by_label(menu::MEASURE).click();
    h.run_steps(2);
    assert!(crate::measure_pick::collecting(h.state()), "the entry arms Measure");
    assert!(!h.state().display_menu_open, "arming closes the menu");
}

/// The flat face of the plate whose plane sits at |offset| = `z`.
fn flat_at(state: &State, z: f64) -> GeoSel {
    let e = model::find_by_name(&state.world, "plate").expect("plate");
    let f = model::features_of(&state.world, &e).expect("features");
    let face = f
        .faces
        .iter()
        .find(|f| f.kind == FaceKind::Planar && f.normal[2].abs() > 0.999 && (f.offset.abs() - z).abs() < 1e-9)
        .expect("a level face there");
    GeoSel { entity: "plate".into(), feature: FeatureSel::Face(face.id) }
}

/// The plate's one curved patch: the bore wall.
fn bore(state: &State) -> GeoSel {
    let e = model::find_by_name(&state.world, "plate").expect("plate");
    let f = model::features_of(&state.world, &e).expect("features");
    let p = model::patches(&f).first().map(|p| p.id).expect("the bore wall patch");
    GeoSel { entity: "plate".into(), feature: FeatureSel::Patch(p) }
}

fn take(h: &mut Harness<'static, State>, g: GeoSel) {
    crate::measure_pick::take(h.state_mut(), g);
    h.run_steps(2);
}

fn shows(h: &Harness<'static, State>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn press_escape(h: &mut Harness<'static, State>) {
    h.input_mut().events.push(Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

#[test]
fn measure_reads_the_gap_of_two_parallel_faces() {
    let mut h = harness();
    arm(&mut h);
    let (t, b) = (flat_at(h.state(), TOP), flat_at(h.state(), 0.0));
    take(&mut h, t);
    take(&mut h, b);
    assert!(shows(&h, "gap 10.000 mm"), "the parallel-face gap; status {}", h.state().status);
    assert!(shows(&h, "tolerance not stated"), "an imported mesh claims no tolerance");
    assert!(h.state().pending.is_empty(), "Measure queues no command");
}

#[test]
fn measure_reads_a_hole_diameter_and_depth() {
    let mut h = harness();
    arm(&mut h);
    let w = bore(h.state());
    take(&mut h, w);
    assert!(shows(&h, "cylinder wall"), "status {}", h.state().status);
    assert!(shows(&h, "diameter 8.000 mm"), "the bore's diameter");
    assert!(shows(&h, "depth 10.000 mm"), "the bore's depth");
}

/// A viewport click on the bore wall, through the viewport's own route
/// (`feature_click::click`): the camera looks down into the hole at the
/// far wall's mid-depth, close enough that neither rim is within the
/// edge snap, so the click resolves the welded wall and reads it.
#[test]
fn a_click_on_the_bore_wall_reads_its_diameter() {
    let mut h = harness();
    arm(&mut h);
    let st = h.state_mut();
    st.viewport_rect = ([0.0, 0.0], [400.0, 400.0]);
    st.cam = crate::viewport::Camera { target: [CX - R, CY, TOP / 2.0], yaw: 0.0, pitch: 1.0, dist: 30.0, ..Default::default() };
    crate::feature_click::click(st, [200.0, 200.0], crate::interact::Mods::default());
    assert_eq!(st.handle_bar.measure.picks.len(), 1, "the click is taken; status {}", st.status);
    assert!(matches!(st.handle_bar.measure.picks[0].feature, FeatureSel::Patch(_)), "{:?}", st.handle_bar.measure.picks);
    h.run_steps(2);
    assert!(shows(&h, "diameter 8.000 mm"), "the bore's diameter; status {}", h.state().status);
    assert!(shows(&h, "depth 10.000 mm"), "the bore's depth");
}

#[test]
fn measure_rereads_after_a_change_and_drops_a_gone_pick() {
    let mut h = harness();
    arm(&mut h);
    let t = flat_at(h.state(), TOP);
    take(&mut h, t);
    assert!(shows(&h, "height Z 10.000 mm"));
    // The bar's own move: one MoveModelBy through the drain, as a drag does.
    h.state_mut().pending.push_back(CommandKind::MoveModelBy { name: "plate".into(), delta: [0.0, 0.0, 5.0] });
    h.run_steps(2);
    assert!(shows(&h, "height Z 15.000 mm"), "the reading follows the move");
    assert!(!shows(&h, "height Z 10.000 mm"), "no old number stays on show");
    h.state_mut().pending.push_back(CommandKind::DeleteByName("plate".into()));
    h.run_steps(2);
    assert!(shows(&h, "no longer in the model"), "a gone pick is said so");
    assert!(!shows(&h, "height Z 15.000 mm"), "and its reading goes");
    assert!(h.state().handle_bar.measure.picks.is_empty(), "the gone pick is dropped");
}

/// What a History step would change.
fn history_mark(st: &State) -> (Option<String>, bool, bool, bool, u64) {
    let hi = &st.history;
    (hi.top_label().map(str::to_owned), hi.can_undo(), hi.can_redo(), hi.is_dirty(), st.doc_version)
}

#[test]
fn measure_adds_no_history_step() {
    let mut h = harness();
    let before = history_mark(h.state());
    arm(&mut h);
    let (t, w) = (flat_at(h.state(), TOP), bore(h.state()));
    take(&mut h, t);
    take(&mut h, w);
    h.get_by_label(super::WORLD).click();
    h.run_steps(2);
    assert_eq!(h.state().handle_bar.measure.frame, camcraft_app::pick::measure::Frame::World);
    h.get_by_label(super::CLEAR).click();
    h.run_steps(2);
    assert!(h.state().handle_bar.measure.picks.is_empty(), "Clear drops the picks");
    h.get_by_label(super::CLOSE).click();
    h.run_steps(2);
    assert!(!crate::measure_pick::collecting(h.state()), "Close disarms");
    assert_eq!(history_mark(h.state()), before, "Measure adds no History step and bumps no version");
}

#[test]
fn escape_closes_measure_and_restores_the_pick_mode() {
    let mut h = harness();
    let before = history_mark(h.state());
    arm(&mut h);
    assert_eq!(h.state().geo_pick, GeoPick::Edge, "arming turns Model picking to features");
    // An open Display menu takes Escape first: the menu closes, Measure stays.
    h.state_mut().display_menu_open = true;
    h.run_steps(2);
    press_escape(&mut h);
    assert!(!h.state().display_menu_open, "Escape closes the open menu");
    assert!(crate::measure_pick::collecting(h.state()), "and leaves Measure armed");
    // A click on the frame switch must not keep Escape from the panel.
    h.get_by_label(super::WORLD).click();
    h.run_steps(2);
    press_escape(&mut h);
    assert!(!crate::measure_pick::collecting(h.state()), "the next Escape closes Measure");
    assert_eq!(h.state().geo_pick, GeoPick::Model, "the pick mode comes back");
    assert_eq!(history_mark(h.state()), before);
}

/// How often the panel read its lines (the `ui/measure.read` span) while
/// `n` frames were drawn.
fn reads_over(h: &mut Harness<'static, State>, n: usize) -> u32 {
    let ((), costs) = crate::frame_cost::record(|| h.run_steps(n));
    costs.iter().filter(|c| c.name == "ui/measure.read").map(|c| c.count).sum()
}

/// The readout cache (#2238): the first frame after a pick reads once,
/// still frames read nothing, and a changed input (the frame switch, then a
/// document change) reads once again.
#[test]
fn measure_readout_reads_once_and_not_on_a_still_frame() {
    let mut h = harness();
    arm(&mut h);
    let t = flat_at(h.state(), TOP);
    crate::measure_pick::take(h.state_mut(), t);
    assert_eq!(reads_over(&mut h, 3), 1, "a new pick reads once over three frames");
    assert_eq!(reads_over(&mut h, 3), 0, "still frames read nothing");
    crate::measure_pick::set_frame(h.state_mut(), camcraft_app::pick::measure::Frame::World);
    assert_eq!(reads_over(&mut h, 3), 1, "a new frame reads once");
    h.state_mut().pending.push_back(CommandKind::MoveModelBy { name: "plate".into(), delta: [0.0, 0.0, 5.0] });
    assert_eq!(reads_over(&mut h, 3), 1, "a document change reads once");
    assert!(shows(&h, "15.000 mm"), "and the new reading is on show");
}
