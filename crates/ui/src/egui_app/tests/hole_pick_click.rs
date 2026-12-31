//! #6098: Pick holes through the viewport's own click route
//! (`interact::pick_at`), on the public STEP part `testdata/models/fig8.step`
//! (two round Z-axis holes). With the toolbar's "Click selects" on Models
//! (the default) an armed Pick holes must still take the click: one wall
//! click adds one hole, the next hole adds a second, for Drill and for
//! Thread. The second click of a double-click does not take the hole out
//! again, and a click on the part's top face is refused by name.
//! Provenance: our own pick-route test over our own shell; no vendor
//! material consulted.
//! Gate map: covers ui::interact, ui::feature_click, ui::hole_pick.

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::drilling::Hole;
use camcraft_app::operation::KindInfo;

use super::super::*;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::hole_pick::PICK_HOLES;
use crate::interact::Mods;

const PART: &str = "fig8";

fn kind(label: &str) -> usize {
    KindInfo::ALL.iter().position(|k| k.label == label).expect("the kind")
}

/// The fig8 part, a `label` operation "Op" on it with an empty hole list,
/// open on its Geometry tab with Pick holes armed, the toolbar on Models.
fn armed(label: &str) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    {
        let st = &mut sh.state;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/fig8.step");
        st.pending.push_back(CommandKind::ImportFile(path));
        st.settle();
        for (name, tool) in camcraft_app::tools::catalog() {
            st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
        }
        let info = &KindInfo::ALL[kind(label)];
        let tool = camcraft_app::operation::tool_gate::fitting_tools(&st.world, info).last().cloned().expect("a tool for the kind");
        let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), kind(label));
        if let OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } = &mut params {
            holes.clear();
        }
        let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity(PART.into()), params).expect("operation");
        st.history.execute(&st.world, op);
        crate::actions::target(st, UiTarget::Operation("Op".into()));
        st.op_tab = SEC_GEO;
        st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
        st.properties_shown = true;
        st.panels_open.properties = true;
        st.geo_pick = GeoPick::Model;
    }
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 1000.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h.get_by_label(PICK_HOLES).scroll_to_me();
    h.run_steps(2);
    h.get_by_label(PICK_HOLES).click();
    h.run_steps(2);
    assert!(crate::hole_pick::collecting(&h.state().state), "{label}: Pick holes is armed: {}", h.state().state.status);
    assert_eq!(h.state().state.geo_pick, GeoPick::Model, "the toolbar stays on Models");
    h
}

fn recognised(st: &State) -> Vec<Hole> {
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    camcraft_app::operation::holes_of(&st.world, None, &op.src).expect("the part reads")
}

fn stored(st: &State) -> Vec<Hole> {
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    match op.params {
        OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => Vec::new(),
    }
}

/// Look at `q` from above, tilted toward -Y, in orthographic projection:
/// the far (+Y) wall of a hole shows through its mouth.
fn look_at(h: &mut Harness<'static, ShellUi>, q: [f64; 3], size: f64) {
    let cam = crate::viewport::Camera::frame(q, size).toward([0.0, -0.5, 0.866]);
    h.state_mut().state.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    h.run_steps(2);
}

/// One viewport click at world point `q` through `interact::pick_at`, then
/// the frames that drain what it queued.
fn click_at(h: &mut Harness<'static, ShellUi>, q: [f64; 3], mods: Mods) {
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let (w, hgt) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&h.state().state.cam.mvp(f64::from(w / hgt)), q).expect("on screen");
    let p = [x0 + uv[0] * w, y0 + uv[1] * hgt];
    let st = &mut h.state_mut().state;
    interact::pick_at(st, p, mods);
    st.drain_actions();
    h.run_steps(2);
}

/// A point half way down the far (+Y) wall of `hole`.
fn far_wall(hole: &Hole) -> [f64; 3] {
    [hole.xy.x, hole.xy.y + hole.radius, 0.5 * (hole.entry_z + hole.floor_z)]
}

fn same(a: &Hole, b: &Hole) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-6;
    near(a.xy.x, b.xy.x) && near(a.xy.y, b.xy.y) && near(a.radius, b.radius)
}

#[test]
fn drill_and_thread_take_one_and_several_holes_of_a_step_part_by_viewport_click_in_models_mode() {
    for label in ["Drill", "Thread"] {
        let mut h = armed(label);
        let found = recognised(&h.state().state);
        assert!(found.len() > 1, "{label}: fig8.step has several holes: {found:?}");
        for (i, hole) in found.iter().enumerate() {
            look_at(&mut h, far_wall(hole), 2.0 * hole.radius + 10.0);
            click_at(&mut h, far_wall(hole), Mods::default());
            let st = &h.state().state;
            let list = stored(st);
            assert_eq!(list.len(), i + 1, "{label}: a wall click adds one hole: {}", st.status);
            assert!(same(&list[i], hole), "{label}: the picked hole is the recognised one: {list:?}");
            assert!(st.status.contains("added"), "{label}: the status names the pick: {}", st.status);
            assert!(crate::hole_pick::collecting(st), "{label}: the pick stays armed for the next hole");
            assert_eq!(st.pane_target(), UiTarget::Operation("Op".into()), "{label}: the click did not select the model");
        }
    }
}

/// The second click of a double-click on the same wall leaves the hole in
/// the list: it does not toggle it out again.
#[test]
fn a_double_click_on_a_hole_wall_adds_it_once() {
    let mut h = armed("Drill");
    let hole = recognised(&h.state().state)[0];
    look_at(&mut h, far_wall(&hole), 2.0 * hole.radius + 10.0);
    click_at(&mut h, far_wall(&hole), Mods::default());
    click_at(&mut h, far_wall(&hole), Mods { double: true, ..Mods::default() });
    let st = &h.state().state;
    assert_eq!(stored(st).len(), 1, "the hole stays listed after the double-click: {}", st.status);
}

/// A click on the part's flat top face is no hole: refused by name, and the
/// list does not change.
#[test]
fn a_viewport_click_on_the_top_face_is_refused_by_name() {
    let mut h = armed("Thread");
    let hole = recognised(&h.state().state)[0];
    // Half way between the hole's mouth and the part's waist.
    let top = [hole.xy.x, hole.xy.y + hole.radius + 3.0, hole.entry_z];
    look_at(&mut h, top, 2.0 * hole.radius + 10.0);
    click_at(&mut h, top, Mods::default());
    let st = &h.state().state;
    assert!(stored(st).is_empty(), "a refusal changes nothing: {}", st.status);
    assert!(st.status.contains("on no round Z-axis hole"), "the refusal names why: {}", st.status);
}

/// A hole picked by a viewport click is one undo step: undo takes it out,
/// redo puts the same hole back.
#[test]
fn undo_and_redo_of_a_hole_picked_by_viewport_click() {
    let mut h = armed("Drill");
    let hole = recognised(&h.state().state)[0];
    look_at(&mut h, far_wall(&hole), 2.0 * hole.radius + 10.0);
    click_at(&mut h, far_wall(&hole), Mods::default());
    assert_eq!(stored(&h.state().state).len(), 1, "the click adds the hole: {}", h.state().state.status);
    let st = &mut h.state_mut().state;
    st.history.undo(&st.world);
    assert!(stored(&h.state().state).is_empty(), "undo takes the picked hole out");
    let st = &mut h.state_mut().state;
    st.history.redo(&st.world);
    let list = stored(&h.state().state);
    assert!(list.len() == 1 && same(&list[0], &hole), "redo puts the same hole back: {list:?}");
}

/// Stop picking holes gives the click back to the toolbar's Models mode:
/// a wall click selects the model again and adds no hole.
#[test]
fn after_stop_picking_a_click_in_models_mode_selects_the_model() {
    let mut h = armed("Thread");
    h.get_by_label(crate::hole_pick::STOP_PICKING).click();
    h.run_steps(2);
    assert!(!crate::hole_pick::collecting(&h.state().state), "Pick holes is off");
    let hole = recognised(&h.state().state)[0];
    look_at(&mut h, far_wall(&hole), 2.0 * hole.radius + 10.0);
    click_at(&mut h, far_wall(&hole), Mods::default());
    let st = &h.state().state;
    assert!(stored(st).is_empty(), "no hole is added: {}", st.status);
    assert!(st.status.contains(&format!("selected {PART}")), "the click selects the model: {}", st.status);
}
