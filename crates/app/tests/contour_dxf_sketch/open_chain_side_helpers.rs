//! Shared synthetic open-side app fixtures (#4717).
//! Gate map: covers app::operation (contour_sketch_pick), app::project.
//! Provenance: existing DTO format and synthetic ASCII DXF geometry.

use super::*;

pub(super) fn sided_params(entity: &str, chain: ChainId, side: &str, reverse: bool) -> OpParams {
    let mut params = stock_contour_params();
    if let OpParams::Contour {
        chain_overrides, ..
    } = &mut params
    {
        *chain_overrides = vec![ChainOverride {
            entity: entity.into(),
            chain,
            side: Some(ChainSide::Outside),
            reverse,
        }];
    }
    let mut stored = project::params_to_json(&params);
    stored["contour"]["chain_overrides"][0]["side"] = json!(side);
    project::params_from_json(&stored).expect("the open-side DTO value must deserialize")
}

pub(super) fn source(entity: &str, chain: ChainId) -> SrcRef {
    SrcRef::Selection(vec![GeoSel {
        entity: entity.into(),
        feature: FeatureSel::SketchChain(chain),
    }])
}

pub(super) fn operation_for(
    entity: &str,
    chain: ChainId,
    tool: &str,
    params: OpParams,
) -> camcraft_app::schema::Operation {
    camcraft_app::schema::Operation {
        tool: tool.into(),
        src: source(entity, chain),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false, spindle_rpm: None,
    }
}

pub(super) fn label(world: &World, entity: &str, chain: ChainId) -> String {
    camcraft_app::pick::geo_label(
        world,
        &GeoSel {
            entity: entity.into(),
            feature: FeatureSel::SketchChain(chain),
        },
    )
}

pub(super) fn line_dxf(points: &[(f64, f64)]) -> String {
    let mut text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nedge\n90\n{}\n70\n0\n",
        points.len()
    );
    for (x, y) in points {
        text.push_str(&format!("10\n{x}\n20\n{y}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

pub(super) fn edge_world(tag: &str, points: &[(f64, f64)]) -> (PathBuf, World, History, ChainId) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    let at = Location {
        pos: camcraft_app::geometry::Point3::new(25.0, 0.0, 0.0),
        ..Default::default()
    };
    run(
        &world,
        &mut history,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 70.0,
                dy: 80.0,
                dz: 10.0,
            },
            at,
        ),
        "stock",
    );
    let tool = catalog()
        .into_iter()
        .find(|(name, _)| *name == "EM-1000-4FL")
        .expect("ten mm tool")
        .1;
    run(
        &world,
        &mut history,
        AddTool::new(&world, "EM-1000-4FL", tool),
        "tool",
    );
    let path = write_dxf(&dir, "edge.dxf", &line_dxf(points));
    run(
        &world,
        &mut history,
        ImportDxf::new(&world, None, &path, &DxfOptions::default()),
        "open DXF",
    );
    let (_, sketch) = sketch::find(&world, "edge").expect("edge sketch");
    let chain = sketch
        .data
        .chains()
        .all()
        .next()
        .expect("one open chain")
        .id();
    (dir, world, history, chain)
}
