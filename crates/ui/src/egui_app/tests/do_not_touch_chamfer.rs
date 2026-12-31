//! #5371: a 2D Chamfer's Geometry tab shows "Do not touch" ("Clearance"
//! and "Pick protected") under the Boundary note, with the Boundary
//! containment and offset controls still hidden; real viewport clicks add
//! a face and an edge row, and Apply saves only the protection.
//! Provenance: our own pick-route test over our own shell; no vendor
//! material consulted.
//! Gate map (M4.4): covers ui::egui_app::boundary, ui::boundary_draft.

use super::*;

/// A catalog chamfer mill on a 2D Chamfer off the stock beside a block,
/// open on its Geometry tab with "Pick protected" armed, the Top view on
/// the block.
fn armed_chamfer() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.set_size(egui::vec2(1440.0, 1400.0));
    {
        let st = &mut h.state_mut().state;
        let block = cube(Point3::new(X0, 0.0, 0.0), Point3::new(X0 + 30.0, 30.0, TOP));
        st.history.execute(&st.world, ImportModel::from_mesh("guard", block));
        let seed = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("seed op");
        let cone = camcraft_app::tools::catalog().into_iter().find(|(name, _)| *name == "CM-0600-90").expect("catalog chamfer mill").1;
        st.history.execute(&st.world, AddTool::new(&st.world, "Cone", cone).expect("add the chamfer mill"));
        let params = operation::retype_params(&seed.params, OpType::Chamfer2D.ordinal());
        st.pending.push_back(CommandKind::CreateOperation { name: "Chamfer9".into(), tool: "Cone".into(), src: SrcRef::Stock, params });
        st.drain_actions();
        let saved = model::find_by_name(&st.world, "Chamfer9").and_then(|e| model::operation_of(&st.world, &e));
        let saved = saved.unwrap_or_else(|| panic!("created 2D Chamfer: {}", st.status));
        assert_eq!(saved.params.kind(), OpType::Chamfer2D);
        crate::actions::target(st, UiTarget::Operation("Chamfer9".into()));
    }
    h.run_steps(3);
    // #6300: the group shows the state word; the reason is an Issues row.
    assert!(h.query_by_label(crate::egui_app::boundary::NOT_USED).is_none(), "no word about settings that nobody made");
    for hidden in ["Containment", "Inside boundary offset", "Outside boundary offset", "+ Pick a boundary"] {
        assert!(h.query_by_label(hidden).is_none(), "a 2D Chamfer hides '{hidden}'");
    }
    assert!(h.query_by_label("Clearance").is_some(), "a 2D Chamfer shows the Clearance");
    assert!(h.query_by_label_contains("is supported on").is_none(), "a 2D Chamfer takes Do not touch");
    h.get_by_label("Pick protected").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Pick protected").click();
    h.run_steps(2);
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch), "the group is armed");
    let st = &mut h.state_mut().state;
    let cam = crate::viewport::Camera::frame([X0 + 15.0, 15.0, TOP * 0.5], 60.0).toward([0.0, 0.0, 1.0]);
    st.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    h.run_steps(2);
    h
}

#[test]
fn chamfer_takes_a_protected_face_and_edge_by_viewport_click() {
    let mut h = armed_chamfer();
    assert_eq!(h.state().state.boundary_pick, Some(crate::state::BoundaryPick::DoNotTouch), "the next frame keeps it armed");
    let face = px_of(h.state(), [X0 + 15.0, 15.0, TOP]);
    click(&mut h, face);
    let picks = dnt(&h);
    assert_eq!(picks.len(), 1, "a face click adds one row: {picks:?} / {}", h.state().state.status);
    assert!(matches!(picks[0].feature, FeatureSel::Face(_)));
    let edge = px_of(h.state(), [X0 + 15.0, 0.0, TOP]);
    click(&mut h, edge);
    let picks = dnt(&h);
    assert_eq!(picks.len(), 2, "an edge click adds one row: {picks:?} / {}", h.state().state.status);
    assert!(matches!(picks[1].feature, FeatureSel::Chain(_)));
    h.get_by_label("Apply").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Apply").click();
    h.run_steps(2);
    let st = &h.state().state;
    let saved = model::find_by_name(&st.world, "Chamfer9").and_then(|e| model::operation_of(&st.world, &e)).expect("saved 2D Chamfer");
    assert_eq!(saved.area.do_not_touch.picks, picks, "Apply saves the protected rows");
    assert_eq!(saved.area, operation::AreaControls { do_not_touch: saved.area.do_not_touch.clone(), ..Default::default() });
}
