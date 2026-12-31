//! #7276: a 2D Contour that rides chains - a DXF sketch, a picked open run,
//! an open boundary - reads the stock the program ahead left, as #7205's
//! picked rings do, so its ladder has no level at Top Z that cuts only air.
//! Provenance: original synthetic block and sketches over our own commands.
//! Gate map: covers app::operation (generate, top_stock, contour_sketch,
//! contour_open), motion::machining2d (levels, contour_run_side).

use super::carried_stock_depths::{contour, faced, levels, prepared, run, stepped_block};
use super::*;
use camcraft_app::cl::Toolpath as ClPath;
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::geometry::feature;
use camcraft_app::operation::{AreaControls, ChainSide, FeatureSel, GeoSel, OpenBoundary};

/// The world of the issue: the stepped block under a 64 x 64 x 47 box,
/// faced to the boss top Z46 first (`Some(46.0)`) or left uncut (`None`).
fn world(faced_top: Option<f64>) -> (World, History) {
    match faced_top {
        Some(z) => faced(stepped_block(), z),
        None => prepared(stepped_block(), None),
    }
}

/// Top Z at the boss top, Bottom Z at the shoulder, stepdown 5: the old
/// ladder is Z46, Z41, Z36; with the top faced the level at Z46 is air.
fn boss_contour(side: Side) -> OpParams {
    let mut params = contour();
    if let OpParams::Contour { top_z, bottom_z, stepdown, side: s, .. } = &mut params {
        (*top_z, *bottom_z, *stepdown, *s) = (Height::fixed(46.0), Height::fixed(36.0), 5.0, side);
    }
    params
}

/// The first move under Top Z lands on the first cutting level.
fn assert_first_descent(path: &ClPath, what: &str) {
    let first = levels(path)[0];
    let down = path.moves.iter().find(|m| m.to.z < 46.0 - 1e-6).expect("a descent under Top Z");
    assert!((down.to.z - first).abs() < 1e-6, "{what}: the first move under Top Z goes to Z{first}: {down:?}");
}

/// A DXF of one closed square around the boss (-12..12) on layer `ring`
/// and one open line north of it (y = 20) on layer `line`.
fn sketch_world(faced_top: Option<f64>, tag: &str) -> (World, History) {
    let (world, mut history) = world(faced_top);
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nLWPOLYLINE\n8\nring\n90\n4\n70\n1\n10\n-12\n20\n-12\n10\n12\n20\n-12\n10\n12\n20\n12\n10\n-12\n20\n12\n\
               0\nLINE\n8\nline\n10\n-20\n20\n20\n11\n20\n21\n20\n\
               0\nENDSEC\n0\nEOF\n";
    let dir = std::env::temp_dir().join(format!("camcraft-7276-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("boss.dxf");
    std::fs::write(&path, dxf).expect("write dxf");
    let import = ImportDxf::new(&world, None, &path, &DxfOptions::default()).expect("import dxf");
    history.execute(&world, import);
    let _ = std::fs::remove_dir_all(&dir);
    (world, history)
}

fn sketch_chain(world: &World, layer: &str) -> SrcRef {
    let (_, sk) = camcraft_app::sketch::find(world, "boss").expect("the sketch");
    let chains = sk.data.chains().by_layer(layer);
    assert_eq!(chains.len(), 1, "one chain on {layer}");
    SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::SketchChain(chains[0].id()) }])
}

fn sketch_path(faced_top: Option<f64>, layer: &str) -> ClPath {
    let (world, mut history) = sketch_world(faced_top, layer);
    let source = sketch_chain(&world, layer);
    // An open sketch chain is a centreline: it takes Side Auto only.
    let side = if layer == "ring" { Side::Outside } else { Side::Auto };
    run(&world, &mut history, "Contour", source, boss_contour(side))
}

#[test]
fn a_closed_sketch_chain_after_facing_posts_no_level_at_top_z() {
    let path = sketch_path(Some(46.0), "ring");
    assert_eq!(levels(&path), vec![41.0, 36.0], "the faced top Z46 is an air level");
    assert_first_descent(&path, "closed sketch chain");
    assert_eq!(levels(&sketch_path(None, "ring")), vec![46.0, 41.0, 36.0], "stock over Top Z keeps its level");
}

#[test]
fn an_open_sketch_chain_after_facing_posts_no_level_at_top_z() {
    let path = sketch_path(Some(46.0), "line");
    assert_eq!(levels(&path), vec![41.0, 36.0], "the faced top Z46 is an air level");
    assert_first_descent(&path, "open sketch chain");
    assert_eq!(levels(&sketch_path(None, "line")), vec![46.0, 41.0, 36.0], "stock over Top Z keeps its level");
}

/// The boss's north rim edge at Z46 (y = 12), its own open chain.
fn boss_north_edge(world: &World) -> FeatureSel {
    let e = model::find_by_name(world, "part").expect("model");
    let f = model::features_of(world, &e).expect("features");
    feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| (q[2] - 46.0).abs() < 1e-9 && (q[1] - 12.0).abs() < 1e-9)
        })
        .map(|c| FeatureSel::Chain(c.id))
        .expect("the boss's north rim edge is its own open chain")
}

fn run_path(faced_top: Option<f64>) -> ClPath {
    let (world, mut history) = world(faced_top);
    let edge = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: boss_north_edge(&world) }]);
    run(&world, &mut history, "Contour", edge, boss_contour(Side::Auto))
}

#[test]
fn a_picked_open_run_after_facing_posts_no_level_at_top_z() {
    let path = run_path(Some(46.0));
    assert_eq!(levels(&path), vec![41.0, 36.0], "the faced top Z46 is an air level");
    assert_first_descent(&path, "open run");
    assert_eq!(levels(&run_path(None)), vec![46.0, 41.0, 36.0], "stock over Top Z keeps its level");
}

/// The boss top face under an open boundary on its north rim edge.
fn open_boundary_path(faced_top: Option<f64>) -> ClPath {
    let (world, mut history) = world(faced_top);
    let entity = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &entity).expect("features");
    let top = features
        .faces
        .iter()
        .find(|face| face.normal[2] > 0.99 && face.loops.iter().all(|l| l.verts.iter().filter_map(|&v| features.verts.get(v as usize)).all(|p| (p[2] - 46.0).abs() < 1e-8)))
        .expect("boss top face");
    let source = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(top.id) }]);
    let params = boss_contour(Side::Auto);
    // The operation stands in the program after the Face, so the program
    // ahead is read; it is generated again with the open boundary.
    run(&world, &mut history, "Contour", source.clone(), params.clone());
    let area = AreaControls {
        open: Some(OpenBoundary {
            picks: vec![GeoSel { entity: "part".into(), feature: boss_north_edge(&world) }],
            side: ChainSide::Outside,
        }),
        ..Default::default()
    };
    let op = Operation {
        tool: "EM-0600-4FL".into(),
        src: source,
        params,
        stamp: None,
        setup: None,
        area,
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let (path, _) = operation::generate(&world, &op, "Contour").expect("the open-boundary contour");
    path
}

#[test]
fn an_open_boundary_after_facing_posts_no_level_at_top_z() {
    let path = open_boundary_path(Some(46.0));
    assert!(path.notes.iter().any(|n| n.contains("rides the open boundary")), "{:?}", path.notes);
    assert_eq!(levels(&path), vec![41.0, 36.0], "the faced top Z46 is an air level");
    assert_first_descent(&path, "open boundary");
    assert_eq!(levels(&open_boundary_path(None)), vec![46.0, 41.0, 36.0], "stock over Top Z keeps its level");
}
