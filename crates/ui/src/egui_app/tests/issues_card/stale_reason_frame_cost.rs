//! Frame-cost & correctness regression pins for #6629:
//! a stale 2D Contour with a finish sequence on a multi-edge selection (and
//! after undo) must rebuild neither `model::feature_digests` nor the cached
//! `stale_reason` on still frames, while refreshing on input changes and undo.

use super::*;

/// Rebuilds of the stale reason on the harness's `State`.
fn stale_reason_builds(h: &H) -> u64 {
    h.state().state.checks_cache.stale_reasons.builds()
}

fn toothed_plate(n_edges: usize) -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle {
        a: Point3::new(a[0], a[1], a[2]),
        b: Point3::new(b[0], b[1], b[2]),
        c: Point3::new(c[0], c[1], c[2]),
    };
    let mut ring = Vec::with_capacity(n_edges);
    for i in 0..n_edges {
        let a = std::f64::consts::TAU * (i as f64) / (n_edges as f64);
        let r = if i % 2 == 0 { 28.0 } else { 25.0 };
        ring.push((r * a.cos(), r * a.sin()));
    }
    let mut tris = Vec::new();
    let (z0, z1) = (0.0, 10.0);
    for i in 0..n_edges {
        let (x0, y0) = ring[i];
        let (x1, y1) = ring[(i + 1) % n_edges];
        tris.push(tri([0.0, 0.0, z1], [x0, y0, z1], [x1, y1, z1]));
        tris.push(tri([0.0, 0.0, z0], [x1, y1, z0], [x0, y0, z0]));
        tris.push(tri([x0, y0, z0], [x1, y1, z0], [x1, y1, z1]));
        tris.push(tri([x0, y0, z0], [x1, y1, z1], [x0, y0, z1]));
    }
    Mesh::from_facets(tris)
}

#[test]
fn stale_contour_finish_on_edge_chains_does_no_still_frame_rebuilds_across_undo() {
    use camcraft_app::commands::ImportModel;
    use camcraft_app::geometry::feature;
    use camcraft_app::machining2d::{ContourFinish, Lead, Side};
    use camcraft_app::operation::{self, GeoSel, Height, HeightReference, OpParams, OpType};
    use camcraft_app::tools::catalog;

    let mut h = super::pane_fold::harness();
    let mesh = toothed_plate(132);
    h.state_mut().state.land_import_for_test(
        "plate132.step".into(),
        ImportModel::from_mesh("plate132", mesh),
    );
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 0.0, shape: 0 });
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").unwrap().1;
    tool.flute_len = 40.0;
    h.state_mut().state.pending.push_back(CommandKind::AddTool {
        name: "EM-0600-4FL".into(),
        tool,
    });
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfSelection, 25.0);
        *retract_z = Height::of(HeightReference::TopOfSelection, 10.0);
        *top_z = Height::of(HeightReference::TopOfSelection, 0.0);
        *bottom_z = Height::of(HeightReference::BottomOfStock, 0.0);
        *stepdown = 10.0;
        *side = Side::Outside;
        *lead = Lead::None;
    }
    h.state_mut().state.pending.push_back(CommandKind::CreateOperation {
        name: "Contour1".into(),
        tool: "EM-0600-4FL".into(),
        src: SrcRef::Entity("plate132".into()),
        params,
    });
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.state_mut().state.pending.push_back(CommandKind::Select(Some("Contour1".into())));
    h.run_steps(4);

    let top_chains: Vec<GeoSel> = {
        let st = &h.state().state;
        let ent = model::find_by_name(&st.world, "plate132").expect("plate132");
        let feats = model::features_of(&st.world, &ent).expect("features");
        feature::edge_runs(&feats)
            .into_iter()
            .filter(|r| feature::chain_points(&feats, r).iter().all(|q| (q[2] - 10.0).abs() < 1e-6))
            .map(|r| GeoSel { entity: "plate132".into(), feature: FeatureSel::Chain(r.id) })
            .collect()
    };
    assert!(top_chains.len() >= 100, "expected >=100 top chains");

    // Switch geometry to 132 picked chains (making Contour1 stale), then add finish passes.
    h.state_mut().state.pending.push_back(CommandKind::SetOperationGeometry {
        name: "Contour1".into(),
        items: top_chains,
    });
    h.run_steps(3);
    open_card(&mut h);

    let (d0, b0) = (model::feature_digests(), stale_reason_builds(&h));
    h.run_steps(6);
    assert_eq!(model::feature_digests() - d0, 0, "still frames must run zero feature digests");
    assert_eq!(stale_reason_builds(&h) - b0, 0, "still frames must run zero stale_reason rebuilds");

    // Changing params must invalidate and rebuild stale_reason once, then 0 on still frames.
    let mut finish_params = model::find_by_name(&h.state().state.world, "Contour1")
        .and_then(|e| model::operation_of(&h.state().state.world, &e))
        .unwrap()
        .params;
    if let OpParams::Contour { finish, .. } = &mut finish_params {
        *finish = Some(ContourFinish { allowance: 1.0, passes: 2, spring_passes: 0 });
    }
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams {
        name: "Contour1".into(),
        params: finish_params,
    });
    let b1 = stale_reason_builds(&h);
    h.run_steps(2);
    assert!(stale_reason_builds(&h) > b1, "param edit must rebuild stale_reason");

    let (d2, b2) = (model::feature_digests(), stale_reason_builds(&h));
    h.run_steps(6);
    assert_eq!(model::feature_digests() - d2, 0);
    assert_eq!(stale_reason_builds(&h) - b2, 0);

    // Generate clears staleness, then Undo restores Stale and refreshes stale_reason once.
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(3);
    let b3 = stale_reason_builds(&h);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert!(stale_reason_builds(&h) > b3, "undo back to stale must refresh stale_reason");
    let stale_after_undo = rows_of(&h);
    assert!(
        stale_after_undo.iter().any(|r| r.level == Level::Stale && r.cause.contains("changed")),
        "expected stale row after undo, got: {stale_after_undo:?}"
    );

    let (d4, b4) = (model::feature_digests(), stale_reason_builds(&h));
    h.run_steps(6);
    assert_eq!(model::feature_digests() - d4, 0, "still frames after undo must run zero feature digests");
    assert_eq!(stale_reason_builds(&h) - b4, 0, "still frames after undo must run zero stale_reason rebuilds");
}
