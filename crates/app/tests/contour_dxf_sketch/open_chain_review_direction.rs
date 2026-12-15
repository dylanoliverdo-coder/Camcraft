//! Authored open-chain direction regression pins (#4717).
//! Gate map: app::operation (contour_sketch, stamp), app::project, app::stock_sim.
//! Provenance: synthetic directed LINE entities and the public project format.

use super::*;

#[path = "open_chain_review_import_order.rs"]
mod import_order;

pub(super) type Line2 = ((f64, f64), (f64, f64));

pub(super) fn entity_lines(lines: &[Line2]) -> String {
    let mut text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n".to_owned();
    for ((x, y), (u, v)) in lines {
        text.push_str(&format!("0\nLINE\n8\nedge\n10\n{x}\n20\n{y}\n11\n{u}\n21\n{v}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

pub(super) fn replace_drawing(world: &World, text: &str) {
    let parsed = ImportDxf::from_bytes(world, None, "replacement.dxf", text.as_bytes(),
        &DxfOptions::default()).expect("parse replacement drawing");
    let (entity, old) = sketch::find(world, "edge").expect("profile");
    entity.entity_view(world).set(camcraft_app::schema::Sketch {
        data: std::sync::Arc::new(parsed.data().clone()), ..old
    });
}

/// `edge_world` stands its stock at X25, and a drawing lies relative to the
/// stock's face. Place the drawing so its own coordinates are world ones,
/// where these tests put their guards, cuts and stock probes.
pub(super) fn placed_world(tag: &str, points: &[(f64, f64)]) -> (PathBuf, World, History, ChainId) {
    let (dir, world, history, chain) = edge_world(tag, points);
    let (entity, _) = sketch::find(&world, "edge").expect("edge sketch");
    model::set_transform(&world, &entity, Location {
        pos: camcraft_app::geometry::Point3::new(-25.0, 0.0, 0.0), ..Default::default()
    });
    let shown = operation::chains_of(&world, &operation_for("edge", chain, TOOL, stock_contour_params()));
    assert_eq!(shown.len(), 1, "the starting chain must resolve");
    for (x, y) in [points[0], points[points.len() - 1]] {
        assert!(shown[0].iter().any(|p| (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6),
            "the drawing must stand on world coordinates ({x}, {y}): {shown:?}");
    }
    (dir, world, history, chain)
}

pub(super) fn four_mm_tool(world: &World, history: &mut History) {
    let tool = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("tool").1;
    run(world, history, AddTool::new(world, TOOL, tool), "four mm tool");
}

fn assert_y(world: &World, name: &str, y: f64) {
    let entity = model::find_by_name(world, name).expect("operation");
    let op = model::operation_of(world, &entity).expect("operation");
    let preview = operation::chains_of(world, &op);
    assert_eq!(preview.len(), 1);
    assert!(preview[0].len() >= 2);
    assert!(preview[0].iter().all(|point| (point.y - y).abs() < 1e-6), "{preview:?}");
    let path = cached_path(world, name);
    let feeds: Vec<_> = path.moves.iter().filter(|motion| motion.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter().all(|motion| (motion.from.y - y).abs() < 1e-6
        && (motion.to.y - y).abs() < 1e-6), "expected Y{y}: {feeds:?}");
}

#[test]
fn authored_line_endpoints_choose_opposite_sides_and_survive_reopen_and_reverse() {
    for westbound in [false, true] {
        for reverse in [false, true] {
            let (dir, world, mut history, _) = edge_world(
                &format!("review-authored-{westbound}-{reverse}"), &[(0.0, 10.0), (50.0, 10.0)]);
            four_mm_tool(&world, &mut history);
            let endpoints = if westbound { ((50.0, 10.0), (0.0, 10.0)) }
                else { ((0.0, 10.0), (50.0, 10.0)) };
            let authored = entity_lines(&[endpoints]);
            let file = write_dxf(&dir, "authored-line.dxf", &authored);
            replace_drawing(&world, &std::fs::read_to_string(file).expect("read endpoint-only fixture"));
            let (_, profile) = sketch::find(&world, "edge").expect("profile");
            let chain = profile.data.chains().all().next().expect("chain").id();
            let mut params = sided_params("edge", chain, "left", reverse);
            if let OpParams::Contour { stock_to_leave, .. } = &mut params { *stock_to_leave = 0.5; }
            run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
                source("edge", chain), params), "create");
            run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate");
            let expected_y = 10.0 + if westbound ^ reverse { -2.5 } else { 2.5 };
            assert_y(&world, "Cut", expected_y);
            let sim = simulate_document(&world).expect("simulate directed side");
            let band: Vec<_> = sim.surface.verts.iter().filter(|p| p.x > 10.0 && p.x < 40.0
                && p.y > 11.0 && p.y < 14.0).collect();
            assert!(!band.is_empty());
            if westbound ^ reverse {
                assert!(band.iter().all(|p| (p.z - 10.0).abs() < 0.2), "opposite side must survive");
            } else {
                assert!(band.iter().any(|p| (p.z - 8.0).abs() < 0.2), "opposite orientation is a removal control");
            }
            let file = dir.join("directed.camproj");
            project::save(&world, &file).expect("save");
            let fresh = new_world();
            project::load(&fresh, &file).expect("reopen");
            assert_y(&fresh, "Cut", expected_y);
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn direction_only_replacement_keeps_chain_id_and_centerline_but_stales_sided_path() {
    let (dir, world, mut history, _) = edge_world("review-direction-replace", &[(0.0, 10.0), (50.0, 10.0)]);
    replace_drawing(&world, &entity_lines(&[((0.0, 10.0), (50.0, 10.0))]));
    let chain = sketch::find(&world, "edge").expect("profile").1.data.chains().all().next().expect("chain").id();
    for (name, params) in [("Plain", stock_contour_params()),
        ("Cut", sided_params("edge", chain, "left", false))] {
        run(&world, &mut history, CreateOperation::new(&world, name, "EM-1000-4FL", source("edge", chain), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, name), "generate");
    }
    let plain = cached_path(&world, "Plain").moves;
    let plain_before = model::operation_of(&world,
        &model::find_by_name(&world, "Plain").expect("plain")).expect("plain operation").stamp;
    replace_drawing(&world, &entity_lines(&[((50.0, 10.0), (0.0, 10.0))]));
    assert_eq!(sketch::find(&world, "edge").expect("profile").1.data.chains().all().next().expect("chain").id(), chain);
    let cut = model::find_by_name(&world, "Cut").expect("cut");
    assert_eq!(operation::status_of(&world, &cut), OpStatus::Stale, "authored direction changes sided motion");
    let plain_entity = model::find_by_name(&world, "Plain").expect("plain");
    let plain_op = model::operation_of(&world, &plain_entity).expect("plain operation");
    assert_eq!(operation::status_of(&world, &plain_entity), OpStatus::Ok,
        "orientation-only replacement must not stale the unchanged centerline cache");
    assert_eq!(plain_op.stamp, plain_before, "the saved centerline stamp stays unchanged");
    assert_eq!(cached_path(&world, "Plain").moves, plain);
    assert_eq!(operation::generate(&world, &plain_op, "plain").expect("legacy centerline").0.moves, plain);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mixed_entity_directions_follow_first_primitive_in_import_order() {
    let (dir, world, mut history, _) = edge_world("review-mixed-authored", &[(0.0, 10.0), (50.0, 10.0)]);
    four_mm_tool(&world, &mut history);
    // First imported primitive points west, while the second points east. The connected
    // walk must therefore be westbound even though canonical endpoint order is east.
    replace_drawing(&world, &entity_lines(&[((25.0, 10.0), (0.0, 10.0)), ((25.0, 10.0), (50.0, 10.0))]));
    let chain = sketch::find(&world, "edge").expect("profile").1.data.chains().all().next().expect("chain").id();
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, source("edge", chain),
        sided_params("edge", chain, "left", false)), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate");
    assert_y(&world, "Cut", 8.0);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn a_tiny_joined_gap_keeps_a_nonempty_sided_ride_and_preview() {
    let (dir, world, mut history, _) = edge_world("review-tiny-joined-gap", &[(0.0, 0.0), (20.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[
        ((0.0, 0.0), (10.0, 0.0)), ((10.0 + 5e-7, 0.0), (20.0, 0.0)),
    ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().collect();
    assert_eq!(chains.len(), 1, "join tolerance connects both primitive endpoints");
    let sampled = chains[0].sample(0.005);
    assert!(sampled.windows(2).any(|points| {
        let length = (points[1].x - points[0].x).hypot(points[1].y - points[0].y);
        length > 1e-9 && length < 1e-6
    }), "the fixture must retain its genuine tiny sampled segment: {sampled:?}");
    let chain = chains[0].id();
    let op = operation_for("edge", chain, TOOL, sided_params("edge", chain, "left", false));
    let preview = operation::chains_of(&world, &op);
    assert_eq!(preview.len(), 1);
    assert!(preview[0].len() >= 2);
    let (path, _) = operation::generate(&world, &op, "Tiny joined-gap control").expect("tiny joined segment is not a retrace");
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter().all(|m| (m.from.y - 2.0).abs() < 1e-6 && (m.to.y - 2.0).abs() < 1e-6));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mcp_drawn_endpoints_keep_canonical_rows_and_choose_the_intended_absolute_side() {
    let east = "0\nLINE\n8\nopen\n10\n20\n20\n10\n11\n100\n21\n10\n";
    let west = "0\nLINE\n8\nopen\n10\n100\n20\n10\n11\n20\n21\n10\n";
    let mut canonical = None;
    for westbound in [false, true] {
        let (dir, mut server, _) = mcp_fixture(&format!("review-mcp-drawn-{westbound}"), 0.5);
        let text = if westbound { plate_dxf().replace(east, west) } else { plate_dxf().to_owned() };
        assert!(text.contains(if westbound { west } else { east }), "fixture must contain the intended LINE direction");
        let file = write_dxf(&dir, "authored.dxf", &text);
        mcp_ok(&mut server, "import_dxf", json!({ "path": file.to_string_lossy() }));
        let features = mcp_ok(&mut server, "list_features", json!({ "model": "authored" }));
        let chains = features["chains"].as_array().expect("listed chains");
        let open = chains.iter().find(|row| row["layer"] == json!("open")
            && row["closed"] == json!(false)).expect("listed open LINE");
        let row = (open["id"].clone(), open["start"].clone(), open["end"].clone());
        if let Some(expected) = &canonical {
            assert_eq!(&row, expected, "endpoint order must not change canonical identity or legacy start/end rows");
        } else { canonical = Some(row); }
        assert_eq!(open["start"][0].as_f64(), Some(20.0));
        assert_eq!(open["end"][0].as_f64(), Some(100.0));
        let drawn_start = open.get("drawn_start").expect("list_features must expose authored start independently of canonical start");
        let drawn_end = open.get("drawn_end").expect("list_features must expose authored end independently of canonical end");
        assert_eq!(drawn_start, &open[if westbound { "end" } else { "start" }]);
        assert_eq!(drawn_end, &open[if westbound { "start" } else { "end" }]);
        let closed: Vec<_> = chains.iter().filter(|row| row["closed"] == json!(true)).collect();
        assert!(!closed.is_empty(), "null-field closed-chain control must have chains");
        for closed in closed {
            assert!(closed.get("drawn_start").is_some_and(Value::is_null), "closed chain has no authored open start: {closed}");
            assert!(closed.get("drawn_end").is_some_and(Value::is_null), "closed chain has no authored open end: {closed}");
        }
        let dx = drawn_end[0].as_f64().expect("drawn end X")
            - drawn_start[0].as_f64().expect("drawn start X");
        let dy = drawn_end[1].as_f64().expect("drawn end Y")
            - drawn_start[1].as_f64().expect("drawn start Y");
        assert!(dx.abs() > 79.9 && dy.abs() < 1e-6, "nonempty east/west authored vector");
        for reverse in [false, true] {
            // The client wants the cutter north of the horizontal wall. Choose
            // the physical side from the published drawn vector after Reverse,
            // rather than assuming canonical start/end is the drawn direction.
            let after_reverse_dx = if reverse { -dx } else { dx };
            let side = if after_reverse_dx > 0.0 { "left" } else { "right" };
            mcp_ok(&mut server, "set_operation_geometry", json!({ "operation": "Cut",
                "picks": [{ "model": "authored", "id": open["id"], "side": side, "reverse": reverse }] }));
            mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
            let world = save_mcp_world(&dir, &mut server);
            assert_y(&world, "Cut", 12.5);
            let path = cached_path(&world, "Cut");
            assert!(path.moves.iter().any(|motion| motion.kind == MoveKind::Feed
                && (motion.to.x - motion.from.x).abs() > 79.9), "each MCP case must emit a real main cut");
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
