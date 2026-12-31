//! #6918: the Tilted plane (3+2) group's "Pick a face", through the real
//! shell. On a 40 x 40 x 20 block turned 30 degrees about X, the button
//! arms the pick; a viewport click on the block's top face writes Tool axis
//! A and B into the page draft so the tool stands along that face's
//! outward normal, leaves the Plane origin and the world as they were, and
//! shows the plane and the tool direction in the viewport. Apply is one
//! undo step and one Undo takes it back. With the tilt off, a click is
//! refused by name and changes nothing.
//! Provenance: our own pick test over our own shell; no vendor material
//! consulted.
//! Gate map: covers ui::tilt_face_pick, ui::egui_app::tilt_pick_row,
//! ui::feature_click, ui::pick_collectors.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, MoveModel};
use camcraft_app::geometry::{Point3, cube, quat_from_euler, quat_rotate_point, transform_point};
use camcraft_app::operation::{KindInfo, Tilt};
use camcraft_app::schema::Location;

use super::*;
use crate::egui_app::op_tabs::SEC_HEIGHTS;
use crate::egui_app::tilt_pick_row::{PICK, STOP};
use crate::interact::Mods;

const ORIGIN: [f64; 3] = [3.0, -4.0, 5.0];

fn pose() -> Location {
    Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(30f64.to_radians(), 0.0, 0.0) }
}

/// The top face's outward normal and centre, as the document holds the block.
fn top() -> ([f64; 3], [f64; 3]) {
    let n = quat_rotate_point(pose().rot, Point3::new(0.0, 0.0, 1.0));
    let c = transform_point(Point3::new(20.0, 20.0, 20.0), pose().pos, pose().rot);
    ([n.x, n.y, n.z], [c.x, c.y, c.z])
}

fn tilt_of(params: &OpParams) -> Option<Tilt> {
    params.tilt()
}

fn stored(st: &State) -> Option<Tilt> {
    model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).and_then(|o| o.params.tilt())
}

/// The turned block, a Face operation "Op" on it with a tilt at
/// [`ORIGIN`] and a stale B of 15 degrees (the pick must overwrite it), open on its Heights tab, and the camera on the top face.
fn opened() -> Harness<'static, ShellUi> {
    opened_at(1440.0)
}

fn opened_at(width: f32) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    {
        let st = &mut sh.state;
        st.history.execute(&st.world, ImportModel::from_mesh("block", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 20.0))));
        st.history.execute(&st.world, MoveModel::new(&st.world, "block", pose()).expect("turn the block"));
        for (name, tool) in camcraft_app::tools::catalog() {
            st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
        }
        let kind = KindInfo::ALL.iter().position(|k| k.label == "Face").expect("Face");
        let info = &KindInfo::ALL[kind];
        let tool = camcraft_app::operation::tool_gate::fitting_tools(&st.world, info).last().cloned().expect("a tool");
        let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), kind);
        if let Some(slot) = params.tilt_slot() {
            *slot = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 15.0, origin: ORIGIN });
        }
        let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity("block".into()), params).expect("operation");
        st.history.execute(&st.world, op);
        crate::actions::target(st, UiTarget::Operation("Op".into()));
        st.op_tab = SEC_HEIGHTS;
        st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
        st.properties_shown = true;
        st.panels_open.properties = true;
        let (n, c) = top();
        let cam = crate::viewport::Camera::frame(c, 60.0).toward(n);
        st.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    }
    let mut h = Harness::builder().with_size(Vec2::new(width, 1000.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(2);
    h.get_by_label(label).click();
    h.run_steps(2);
}

/// The pixel of the world point `q`.
fn pixel(h: &Harness<'static, ShellUi>, q: [f64; 3]) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let (w, hgt) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&h.state().state.cam.mvp(f64::from(w / hgt)), q).expect("on screen");
    [x0 + uv[0] * w, y0 + uv[1] * hgt]
}

/// One viewport click at world point `q` through `interact::pick_at`.
fn click_at(h: &mut Harness<'static, ShellUi>, q: [f64; 3]) {
    let at = pixel(h, q);
    let st = &mut h.state_mut().state;
    interact::pick_at(st, at, Mods::default());
    st.drain_actions();
    h.run_steps(2);
}

#[test]
fn a_picked_face_sets_a_and_b_in_the_draft_and_apply_is_one_undo_step() {
    let mut h = opened();
    press(&mut h, PICK);
    assert!(crate::tilt_face_pick::collecting(&h.state().state), "armed: {}", h.state().state.status);
    assert_eq!(h.state().state.geo_pick, GeoPick::Face, "arming sets Face mode");
    let done = h.state().state.history.done_len();
    let (n, c) = top();
    click_at(&mut h, c);
    let st = &h.state().state;
    let t = tilt_of(&st.op_ui.params).expect("the draft keeps its tilt");
    let axis = t.frame().expect("a frame").axis;
    assert!(axis.iter().zip(&n).all(|(a, b)| (a - b).abs() < 1e-8), "the tool stands along {axis:?}, the face looks along {n:?}: {}", st.status);
    assert!((t.a_deg - 30.0).abs() < 1e-6 && t.b_deg == 0.0, "A {} B {}", t.a_deg, t.b_deg);
    assert_eq!(t.origin, ORIGIN, "the pick does not move the Plane origin");
    assert!(!crate::tilt_face_pick::collecting(st), "a taken face ends the collecting");
    assert_eq!(st.history.done_len(), done, "a pick is a draft edit, not a command");
    assert_eq!(stored(st).map(|t| (t.a_deg, t.b_deg)), Some((0.0, 15.0)), "the world waits for Apply");
    assert!(!crate::tilt_face_pick::segments(st, 1.6).is_empty(), "the plane and the tool direction are drawn");
    let report = crate::tilt_face_pick::report(st);
    assert!(report.iter().any(|l| l.starts_with("Picked: ")), "{report:?}");
    assert!(report.iter().any(|l| l.contains("does not move the origin")), "{report:?}");
    h.get_by_label(PICK).scroll_to_me();
    h.run_steps(2);
    assert!(h.query_by_label(STOP).is_none(), "the button reads Pick a face again");

    press(&mut h, "Apply");
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), done + 1, "the pick and Apply are one undo step");
    assert_eq!(stored(st), tilt_of(&st.op_ui.params), "Apply stores the picked letters");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(stored(&h.state().state).map(|t| (t.a_deg, t.b_deg, t.origin)), Some((0.0, 15.0, ORIGIN)), "one Undo takes the pick back");
}

#[test]
fn with_the_tilt_off_a_click_is_refused_by_name_and_changes_nothing() {
    let mut h = opened();
    press(&mut h, PICK);
    {
        let st = &mut h.state_mut().state;
        if let Some(slot) = st.op_ui.params.tilt_slot() {
            *slot = None;
        }
    }
    // The click comes before the next frame: the row of the pick is still on
    // the screen.
    let (_, c) = top();
    let at = pixel(&h, c);
    interact::pick_at(&mut h.state_mut().state, at, Mods::default());
    let st = &h.state().state;
    assert!(st.status.contains("Tilted plane (3+2) is off"), "{}", st.status);
    assert_eq!(tilt_of(&st.op_ui.params), None, "the draft stays off");
    assert!(crate::tilt_face_pick::collecting(st), "the pick stays armed for a valid face");
    assert!(crate::tilt_face_pick::report(st).iter().any(|l| l.starts_with("Not taken: ")));
    assert!(crate::tilt_face_pick::segments(st, 1.6).is_empty(), "nothing is previewed");

    // The next frame has no such row, and the pick ends with it (#9162).
    h.run_steps(2);
    let st = &h.state().state;
    assert!(!crate::tilt_face_pick::collecting(st), "{}", st.status);
    assert_eq!(tilt_of(&st.op_ui.params), None, "the draft stays off");
}

/// The PR's screenshots (run by hand, `#[ignore]`): the Heights tab with
/// the new row, then the same after a click on the top face, with the
/// preview, through the guide rig. The PNGs go to the folder
/// `CAMCRAFT_6918_SHOTS_OUT`.
#[ignore = "screenshot capture for #6918, run by hand with CAMCRAFT_6918_SHOTS_OUT set"]
#[test]
fn render_tilt_face_pick_evidence_6918() {
    let out = std::env::var_os("CAMCRAFT_6918_SHOTS_OUT").map(std::path::PathBuf::from).expect("CAMCRAFT_6918_SHOTS_OUT names the folder");
    std::fs::create_dir_all(&out).expect("the folder");
    let _gpu = crate::headless_gpu::gpu_guard();
    let mut h = opened_at(1280.0);
    let (n, c) = top();
    let side = crate::viewport::Camera::frame([20.0, 10.0, 25.0], 90.0).toward([0.9, -1.4, 0.8]);
    let shot = |h: &mut Harness<'static, ShellUi>, file: &str| {
        h.get_by_label("Tool axis A").scroll_to_me();
        h.run_steps(2);
        let png = super::guide_images::paint_and_capture(h);
        std::fs::write(out.join(file), png).expect("the PNG is written");
    };
    h.state_mut().state.cam = side;
    shot(&mut h, "after-row.png");
    press(&mut h, PICK);
    let cam = crate::viewport::Camera::frame(c, 60.0).toward(n);
    h.state_mut().state.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    h.run_steps(2);
    click_at(&mut h, c);
    assert!(crate::tilt_face_pick::live(&h.state().state).is_some_and(|d| d.taken.is_some()), "{}", h.state().state.status);
    h.state_mut().state.cam = side;
    shot(&mut h, "after-picked.png");
}
