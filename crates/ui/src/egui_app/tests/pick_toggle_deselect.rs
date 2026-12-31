//! #6099: Geometry pick modifier-click toggle (Cmd on macOS, Ctrl elsewhere)
//! and Select all -> deselect one for faces, edges and holes. Each change is
//! one undo step, and keyboard / AccessKit users have an equal path.
//! Provenance: our own pick-law test over our own shell; no vendor material.
//! Gate map: covers ui::geo_pick_toggle, ui::feature_click, ui::hole_pick,
//! ui::egui_app::geo_page, ui::egui_app::holes_page, app::pick::feature_sel.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::drilling::Hole;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, GeoSel, KindInfo, OpType};

use super::*;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::hole_pick::PICK_HOLES;
use crate::interact::Mods;

const X0: f64 = 200.0;
const TOP: f64 = 10.0;

fn box_mesh() -> Mesh {
    let o = [[X0, 0.0], [X0 + 40.0, 0.0], [X0 + 40.0, 40.0], [X0, 40.0]];
    let p = |q: [f64; 2], z: f64| Point3::new(q[0], q[1], z);
    let mut t = Vec::new();
    for i in 1..o.len() - 1 {
        t.push(Triangle::new(p(o[0], TOP), p(o[i], TOP), p(o[i + 1], TOP)));
        t.push(Triangle::new(p(o[0], 0.0), p(o[i + 1], 0.0), p(o[i], 0.0)));
    }
    for i in 0..o.len() {
        let (a, b) = (o[i], o[(i + 1) % o.len()]);
        t.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, TOP)));
        t.push(Triangle::new(p(a, 0.0), p(b, TOP), p(a, TOP)));
    }
    Mesh::from_facets(t)
}

fn px_of(sh: &ShellUi, q: [f64; 3]) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = sh.state.viewport_rect;
    let (w, hgt) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&sh.state.cam.mvp(f64::from(w / hgt)), q).expect("on screen");
    [x0 + uv[0] * w, y0 + uv[1] * hgt]
}

fn op_harness(kind: OpType, mode: GeoPick) -> (Harness<'static, ShellUi>, String) {
    let mut h = shell_harness();
    let name = "Op2".to_owned();
    {
        let st = &mut h.state_mut().state;
        st.history.execute(&st.world, ImportModel::from_mesh("box_part", box_mesh()));
        let seed = model::find_by_name(&st.world, "Contour1")
            .and_then(|e| model::operation_of(&st.world, &e))
            .expect("seed op");
        st.pending.push_back(CommandKind::CreateOperation {
            name: name.clone(),
            tool: seed.tool.clone(),
            src: SrcRef::Stock,
            params: operation::retype_params(&seed.params, kind.ordinal()),
        });
        st.drain_actions();
        crate::actions::target(st, UiTarget::Operation(name.clone()));
    }
    h.run();
    let st = &mut h.state_mut().state;
    st.geo_pick = mode;
    let cam = crate::viewport::Camera::frame([X0 + 20.0, 20.0, 5.0], 60.0).toward([0.0, 0.0, 1.0]);
    st.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    h.run();
    (h, name)
}

fn picks(h: &Harness<'static, ShellUi>, name: &str) -> Vec<GeoSel> {
    let st = &h.state().state;
    let op = model::find_by_name(&st.world, name).expect("op");
    match model::operation_of(&st.world, &op).map(|o| o.src) {
        Some(SrcRef::Selection(items)) => items,
        _ => Vec::new(),
    }
}

fn click_world(h: &mut Harness<'static, ShellUi>, q: [f64; 3], mods: Mods) {
    let p = px_of(h.state(), q);
    let st = &mut h.state_mut().state;
    interact::pick_at(st, p, mods);
    st.drain_actions();
    h.run_steps(2);
}

fn undo(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    h.run_steps(2);
}

fn redo(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Redo);
    st.drain_actions();
    h.run_steps(2);
}

fn cmd() -> Mods {
    Mods { command: true, ..Default::default() }
}

/// Faces: Select all selects every face in one undo step; Cmd/Ctrl-click
/// removes one face in one undo step, Undo restores it, Redo removes it, and
/// Cmd/Ctrl-click adds it back. Removing the last face returns to Stock.
#[test]
fn faces_select_all_and_command_click_toggles_one_face_with_undo() {
    let (mut h, name) = op_harness(OpType::Face, GeoPick::Face);
    // The kit segments are taller than the radio line was: the button may
    // sit under the fold of the pane, so bring it in first (#6302).
    h.get_by_label("Select all").scroll_to_me();
    h.run();
    h.get_by_label("Select all").click();
    h.run_steps(2);
    let all = picks(&h, &name);
    assert!(all.len() >= 2, "Select all picks the horizontal faces: {all:?} / {}", h.state().state.status);

    let top = [X0 + 20.0, 20.0, TOP];
    click_world(&mut h, top, cmd());
    let after_remove = picks(&h, &name);
    assert_eq!(after_remove.len(), all.len() - 1, "Cmd/Ctrl-click removes one face: {}", h.state().state.status);

    undo(&mut h);
    assert_eq!(picks(&h, &name), all, "one Undo restores the removed face");
    redo(&mut h);
    assert_eq!(picks(&h, &name), after_remove, "one Redo removes it again");

    click_world(&mut h, top, cmd());
    assert_eq!(picks(&h, &name).len(), all.len(), "Cmd/Ctrl-click adds the face back");

    // Plain click picks one face, then Cmd/Ctrl-click removes the last item -> Stock.
    click_world(&mut h, top, Mods::default());
    assert_eq!(picks(&h, &name).len(), 1);
    click_world(&mut h, top, cmd());
    assert!(picks(&h, &name).is_empty(), "removing the last face falls back to Stock");
    undo(&mut h);
    assert_eq!(picks(&h, &name).len(), 1, "one Undo restores the last face");
}

/// Edges: Select all selects every edge run in one undo step; Cmd/Ctrl-click
/// removes one edge in one undo step, Undo restores it, and Cmd/Ctrl-click
/// adds it back.
#[test]
fn edges_select_all_and_command_click_toggles_one_edge_with_undo() {
    let (mut h, name) = op_harness(OpType::Contour, GeoPick::Edge);
    // The kit segments are taller than the radio line was: the button may
    // sit under the fold of the pane, so bring it in first (#6302).
    h.get_by_label("Select all").scroll_to_me();
    h.run();
    h.get_by_label("Select all").click();
    h.run_steps(2);
    let all = picks(&h, &name);
    assert!(all.len() >= 12, "Select all picks every edge run: {all:?}");

    let edge_mid = [X0 + 20.0, 0.0, TOP];
    click_world(&mut h, edge_mid, cmd());
    let after_remove = picks(&h, &name);
    assert_eq!(after_remove.len(), all.len() - 1, "Cmd/Ctrl-click removes one edge: {}", h.state().state.status);

    undo(&mut h);
    assert_eq!(picks(&h, &name), all, "one Undo restores the removed edge");
    redo(&mut h);
    assert_eq!(picks(&h, &name), after_remove, "one Redo removes it again");

    click_world(&mut h, edge_mid, cmd());
    assert_eq!(picks(&h, &name).len(), all.len(), "Cmd/Ctrl-click adds the edge back");
}

/// Keyboard / AccessKit equal path for faces and edges: focus + Enter on
/// "Select all", then focus + Enter on a chip's "×" remove button removes one
/// item in one undo step.
#[test]
fn keyboard_accesskit_select_all_and_remove_one_face_and_edge() {
    for (kind, mode) in [(OpType::Face, GeoPick::Face), (OpType::Contour, GeoPick::Edge)] {
        let (mut h, name) = op_harness(kind, mode);
        h.get_by_label("Select all").focus();
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let all = picks(&h, &name);
        assert!(all.len() >= 2, "{mode:?}: Enter on Select all picks items: {all:?} / {}", h.state().state.status);

        let first_x = h.query_all_by_label("×").next().expect("chip remove button");
        first_x.focus();
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let after = picks(&h, &name);
        assert_eq!(after.len(), all.len() - 1, "{mode:?}: Enter on chip × removes one item");

        undo(&mut h);
        assert_eq!(picks(&h, &name), all, "{mode:?}: one Undo restores the item");
    }
}

fn hole_op_harness(label: &str) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    {
        let st = &mut sh.state;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/fig8.step");
        st.pending.push_back(CommandKind::ImportFile(path));
        st.settle();
        for (name, tool) in camcraft_app::tools::catalog() {
            st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
        }
        let idx = KindInfo::ALL.iter().position(|k| k.label == label).expect("kind");
        let info = &KindInfo::ALL[idx];
        let tool = camcraft_app::operation::tool_gate::fitting_tools(&st.world, info)
            .last()
            .cloned()
            .expect("tool");
        let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), idx);
        if let OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } =
            &mut params
        {
            holes.clear();
        }
        let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity("fig8".into()), params).expect("op");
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
    h
}

fn stored_holes(st: &State) -> Vec<Hole> {
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    match op.params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => Vec::new(),
    }
}

/// Holes (Drill, Bore, Thread): Detect holes (select all), then modifier-click
/// on one hole removes it in one undo step, Undo restores it, and modifier-click
/// adds it back.
#[test]
fn holes_detect_all_and_command_click_removes_one_with_undo() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = hole_op_harness(label);
        h.get_by_label("Detect holes").scroll_to_me();
        h.run_steps(2);
        h.get_by_label("Detect holes").click();
        h.run_steps(3);
        let all = stored_holes(&h.state().state);
        assert!(all.len() > 1, "{label}: Detect holes finds all holes: {all:?}");

        h.get_by_label(PICK_HOLES).scroll_to_me();
        h.run_steps(2);
        h.get_by_label(PICK_HOLES).click();
        h.run_steps(2);

        let target = all[0];
        let wall = [target.xy.x, target.xy.y + target.radius, 0.5 * (target.entry_z + target.floor_z)];
        let cam = crate::viewport::Camera::frame(wall, 2.0 * target.radius + 10.0).toward([0.0, -0.5, 0.866]);
        h.state_mut().state.cam = crate::viewport::Camera {
            projection: crate::viewport::ProjectionMode::Orthographic,
            ..cam
        };
        h.run_steps(2);

        click_world(&mut h, wall, cmd());
        let after = stored_holes(&h.state().state);
        assert_eq!(after.len(), all.len() - 1, "{label}: Cmd/Ctrl-click removes one hole: {}", h.state().state.status);
        assert!(h.state().state.status.contains("removed"), "{label}: {}", h.state().state.status);

        undo(&mut h);
        assert_eq!(stored_holes(&h.state().state).len(), all.len(), "{label}: one Undo restores the hole");
        redo(&mut h);
        assert_eq!(stored_holes(&h.state().state).len(), after.len(), "{label}: one Redo removes it again");

        click_world(&mut h, wall, cmd());
        assert_eq!(stored_holes(&h.state().state).len(), all.len(), "{label}: Cmd/Ctrl-click adds the hole back");
    }
}

/// Keyboard / AccessKit equal path for holes (Drill, Bore, Thread): focus +
/// Enter on "Detect holes", then focus + Enter on "Remove 1" removes that one
/// hole in one undo step, and Undo restores it.
#[test]
fn keyboard_accesskit_detect_holes_and_remove_one_with_undo() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = hole_op_harness(label);
        h.get_by_label("Detect holes").scroll_to_me();
        h.run_steps(2);
        h.get_by_label("Detect holes").focus();
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let all = stored_holes(&h.state().state);
        assert!(all.len() > 1, "{label}: Enter on Detect holes lists all holes: {all:?}");

        h.get_by_label("Remove 1").scroll_to_me();
        h.run_steps(2);
        h.get_by_label("Remove 1").focus();
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let after = stored_holes(&h.state().state);
        assert_eq!(after.len(), all.len() - 1, "{label}: Enter on Remove 1 removes one hole");

        undo(&mut h);
        assert_eq!(stored_holes(&h.state().state).len(), all.len(), "{label}: one Undo restores the hole");
    }
}

/// #6302: each "Click selects" option writes its own pick mode, and no
/// pick leaves a different mode on.
#[test]
fn each_click_selects_option_writes_its_own_pick_mode() {
    let (mut h, _name) = op_harness(OpType::Face, GeoPick::Face);
    for (label, mode) in [("Edges", GeoPick::Edge), ("Vertices", GeoPick::Vertex), ("Models", GeoPick::Model), ("Faces", GeoPick::Face)] {
        h.pick_choice("Click selects", label);
        assert_eq!(h.state().state.geo_pick, mode, "{label}");
    }
}
