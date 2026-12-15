//! Exact drawing changes invalidate sketch Chamfer caches without changing picks.
//! Gate map: covers app::operation (stamp, chamfer_sketch), app::commands
//! (ImportDxf, DeleteEntity), app::posting. Provenance: synthetic concentric
//! circles straddling the existing 199/200-chord sampling threshold.

use super::*;
use camcraft_app::commands::DeleteEntity;

const INNER: f64 = 4.012253527792003;
const OLD_OUTER: f64 = 4.012503517792004;
const NEW_OUTER: f64 = 4.012503537792004;

fn circle(layer: &str, radius: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n0\n20\n0\n40\n{radius:.15}\n")
}

fn drawing(radius: f64, picked: bool) -> String {
    let outer = circle("outer", radius);
    let inner = if picked { String::new() } else { circle("inner", INNER) };
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{outer}{inner}0\nENDSEC\n0\nEOF\n")
}

fn import(world: &World, history: &mut History, name: &str, text: &str) {
    run(world, history, ImportDxf::from_bytes(world, None, &format!("{name}.dxf"),
        text.as_bytes(), &DxfOptions::default()), "relative synthetic drawing");
}

fn chain(world: &World, profile: &str, layer: &str) -> (ChainId, usize) {
    let (_, sketch) = sketch::find(world, profile).expect("profile");
    let chains = sketch.data.chains().by_layer(layer);
    assert_eq!(chains.len(), 1, "one circle per layer");
    (chains[0].id(), chains[0].sample(0.01).len())
}

fn fixture(picked: bool) -> (World, History, String) {
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, SetStock::new(&world,
        StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default()), "stock");
    for name in [CHAMFER_TOOL, TOOL] {
        let tool = catalog().into_iter().find(|(entry, _)| *entry == name).expect("catalog tool").1;
        run(&world, &mut history, AddTool::new(&world, name, tool), "tool");
    }
    let profile = if picked { "outer" } else { "rim" }.to_owned();
    import(&world, &mut history, &profile, &drawing(OLD_OUTER, picked));
    let src = if picked {
        // Independent profiles reproduce the review's selected-source route.
        let inner = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", circle("inner", INNER));
        import(&world, &mut history, "inner", &inner);
        SrcRef::Selection(vec![
            GeoSel { entity: profile.clone(), feature: FeatureSel::SketchChain(chain(&world, &profile, "outer").0) },
            GeoSel { entity: "inner".into(), feature: FeatureSel::SketchChain(chain(&world, "inner", "inner").0) },
        ])
    } else {
        // A whole-profile source owns both circles in one drawing.
        SrcRef::Entity(profile.clone())
    };
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, .. } = &mut params { *side = Side::Outside; }
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL, src, params), "chamfer");
    run(&world, &mut history, GenerateOperation::new(&world, "Break"), "initial nested circles");
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let cache = model::toolpath_of(&world, &entity).expect("generated cache");
    assert!(!cache.path.moves.is_empty());
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
    // Existing Crossing findings may independently hold this very close pair.
    // This pin measures freshness, never suppresses or excuses those findings.
    eprintln!("picked={picked}: initial cache warnings {:?}", cache.warnings);
    (world, history, profile)
}

fn replace(world: &World, history: &mut History, profile: &str, radius: f64, picked: bool) {
    run(world, history, DeleteEntity::new(world, profile), "delete only the source drawing");
    import(world, history, profile, &drawing(radius, picked));
}

#[test]
fn same_name_circle_replacement_with_the_same_chain_id_stales_chamfer() {
    for picked in [false, true] {
        let (world, mut history, profile) = fixture(picked);
        let before = chain(&world, &profile, "outer");
        let signature = sketch::find(&world, &profile).expect("old drawing").1.data.primitive_signature();
        assert_eq!(before.1, 199, "old side of the real sampler threshold");
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let old_op = model::operation_of(&world, &entity).expect("operation");
        let old_cache = model::toolpath_of(&world, &entity).expect("cached path");
        replace(&world, &mut history, &profile, NEW_OUTER, picked);
        let after = chain(&world, &profile, "outer");
        assert_ne!(sketch::find(&world, &profile).expect("replacement drawing").1.data.primitive_signature(), signature);
        assert_eq!(before.0, after.0, "the pick's quantized identity is unchanged");
        assert_eq!(after.1, 200, "new exact radius changes the sampled topology");
        let op = model::operation_of(&world, &entity).expect("operation survived source replacement");
        assert_eq!(op, old_op, "no operation input or saved stamp was edited");
        let cache = model::toolpath_of(&world, &entity).expect("cache survived");
        assert_eq!(cache.path.moves, old_cache.path.moves);
        assert_eq!(cache.warnings, old_cache.warnings);
        let now = operation::current_stamp(&world, &op.tool, &op.src, &op.params,
            "Break", op.setup.as_deref()).expect("same-name drawing resolves");
        assert_ne!(Some(now), op.stamp, "exact drawing signature must move the stamp");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale);
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        let message = posting::post_setup_unwritten(&world).expect_err("changed drawing must hold the post");
        assert!(message.contains("Break: inputs moved since generation - regenerate before posting"), "{message}");
        let message = GenerateOperation::new(&world, "Break").err().expect("new sampled pair must refuse").to_string();
        assert!(message.contains("outer") && message.contains("inner")
            && message.contains("sampled boundaries conflict"), "{message}");
    }
}

#[test]
fn identical_same_name_drawing_reimport_keeps_the_chamfer_cache_current() {
    for picked in [false, true] {
        let (world, mut history, profile) = fixture(picked);
        let before = chain(&world, &profile, "outer");
        let signature = sketch::find(&world, &profile).expect("old drawing").1.data.primitive_signature();
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let op = model::operation_of(&world, &entity).expect("operation");
        let old_cache = model::toolpath_of(&world, &entity).expect("cache");
        replace(&world, &mut history, &profile, OLD_OUTER, picked);
        assert_eq!(chain(&world, &profile, "outer"), before);
        assert_eq!(sketch::find(&world, &profile).expect("same drawing").1.data.primitive_signature(), signature);
        assert_eq!(model::operation_of(&world, &entity).expect("operation"), op);
        assert_eq!(operation::current_stamp(&world, &op.tool, &op.src, &op.params,
            "Break", op.setup.as_deref()), op.stamp, "identical replacement changes no stamp input");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
        let cache = model::toolpath_of(&world, &entity).expect("cache");
        assert_eq!(cache.path.moves, old_cache.path.moves);
        assert_eq!(cache.warnings, old_cache.warnings);
    }
}

#[test]
fn exact_drawing_signature_term_leaves_the_contour_stamp_unchanged() {
    for picked in [false, true] {
        let (world, mut history, profile) = fixture(picked);
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let op = model::operation_of(&world, &entity).expect("operation");
        let params = stock_contour_params();
        let stamp = || operation::current_stamp(&world, TOOL, &op.src, &params, "Other", None)
            .expect("Contour input stamp");
        let before = stamp();
        let id = chain(&world, &profile, "outer").0;
        replace(&world, &mut history, &profile, NEW_OUTER, picked);
        assert_eq!(chain(&world, &profile, "outer").0, id);
        assert_eq!(stamp(), before, "only sketch Chamfer gains the exact primitive term");
    }
}
