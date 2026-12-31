//! Cached sketch chamfers have no permission to bevel a kept part (#4649).
//! Gate map: covers app::stock_sim (breaks, plan), app::posting_sim,
//! app::operation (chamfer_sketch, kept_rejudge), app::posting.
//! Provenance: synthetic rectangle and sharp box over the existing program sim.

use super::*;
use camcraft_app::stock_sim::breaks::breaks_stock_edge;

fn cached_cut(picked: bool, tag: &str) -> (PathBuf, World, History) {
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, width, .. } = &mut params {
        *side = Side::Outside;
        *width = 1.0;
    }
    let (dir, world, mut history) = fixture(
        &format!("closed-chamfer-cached-{tag}-{picked}"), rectangle_dxf(), params,
    );
    if picked {
        let (_, sk) = sketch::find(&world, "rim").expect("profile");
        let chain = sk.data.chains().by_layer("rim")[0].id();
        run(&world, &mut history, camcraft_app::commands::SetOperationGeometry::new(
            &world, "Break", vec![GeoSel { entity: "rim".into(), feature: FeatureSel::SketchChain(chain) }],
        ), "pick closed chain");
    }
    generate(&world, &mut history);
    assert!(!post(&world).is_empty(), "stock-only control posts");
    (dir, world, history)
}

fn added_part_gouges(picked: bool) {
    let (dir, world, mut history) = cached_cut(picked, "added-part");
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let before = model::toolpath_of(&world, &entity).expect("cached path").path;
    history.execute(&world, ImportModel::from_mesh("body", cube(
        Point3::new(-20.0, -15.0, 0.0), Point3::new(20.0, 15.0, 10.0),
    )));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "no regeneration");
    assert_eq!(model::toolpath_of(&world, &entity).expect("cached path").path.moves, before.moves);
    let sim = simulate_document(&world).expect("program simulation");
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let message = posting::post_setup_unwritten(&world).expect_err("live post must refuse").to_string();
    eprintln!("picked={picked}: gouge_cells={}, max_gouge={}; post: {message}",
        sim.dev.gouge_cells, sim.dev.max_gouge);
    // The old live recheck already refuses. The simulation assertion below is
    // the regression: the drawn chain must not forgive a sharp model's bevel.
    assert!(message.contains("Break now cuts part 'body'"), "{message}");
    assert!(message.contains("stock-source chamfer breaks into a part"), "{message}");
    assert!(sim.dev.gouge_cells > 0, "a sketch grants no bevel credit: {:?}", sim.dev);
    assert!(message.contains("gouge: program cuts below the model"), "{message}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn cached_whole_profile_detects_part_added_on_its_walls() { added_part_gouges(false); }

#[test]
fn cached_picked_chain_detects_part_added_on_its_walls() { added_part_gouges(true); }

#[test]
fn unresolved_sketch_picks_never_regain_bevel_credit() {
    let (dir, world, _history) = cached_cut(true, "unresolved");
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let mut op = model::operation_of(&world, &entity).expect("operation");
    let SrcRef::Selection(picks) = &mut op.src else { panic!("picked source") };
    picks[0].entity = "missing-profile".into();
    assert!(breaks_stock_edge(&world, &op), "unresolved typed sketch picks carry no bevel permission");
    let SrcRef::Selection(picks) = &mut op.src else { panic!("picked source") };
    picks[0].feature = FeatureSel::SketchLayer("missing-layer".into());
    assert!(breaks_stock_edge(&world, &op), "unresolved typed layer picks carry no bevel permission");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
