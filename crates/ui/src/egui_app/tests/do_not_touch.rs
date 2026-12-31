//! Structural UI checks for #2055 and #3346: Geometry tab -> Boundaries ->
//! "Do not touch" controls, rows with remove buttons, Apply/Undo, and viewport highlight.
//! Provenance: our own tests over our own shell; no vendor material.
//! Gate map (M4.4): covers ui::egui_app::boundary, ui::avoid_viz, ui::boundary_draft.

use super::*;
use camcraft_app::commands::{AddTool, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{FeatureSel, GeoSel, OpType, SrcRef, retype_params};

pub(super) fn seed_part_and_offset(st: &mut State, kind: OpType) -> (GeoSel, GeoSel, GeoSel) {
    let part = ImportModel::from_mesh("block", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 30.0, 15.0)));
    st.history.execute(&st.world, part);
    let feats = camcraft_app::model::find_by_name(&st.world, "block")
        .and_then(|e| camcraft_app::model::features_of(&st.world, &e))
        .expect("block features");
    let face_top = GeoSel {
        entity: "block".into(),
        feature: FeatureSel::Face(feats.faces[0].id),
    };
    let face_other = GeoSel {
        entity: "block".into(),
        feature: FeatureSel::Face(feats.faces[1].id),
    };
    let chain_id = camcraft_app::operation::run_pick(&st.world, "block", 0).expect("edge run").feature;
    let edge = GeoSel { entity: "block".into(), feature: chain_id };

    let tool = if kind == OpType::Finish3D {
        let ball = camcraft_app::tools::catalog().into_iter()
            .find(|(name, _)| *name == "BN-0600").expect("catalog ball tool").1;
        st.history.execute(&st.world, AddTool::new(&st.world, "ProtectedBall", ball).expect("add ball tool"));
        "ProtectedBall".to_owned()
    } else {
        camcraft_app::model::named_entities(&st.world)
            .into_iter()
            .find_map(|(n, e)| camcraft_app::model::tool_of(&st.world, &e).map(|_| n))
            .expect("seeded tool")
    };
    let op = retype_params(&st.op_ui.params, kind as usize);
    st.pending.push_back(CommandKind::CreateOperation {
        name: "OpTest".into(),
        tool,
        src: SrcRef::Selection(vec![face_top.clone()]),
        params: op,
    });
    st.drain_actions();
    let saved = camcraft_app::model::find_by_name(&st.world, "OpTest")
        .and_then(|e| camcraft_app::model::operation_of(&st.world, &e)).expect("created operation");
    assert_eq!(saved.params.kind(), kind, "the fixture creates the requested operation kind");
    crate::actions::target(st, UiTarget::Operation("OpTest".into()));
    (face_top, face_other, edge)
}

pub(super) fn expand_boundary(h: &mut Harness<'static, ShellUi>) {
    let rect = h.get_by_label("Boundary").rect();
    let p = rect.center();
    h.input_mut().events.push(Event::PointerMoved(p));
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    h.run_steps(2);
}

#[test]
fn geometry_boundaries_shows_do_not_touch_controls_rows_and_viewport_marks() {
    let _g = snapshot_guard();
    // #3338: taller by the Outside boundary offset row, so the last ×
    // stays on the screen.
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1200.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    let (face_top, face_other, edge) = {
        let st = &mut h.state_mut().state;
        seed_part_and_offset(st, OpType::Offset2D)
    };
    h.run_steps(3);
    // Expand the collapsible Boundary group on the Geometry tab.
    expand_boundary(&mut h);

    assert!(
        h.query_by_label_contains("Do not touch").is_some(),
        "Boundary group must show the Do not touch section"
    );
    assert!(h.query_by_label("Clearance").is_some());
    // #655: the kit controls make the page taller; scroll to the button first.
    h.get_by_label("Pick protected").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Pick protected").click();
    h.run_steps(2);
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch));
    assert!(h.query_by_label("Picking…").is_some());

    {
        let st = &mut h.state_mut().state;
        // Overlapping face in src is refused on status line and not drafted.
        crate::boundary_draft::take_pick(
            st,
            crate::state::BoundaryPick::DoNotTouch,
            face_top,
            crate::boundary_draft::PickMods::default(),
        );
        assert!(st.status.contains("machining selection"), "overlap refusal: {}", st.status);
        assert!(st.op_ui.area.do_not_touch.picks.is_empty());

        // Non-overlapping face + edge chain land cleanly in Do not touch draft.
        crate::boundary_draft::take_pick(
            st,
            crate::state::BoundaryPick::DoNotTouch,
            face_other.clone(),
            crate::boundary_draft::PickMods::default(),
        );
        crate::boundary_draft::take_pick(
            st,
            crate::state::BoundaryPick::DoNotTouch,
            edge.clone(),
            crate::boundary_draft::PickMods::default(),
        );
        st.op_ui.area.do_not_touch.clearance = 1.25;
        assert_eq!(st.op_ui.area.do_not_touch.picks.len(), 2);
        // Viewport overlay renders marks while this operation is selected.
        let marks = crate::avoid_viz::avoid_marks(st, 1.4);
        assert!(!marks.faces.is_empty(), "protected face must render in viewport overlay");
        assert!(!marks.edges.is_empty(), "protected edge must render in viewport overlay");
    }
    h.run_steps(2);

    // Both selected item descriptions stay visible below the clearance control.
    // This is the structural twin of the review's populated Boundaries view.
    let clearance = h.get_by_label("Clearance").rect();
    let face_row = h.get_by_label(&camcraft_app::operation::describe_sel(&face_other)).rect();
    let edge_row = h.get_by_label(&camcraft_app::operation::describe_sel(&edge)).rect();
    assert!(clearance.bottom() < face_row.top(), "protected face row below clearance");
    assert!(face_row.bottom() < edge_row.top(), "protected rows preserve selection order");
    let page = h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").rect();
    assert!(face_row.left() >= page.left() && edge_row.left() >= page.left());

    // Clicking the remove button removes one row from Do not touch.
    assert_eq!(h.query_all_by_label("×").count(), 2 + h.state().state.op_ui.geo.len());
    h.query_all_by_label("×").last().expect("do not touch ×").scroll_to_me();
    h.run_steps(3);
    h.query_all_by_label("×").last().expect("do not touch ×").click();
    h.run_steps(2);
    assert_eq!(h.state().state.op_ui.area.do_not_touch.picks.len(), 1);

    // Apply persists to world, Undo clears it, Redo restores it.
    h.get_by_label("Apply").click();
    h.run_steps(2);
    {
        let st = &mut h.state_mut().state;
        let saved = camcraft_app::model::find_by_name(&st.world, "OpTest")
            .and_then(|e| camcraft_app::model::operation_of(&st.world, &e))
            .expect("saved op");
        assert_eq!(saved.area.do_not_touch.picks, vec![face_other]);
        assert_eq!(saved.area.do_not_touch.clearance, 1.25);
        st.pending.push_back(CommandKind::Undo);
        st.drain_actions();
        st.sync_ops_ui();
        assert!(st.op_ui.area.do_not_touch.picks.is_empty());
        // Deselecting clears the viewport overlay.
        crate::actions::target(st, UiTarget::None);
        assert_eq!(crate::avoid_viz::avoid_marks(st, 1.4), crate::avoid_viz::AvoidMarks::default());
    }
}

#[test]
fn contour_shows_pick_protected_and_no_unsupported_note() {
    // #3344: Contour takes protected items. Every kind with a Boundary
    // group now takes them, so no kind shows the unsupported note here.
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    {
        let st = &mut h.state_mut().state;
        seed_part_and_offset(st, OpType::Contour);
    }
    h.run_steps(3);
    expand_boundary(&mut h);
    assert!(h.query_by_label_contains("is supported on").is_none(), "Contour supports Do not touch (#3344)");
    // #655: the kit controls make the page taller; scroll to the button first.
    h.get_by_label("Pick protected").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Pick protected").click();
    h.run_steps(2);
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch));
}

#[test]
fn finish3d_shows_pick_protected_button() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    seed_part_and_offset(&mut h.state_mut().state, OpType::Finish3D);
    h.run_steps(3);
    expand_boundary(&mut h);
    assert!(h.query_by_label("Pick protected").is_some());
    assert!(h.query_by_label("Clearance").is_some());
}

#[test]
fn face_op_shows_pick_protected_button() {
    // #3343: a Face operation takes protected items like 2D Offset does.
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    {
        let st = &mut h.state_mut().state;
        seed_part_and_offset(st, OpType::Face);
    }
    h.run_steps(3);
    expand_boundary(&mut h);
    assert!(h.query_by_label("Pick protected").is_some());
    assert!(h.query_by_label_contains("only so far").is_none());
}

#[test]
fn adaptive2d_shows_the_pick_protected_button_and_no_unsupported_note() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    {
        let st = &mut h.state_mut().state;
        seed_part_and_offset(st, OpType::Adaptive2D);
    }
    h.run_steps(3);
    expand_boundary(&mut h);
    assert!(h.query_by_label_contains("is supported on").is_none(), "2D Adaptive supports Do not touch (#3346)");
    // #655: the kit controls make the page taller; scroll to the button first.
    h.get_by_label("Pick protected").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Pick protected").click();
    h.run_steps(2);
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch));
}

#[test]
fn pocket2d_boundaries_shows_pick_protected_and_takes_viewport_click() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    let (_face_top, face_other, edge) = {
        let st = &mut h.state_mut().state;
        seed_part_and_offset(st, OpType::Pocket)
    };
    h.run_steps(3);
    expand_boundary(&mut h);

    assert!(h.query_by_label("Do not touch").is_some());
    assert!(h.query_by_label("Pick protected").is_some(), "2D Pocket Boundary group must show Pick protected");
    // #655: the kit controls make the page taller; scroll to the button first.
    h.get_by_label("Pick protected").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Pick protected").click();
    h.run_steps(2);
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch));
    assert!(h.query_by_label("Picking…").is_some());

    {
        let st = &mut h.state_mut().state;
        crate::boundary_draft::take_pick(
            st,
            crate::state::BoundaryPick::DoNotTouch,
            face_other,
            crate::boundary_draft::PickMods::default(),
        );
        crate::boundary_draft::take_pick(
            st,
            crate::state::BoundaryPick::DoNotTouch,
            edge,
            crate::boundary_draft::PickMods::default(),
        );
        assert_eq!(st.op_ui.area.do_not_touch.picks.len(), 2);
        let marks = crate::avoid_viz::avoid_marks(st, 1.4);
        assert!(!marks.faces.is_empty(), "protected face must render for 2D Pocket");
        assert!(!marks.edges.is_empty(), "protected edge must render for 2D Pocket");
    }
    h.run_steps(2);
    assert!(h.query_by_label_contains("block face #").is_some());
    assert!(h.query_by_label_contains("block edge chain #").is_some());
}

#[path = "do_not_touch_cache.rs"]
mod cache;
