//! An armed pick in the view lives while the control that armed it is on the
//! screen (#9162). The cases here click in the view after the control went, and
//! read the document and the posted program; `walk` takes every pick of
//! `pick_collectors::ALL` over every door.
//! Gate map: covers ui::pick_home, ui::pick_collectors, ui::axis_pick,
//! ui::wcs_circle_pick and ui::boundary_draft.
//! Provenance: our own page law; no vendor material.

use camcraft_app::commands::{CreateOperation, ImportModel};
use camcraft_app::geometry::cylinder;
use camcraft_app::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary, FeatureSel, GeoSel};
use camcraft_app::{posting, setup};

use super::super::*;
use crate::interact::{self, Mods, queue_boundary_pick};
use crate::pick_collectors::{self, Collector};
use crate::state::{BoundaryPick, State};

type H = Harness<'static, ShellUi>;
type Way = (&'static str, fn(&mut H));

#[path = "armed_picks_said.rs"]
mod said;
#[path = "armed_picks_walk.rs"]
mod walk;

fn st(h: &mut H) -> &mut State {
    &mut h.state_mut().state
}

fn op(name: &str) -> UiTarget {
    UiTarget::Operation(name.into())
}

fn open(h: &mut H, target: UiTarget) {
    crate::actions::target(st(h), target);
    h.run_steps(3);
}

fn copy_contour(s: &mut State) {
    let e = model::find_by_name(&s.world, "Contour1").expect("Contour1");
    let first = model::operation_of(&s.world, &e).expect("op");
    let copy = CreateOperation::new(&s.world, "Contour2", &first.tool, first.src, first.params).expect("Contour2");
    s.history.execute(&s.world, copy);
    s.doc_version += 1;
}

/// Contour1 and Contour2, Setup1 (active) and Setup2, on the page of Contour1.
fn job() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    let s = st(&mut h);
    for _ in 0..2 {
        s.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    s.pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
    h.run_steps(3);
    copy_contour(st(&mut h));
    open(&mut h, op("Contour1"));
    h
}

fn zero(s: &State, name: &str) -> [f64; 3] {
    let e = setup::wcs_entity(&s.world, Some(name)).expect("a work zero");
    let p = model::transform_of(&s.world, &e).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn px(s: &State, at: [f64; 3]) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = s.viewport_rect;
    let (w, h) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&s.cam.mvp(f64::from(w / h)), at).expect("on the screen");
    [x0 + uv[0] * w, y0 + uv[1] * h]
}

/// The middle of the chord of the top rim of the boss that is nearest the eye.
fn rim(s: &State) -> [f32; 2] {
    let e = s.cam.eye();
    let far = |q: &[f64; 3]| (0..3).map(|i| (q[i] - e[i]).powi(2)).sum::<f64>();
    let mid = (0..48)
        .map(|i| {
            let a = std::f64::consts::TAU * (f64::from(i) + 0.5) / 48.0;
            let r = 10.0 * (std::f64::consts::PI / 48.0).cos();
            [r * a.cos(), r * a.sin(), 30.0]
        })
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .expect("a rim");
    px(s, mid)
}

/// The two setups with their work zeros, the boss, and Contour1 generated.
fn two_zeros() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    let s = st(&mut h);
    s.machines_pane.user_dir = Some(None);
    s.history.execute(&s.world, ImportModel::from_mesh("boss", cylinder(20.0, 30.0, 48)));
    s.doc_version += 1;
    for _ in 0..2 {
        s.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.run_steps(3);
    for (name, x) in [("Setup2", 7.0), ("Setup1", 1.0)] {
        let s = st(&mut h);
        s.pending.push_back(CommandKind::ActivateSetup(Some(name.into())));
        s.pending.push_back(CommandKind::SetWcs { pos: [x, 2.0, 30.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        h.run_steps(3);
    }
    st(&mut h).pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(3);
    h
}

const GONE: &str = "The pick of the work zero ended: its page does not draw its button now.";
const ZEROS: ([f64; 3], [f64; 3]) = ([1.0, 2.0, 30.0], [7.0, 2.0, 30.0]);

fn zeros(h: &H) -> ([f64; 3], [f64; 3]) {
    (zero(&h.state().state, "Setup1"), zero(&h.state().state, "Setup2"))
}

fn program(h: &H) -> Result<String, String> {
    posting::post_setup_unwritten(&h.state().state.world).map(|p| p.program)
}

/// Press "Pick a circular edge", or tick "Pick markers in viewport", on the page.
fn arm_zero(h: &mut H, circle: bool) {
    open(h, UiTarget::Wcs);
    st(h).wcs_ui.anchor_source = if circle { 2 } else { 0 };
    h.run_steps(2);
    let label = if circle { "Pick a circular edge" } else { "Pick markers in viewport" };
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
    assert!(zero_armed(h), "{label}");
}

fn zero_armed(h: &H) -> bool {
    h.state().state.wcs_ui.pick_circle || h.state().state.wcs_ui.pick_anchor
}

/// The whole part in the view, and where the pick takes its rim or its centre.
fn aim(h: &mut H, circle: bool) -> [f32; 2] {
    let s = st(h);
    s.hidden_paths.push("Contour1".into());
    s.pending.push_back(CommandKind::FrameAll);
    h.run_steps(3);
    if circle { rim(&h.state().state) } else { px(&h.state().state, [0.0, 0.0, 30.0]) }
}

/// The two picks of the Origin page, armed by their own controls. When the
/// page does not draw the control any more, a click moves no work zero, and the
/// posted program is the one of before.
#[test]
fn a_pick_of_the_origin_moves_no_work_zero_when_its_control_is_gone() {
    let doors: [Way; 8] = [
        ("an operation", |h| open(h, op("Contour1"))),
        ("the Stock page", |h| open(h, UiTarget::Stock)),
        ("Close", |h| st(h).close_property_editor()),
        ("another setup", |h| st(h).pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())))),
        ("Properties closed", |h| super::super::menu_acts::pick_panel(h, "Properties")),
        ("AI Chat in front", |h| super::super::menu_acts::pick_panel(h, "AI Chat")),
        ("Work zero folded", |h| {
            h.get_by_label("Work zero group").click();
            h.run_steps(3);
        }),
        ("the start page", |h| crate::egui_app::home::open(st(h))),
    ];
    for circle in [true, false] {
        for (what, door) in doors {
            let mut h = two_zeros();
            let before = program(&h).expect("the job posts");
            arm_zero(&mut h, circle);
            door(&mut h);
            h.run_steps(3);
            let said = h.state().state.status.to_string();
            assert!(!zero_armed(&h), "circle {circle}, {what}: still armed");
            // The line of the act itself stays.
            let want = if what == "another setup" { "setup Setup2 active" } else { GONE };
            assert_eq!(said, want, "circle {circle}, {what}");
            let at = aim(&mut h, circle);
            interact::pick_at(st(&mut h), at, Mods::default());
            h.run_steps(3);
            assert_eq!(zeros(&h), ZEROS, "circle {circle}, {what}: {}", h.state().state.status);
            st(&mut h).pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
            h.run_steps(3);
            assert_eq!(program(&h).as_ref(), Ok(&before), "circle {circle}, {what}");
        }
    }
}

/// On its page the pick works. The path stays current: the post reads the work
/// zero that stands. One undo gives the old one back, and the program with it. A
/// move in Z moves the depths, so the path is then out of date.
#[test]
fn a_pick_of_the_origin_on_its_page_and_what_the_post_does_after_it() {
    for circle in [true, false] {
        let mut h = two_zeros();
        let before = program(&h).expect("the job posts");
        arm_zero(&mut h, circle);
        let at = aim(&mut h, circle);
        assert!(zero_armed(&h), "circle {circle}: another look at the part keeps it");
        interact::pick_at(st(&mut h), at, Mods::default());
        h.run_steps(3);
        let (one, two) = zeros(&h);
        assert!(one.iter().zip([0.0, 0.0, 30.0]).all(|(a, b)| (a - b).abs() < 1e-5), "circle {circle}: {one:?} {}", h.state().state.status);
        assert_eq!(two, ZEROS.1);
        assert_ne!(program(&h).expect("it posts without a new Generate"), before);
        st(&mut h).pending.push_back(CommandKind::Undo);
        h.run_steps(3);
        assert_eq!((zeros(&h), program(&h)), (ZEROS, Ok(before.clone())), "circle {circle}: one undo");
        st(&mut h).pending.push_back(CommandKind::SetWcs { pos: [1.0, 2.0, 25.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        h.run_steps(3);
        let why = program(&h).expect_err("the path is out of date");
        assert!(why.contains("inputs moved since generation"), "{why}");
        st(&mut h).pending.push_back(CommandKind::Undo);
        h.run_steps(3);
        assert_eq!(program(&h), Ok(before), "circle {circle}");
    }
}

/// A project opened into the untouched new tab, with a Setup1 of its own: the
/// tab and the page are the same, the document is not.
#[test]
fn a_pick_of_the_origin_does_not_go_into_an_opened_project() {
    for (circle, frames) in [(true, 0), (true, 4), (false, 0), (false, 4)] {
        let mut h = two_zeros();
        let text = camcraft_app::project::save_text(&h.state().state.world).expect("saved");
        st(&mut h).pending.push_back(CommandKind::NewDocument);
        h.run_steps(4);
        open(&mut h, UiTarget::Wcs);
        let s = st(&mut h);
        s.wcs_ui.anchor_source = if circle { 2 } else { 0 };
        if circle { Collector::WcsCircle } else { Collector::WcsAnchor }.arm_as_its_button(s);
        let tab = s.document_id();
        s.adopt_loaded_document(camcraft_app::project::load_document_text(&text).expect("it loads"));
        h.run_steps(frames);
        assert_eq!(zeros(&h), ZEROS);
        let at = if circle { rim(&h.state().state) } else { px(&h.state().state, [0.0, 0.0, 30.0]) };
        interact::pick_at(st(&mut h), at, Mods::default());
        h.run_steps(3);
        assert_eq!(zeros(&h), ZEROS, "circle {circle}, {frames} frames, the same tab {}: {}", h.state().state.document_id() == tab, h.state().state.status);
        assert!(!zero_armed(&h));
    }
}

/// A command that is in the queue before the click changes the setup: the click
/// was for Setup1, so it places nothing in Setup2.
#[test]
fn a_click_after_a_queued_change_of_the_setup_places_nothing() {
    for circle in [true, false] {
        let mut h = two_zeros();
        arm_zero(&mut h, circle);
        let at = aim(&mut h, circle);
        st(&mut h).pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
        interact::pick_at(st(&mut h), at, Mods::default());
        st(&mut h).drain_actions();
        assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
        assert_eq!(zeros(&h), ZEROS, "circle {circle}: {}", h.state().state.status);
        h.run_steps(4);
        assert!(!zero_armed(&h));
        assert!(h.state().state.status.contains("The work zero did not move"), "it stays to be read: {}", h.state().state.status);
    }
}

/// A click before the next frame, after the page was left.
#[test]
fn a_click_right_after_the_page_was_left_moves_no_work_zero() {
    for pick in [Collector::WcsCircle, Collector::WcsAnchor] {
        let mut h = job();
        open(&mut h, UiTarget::Wcs);
        let s = st(&mut h);
        pick.arm_as_its_button(s);
        crate::actions::target(s, op("Contour1"));
        let ([x0, y0], [x1, y1]) = s.viewport_rect;
        interact::pick_at(s, [(x0 + x1) / 2.0, (y0 + y1) / 2.0], Mods::default());
        assert!(!pick.armed(s), "{pick:?} took the click: {}", s.status);
        assert!(!s.pending.iter().any(|c| matches!(c, CommandKind::PickedZero { .. })), "{pick:?}");
    }
}

/// The Boundary pick of Contour1 does not write into a boundary of Contour2,
/// with the Boundary group open on both.
#[test]
fn a_boundary_pick_does_not_write_into_another_operation() {
    let mut h = shell_harness();
    h.run_steps(2);
    copy_contour(st(&mut h));
    let e = model::find_by_name(&h.state().state.world, "Contour1").expect("Contour1");
    let SrcRef::Selection(items) = model::operation_of(&h.state().state.world, &e).expect("op").src else { panic!("a selection") };
    let face = items[0].clone();
    for name in ["Contour2", "Contour1"] {
        open(&mut h, op(name));
        let include = ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Picks(vec![face.clone()]) };
        st(&mut h).op_ui.area = AreaControls { extra: vec![include], ..Default::default() };
        st(&mut h).apply_operation_params(name);
        h.run_steps(3);
    }
    let s = st(&mut h);
    s.op_groups.show_only(camcraft_app::operation::OpType::Contour, crate::egui_app::op_tabs::SEC_GEO);
    s.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    h.run_steps(3);
    if !h.state().state.boundary_view.shown {
        h.get_by_label("Boundary").scroll_to_me();
        h.run_steps(3);
        h.get_by_label("Boundary").click();
        h.run_steps(3);
    }
    pick_collectors::arm_boundary(st(&mut h), BoundaryPick::Extra(0));
    h.run_steps(3);
    assert_eq!(h.state().state.boundary_pick, Some(BoundaryPick::Extra(0)), "it collects on its page");
    open(&mut h, op("Contour2"));
    assert!(h.state().state.boundary_view.shown, "the group is open here too");
    let was = h.state().state.op_ui.area.clone();
    assert_eq!(was.extra.len(), 1);
    let FeatureSel::Face(n) = face.feature else { panic!("{face:?}") };
    let other = GeoSel { feature: FeatureSel::Face(u64::from(n == 0)), ..face };
    queue_boundary_pick(st(&mut h), other, Mods::default());
    let s = &h.state().state;
    assert_eq!((&s.op_ui.area, s.boundary_pick), (&was, None), "{}", s.status);
}
