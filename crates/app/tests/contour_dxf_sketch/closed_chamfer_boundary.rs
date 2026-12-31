//! Chamfer boundary edits retain the existing model-source refusal (#4649).
//! Gate map: covers app::operation (chamfer_sketch, boundary, generate),
//! app::posting.
//! Provenance: synthetic rectangles and existing picked-face boundary controls.

use super::*;
use camcraft_app::geometry::feature;
use camcraft_app::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary};

fn separate_rectangles_dxf() -> String {
    let mut text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n".to_owned();
    for (layer, left, right) in [("left-rim", -18, -6), ("right-rim", 6, 18)] {
        text.push_str(&format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{left}\n20\n-5\n10\n{right}\n20\n-5\n10\n{right}\n20\n5\n10\n{left}\n20\n5\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

fn top_pick(world: &World, name: &str, z: f64) -> GeoSel {
    let entity = model::find_by_name(world, name).expect("model");
    let features = model::features_of(world, &entity).expect("features");
    let face = features.faces.iter().filter(|face| face.normal[2] > 0.99).find(|face| {
        face.loops.iter().filter(|ring| ring.kind == feature::LoopKind::Outer).any(|ring| {
            !ring.verts.is_empty() && ring.verts.iter().all(|&v| {
                features.verts.get(v as usize).is_some_and(|point| (point[2] - z).abs() < 1e-6)
            })
        })
    }).expect("top face");
    GeoSel { entity: name.into(), feature: FeatureSel::Face(face.id) }
}

fn exclusion(world: &World, history: &mut History) -> AreaControls {
    // A geometry-only mask below the stock cannot collide with the ride.
    history.execute(world, ImportModel::from_mesh("clip-mask", cube(
        Point3::new(-20.0, -7.0, -2.0), Point3::new(-4.0, 7.0, -1.0),
    )));
    AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Exclude,
            shape: BoundaryShape::Picks(vec![top_pick(world, "clip-mask", -1.0)]) }],
        ..Default::default()
    }
}

fn assert_only_right(path: &camcraft_app::cl::Toolpath) {
    let feeds: Vec<_> = path.moves.iter().filter(|motion| motion.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty(), "surviving right chain must be machined");
    assert!(feeds.iter().all(|motion| motion.from.x > 0.0 && motion.to.x > 0.0), "an excluded left-chain feed remains");
}

fn model_control(tag: &str, side: Side) -> String {
    let text = separate_rectangles_dxf();
    let (dir, world, mut history) = fixture(tag, &text, chamfer_params());
    let area = exclusion(&world, &mut history);
    for (name, left, right) in [("left-solid", -18.0, -6.0), ("right-solid", 6.0, 18.0)] {
        history.execute(&world, ImportModel::from_mesh(name, cube(Point3::new(left, -5.0, 0.0), Point3::new(right, 5.0, 10.0))));
    }
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let mut op = model::operation_of(&world, &entity).expect("operation");
    op.src = SrcRef::Selection(vec![top_pick(&world, "left-solid", 10.0), top_pick(&world, "right-solid", 10.0)]);
    op.area = area;
    if let OpParams::Chamfer2D { side: s, minimum_cone_radius, .. } = &mut op.params { *s = side; *minimum_cone_radius = 0.6; }
    let refusal = operation::generate(&world, &op, "Boundary control")
        .expect_err("model chamfer must retain the default-Boundary-settings door").to_string();
    assert!(refusal.contains("cone") && refusal.contains("ride cannot be offset or clipped"), "{refusal}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
    refusal
}

#[test]
fn boundary_edits_match_model_chamfer_refusal_while_contour_keeps_survivor() {
    for side in [Side::Auto, Side::Outside] {
        let model_refusal = model_control(&format!("closed-chamfer-boundary-model-{side:?}"), side);
        let text = separate_rectangles_dxf();
        let mut params = chamfer_params();
        if let OpParams::Chamfer2D { side: s, minimum_cone_radius, .. } = &mut params { *s = side; *minimum_cone_radius = 0.6; }
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-boundary-{side:?}"), &text, params);
        let area = exclusion(&world, &mut history);
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let mut op = model::operation_of(&world, &entity).expect("operation");
        op.area = area;
        if side == Side::Auto {
            let tool = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("contour tool").1;
            run(&world, &mut history, AddTool::new(&world, TOOL, tool), "contour control tool");
            let mut contour = op.clone();
            contour.tool = TOOL.into();
            contour.params = stock_contour_params();
            let (path, warnings) = operation::generate(&world, &contour, "Contour control")
                .expect("existing Auto sketch contour keeps the surviving chain");
            assert!(!warnings.iter().any(|warning| warning.blocks_post()), "{warnings:?}");
            assert_only_right(&path);
        }
        let sketch_refusal = operation::generate(&world, &op, "Boundary control")
            .expect_err("sketch chamfer must retain the model-source Boundary-settings door").to_string();
        assert_eq!(sketch_refusal, model_refusal, "source kind must not weaken the cone Boundary door");
        assert!(model::toolpath_of(&world, &entity).is_none(), "a refused chamfer must not cache a partial path");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
