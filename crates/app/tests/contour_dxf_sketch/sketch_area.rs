//! 2D Pocket, Adaptive2D and Offset2D cut picked closed DXF chains and layers (#1867).
//! Gate map: covers app::operation (area_sketch, job, selection_memo, generate), app::commands (ImportDxf, MoveSketch).
//! Provenance: synthetic ASCII DXF fixtures and planar geometry.

use super::*;

use camcraft_app::commands::MoveSketch;

/// A rectangle as (min x, min y, max x, max y), in mm.
type Rect = (f64, f64, f64, f64);

/// The 60 x 40 mm outer rectangle, set 20 mm off the stock edge.
const OUTER: Rect = (20.0, 20.0, 80.0, 60.0);
/// The 10 mm diameter island at the centre of the outer rectangle: x, y, radius.
const ISLAND: (f64, f64, f64) = (50.0, 40.0, 5.0);
/// The tool radius of the 4 mm endmill.
const R: f64 = 2.0;
/// Slack for a point against a straight edge.
const TOL: f64 = 1e-3;
/// Slack for a point against a sampled arc. It is two chord tolerances of 0.01 mm.
const ARC_TOL: f64 = 0.02;
/// The pocket floor: 3 mm below the top of the 10 mm stock.
const FLOOR: f64 = 7.0;
/// Points sampled along each straight floor move.
const SAMPLES: usize = 8;

fn rect_entity(layer: &str, (x0, y0, x1, y1): Rect) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n"
    )
}

fn circle_entity(layer: &str, cx: f64, cy: f64, radius: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{cx}\n20\n{cy}\n40\n{radius}\n")
}

/// A whole ASCII DXF text around the entities, in the format of `plate_dxf`.
fn drawing(entities: &[String]) -> String {
    let mut text = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for entity in entities {
        text.push_str(entity);
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

/// A 300 x 240 x 10 mm sheet with the suite's tool, and one profile per entry.
fn world_with(profiles: &[(&str, Vec<String>)]) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "sheet stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    for (name, entities) in profiles {
        let text = drawing(entities);
        let options = DxfOptions { name: Some((*name).into()), ..Default::default() };
        run(&world, &mut history, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), text.as_bytes(), &options), "import dxf");
    }
    (world, history)
}

/// The plate of the outer rectangle with a 10 mm island at its centre.
fn two_chain_world() -> (World, History) {
    world_with(&[("plate", vec![rect_entity("outer", OUTER), circle_entity("island", ISLAND.0, ISLAND.1, ISLAND.2)])])
}

/// A pocket kind from its seed. The heights are read from the stock, as a DXF setup requires.
fn pocket_params(kind: OpType) -> OpParams {
    let mut params = operation::seed_params(kind.ordinal());
    match &mut params {
        OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, .. }
        | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, .. }
        | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, .. } => {
            *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
            *retract_z = Some(Height::of(HeightReference::TopOfStock, 5.0));
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::of(HeightReference::TopOfStock, -3.0);
        }
        _ => {}
    }
    // The 4 mm tool reaches at most 2 mm of band for Offset2D: 1.5 mm stays inside it.
    if let OpParams::Offset2D { stepover, .. } = &mut params {
        *stepover = 1.5;
    }
    params
}

fn pick(profile: &str, feature: FeatureSel) -> GeoSel {
    GeoSel { entity: profile.into(), feature }
}

/// The ids of the chains of `profile` on `layer`, in file order.
fn chain_ids(world: &World, profile: &str, layer: &str) -> Vec<ChainId> {
    let (_, sk) = sketch::find(world, profile).expect("profile sketch");
    sk.data.chains().by_layer(layer).into_iter().map(|c| c.id()).collect()
}

fn create(world: &World, history: &mut History, name: &str, picks: Vec<GeoSel>, params: OpParams) {
    run(world, history, CreateOperation::new(world, name, TOOL, SrcRef::Selection(picks), params), "create");
}

fn generate(world: &World, history: &mut History, name: &str) {
    run(world, history, GenerateOperation::new(world, name), "generate");
    let entity = model::find_by_name(world, name).expect("operation");
    assert_eq!(operation::status_of(world, &entity), OpStatus::Ok, "{name} should generate");
}

/// The cut points of an operation: every move that is not a rapid, as (x, y, z).
fn cut_xyz(world: &World, name: &str) -> Vec<(f64, f64, f64)> {
    let entity = model::find_by_name(world, name).expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("cached toolpath");
    let cut: Vec<(f64, f64, f64)> = cache
        .path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| (m.to.x, m.to.y, m.to.z))
        .collect();
    assert!(!cut.is_empty(), "{name}: the path is empty");
    cut
}

/// The points to test on the floor: each floor feed end, and samples along each straight floor feed.
fn floor_points(world: &World, name: &str) -> Vec<(f64, f64)> {
    let entity = model::find_by_name(world, name).expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("cached toolpath");
    let mut points = Vec::new();
    for m in cache.path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - FLOOR).abs() < 1e-6) {
        points.push((m.to.x, m.to.y));
        if m.arc.is_none() {
            for i in 1..SAMPLES {
                let t = i as f64 / SAMPLES as f64;
                points.push((m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t));
            }
        }
    }
    assert!(!points.is_empty(), "{name}: no feed at the floor");
    points
}

/// The bounds of the cut points as [min x, min y, max x, max y].
fn bounds_of(cut: &[(f64, f64, f64)]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for &(x, y, _) in cut {
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
    }
    b
}

/// Every floor point lies inside `area` and at least the tool radius from its edges.
fn assert_inside_rect(points: &[(f64, f64)], area: Rect) {
    for &(x, y) in points {
        let inside = x >= area.0 + R - TOL && x <= area.2 - R + TOL && y >= area.1 + R - TOL && y <= area.3 - R + TOL;
        assert!(inside, "cut at ({x}, {y}) leaves the area {area:?}");
    }
}

/// Every floor point stays out of the island grown by the tool radius.
fn assert_clear_of_circle(points: &[(f64, f64)], (cx, cy, radius): (f64, f64, f64)) {
    for &(x, y) in points {
        let distance = (x - cx).hypot(y - cy);
        assert!(distance >= radius + R - ARC_TOL, "cut at ({x}, {y}) enters the island");
    }
}

/// Distance from the island center to the closest point on a planar feed.
fn island_distance(m: &camcraft_app::cl::Move) -> f64 {
    let (cx, cy, _) = ISLAND;
    let (ax, ay) = (m.from.x - cx, m.from.y - cy);
    let (bx, by) = (m.to.x - cx, m.to.y - cy);
    if let Some(arc) = m.arc {
        assert_eq!(arc.plane, camcraft_app::cl::ArcPlane::Xy);
        let (radius, sweep) = arc.radius_sweep(m.from, m.to);
        if sweep > 0.0 {
            let (x, y) = (cx - arc.center.x, cy - arc.center.y);
            let toward = y.atan2(x);
            let start = (m.from.y - arc.center.y).atan2(m.from.x - arc.center.x);
            let travel = if arc.ccw { toward - start } else { start - toward };
            let ends = ax.hypot(ay).min(bx.hypot(by));
            return if travel.rem_euclid(std::f64::consts::TAU) <= sweep {
                ends.min((x.hypot(y) - radius).abs())
            } else {
                ends
            };
        }
    }
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (-(ax * dx + ay * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (ax + dx * t).hypot(ay + dy * t)
}

/// The lowest cut is the floor, 3 mm below the top of the stock.
fn assert_floor(cut: &[(f64, f64, f64)]) {
    let lowest = cut.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    assert!((lowest - FLOOR).abs() < 1e-6, "lowest cut z {lowest}, expected {FLOOR}");
}

#[test]
fn a_picked_rectangle_with_a_round_island_pockets_around_the_island() {
    let (world, mut history) = two_chain_world();
    let outer = chain_ids(&world, "plate", "outer")[0];
    let island = chain_ids(&world, "plate", "island")[0];
    let picks = vec![pick("plate", FeatureSel::SketchChain(outer)), pick("plate", FeatureSel::SketchChain(island))];
    let (notes, refusal) = operation::selection_account(&world, None, &picks, &pocket_params(OpType::Pocket));
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(notes.iter().any(|n| n == "DXF sketch area: 2 closed chains, 1 as islands"), "{notes:?}");

    create(&world, &mut history, "Pocket", picks, pocket_params(OpType::Pocket));
    generate(&world, &mut history, "Pocket");
    assert_inside_rect(&floor_points(&world, "Pocket"), OUTER);
    assert_clear_of_circle(&floor_points(&world, "Pocket"), ISLAND);
    assert_floor(&cut_xyz(&world, "Pocket"));
}

#[test]
fn a_layer_pick_clears_the_same_area_as_its_chains() {
    let (world, mut history) = world_with(&[("plate", vec![rect_entity("cut", OUTER), circle_entity("cut", ISLAND.0, ISLAND.1, ISLAND.2)])]);
    let ids = chain_ids(&world, "plate", "cut");
    assert_eq!(ids.len(), 2, "both chains sit on one layer");
    let by_chain = vec![pick("plate", FeatureSel::SketchChain(ids[0])), pick("plate", FeatureSel::SketchChain(ids[1]))];
    let by_layer = vec![pick("plate", FeatureSel::SketchLayer("cut".into()))];
    create(&world, &mut history, "ByChain", by_chain, pocket_params(OpType::Pocket));
    create(&world, &mut history, "ByLayer", by_layer, pocket_params(OpType::Pocket));
    generate(&world, &mut history, "ByChain");
    generate(&world, &mut history, "ByLayer");

    let chain_bounds = bounds_of(&cut_xyz(&world, "ByChain"));
    let layer_bounds = bounds_of(&cut_xyz(&world, "ByLayer"));
    for (a, b) in chain_bounds.iter().zip(&layer_bounds) {
        assert!((a - b).abs() < 1e-6, "chain bounds {chain_bounds:?} differ from layer bounds {layer_bounds:?}");
    }
}

#[test]
fn a_sketch_pocket_keeps_its_island_with_floor_stock() {
    let (world, mut history) = two_chain_world();
    let outer = chain_ids(&world, "plate", "outer")[0];
    let island = chain_ids(&world, "plate", "island")[0];
    let picks = vec![pick("plate", FeatureSel::SketchChain(outer)), pick("plate", FeatureSel::SketchChain(island))];
    let mut params = pocket_params(OpType::Pocket);
    let OpParams::Pocket { floor_stock, .. } = &mut params else { panic!("pocket seed") };
    *floor_stock = 0.5;
    create(&world, &mut history, "Pocket", picks, params);
    generate(&world, &mut history, "Pocket");
    let cut = cut_xyz(&world, "Pocket");
    let floor = cut.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    assert!((floor - (FLOOR + 0.5)).abs() < TOL, "cut floor {floor}");
    let entity = model::find_by_name(&world, "Pocket").expect("operation");
    let cache = model::toolpath_of(&world, &entity).expect("cached toolpath");
    let mut feeds = cache.path.moves.iter().filter(|m| {
        m.kind == MoveKind::Feed
            && (m.to.z - floor).abs() < TOL
            && (m.from.z - floor).abs() < TOL
            && (m.from.x != m.to.x || m.from.y != m.to.y)
    }).peekable();
    assert!(feeds.peek().is_some(), "no planar feed at the adjusted floor");
    for m in feeds {
        assert_inside_rect(&[(m.from.x, m.from.y), (m.to.x, m.to.y)], OUTER);
        let distance = island_distance(m);
        assert!(distance >= ISLAND.2 + R - ARC_TOL, "floor feed {m:?} enters the island at {distance}");
    }
}

#[test]
fn adaptive_and_offset_clear_the_same_picks() {
    let (world, mut history) = two_chain_world();
    let outer = chain_ids(&world, "plate", "outer")[0];
    let island = chain_ids(&world, "plate", "island")[0];
    let picks = vec![pick("plate", FeatureSel::SketchChain(outer)), pick("plate", FeatureSel::SketchChain(island))];
    for (name, kind) in [("Pocket", OpType::Pocket), ("Adaptive", OpType::Adaptive2D), ("Offset", OpType::Offset2D)] {
        create(&world, &mut history, name, picks.clone(), pocket_params(kind));
        generate(&world, &mut history, name);
        assert_inside_rect(&floor_points(&world, name), OUTER);
        assert_clear_of_circle(&floor_points(&world, name), ISLAND);
        assert_floor(&cut_xyz(&world, name));
    }
}

#[test]
fn a_moved_and_turned_profile_moves_its_pocket() {
    let (world, mut history) = two_chain_world();
    let outer = chain_ids(&world, "plate", "outer")[0];
    let island = chain_ids(&world, "plate", "island")[0];
    let picks = vec![pick("plate", FeatureSel::SketchChain(outer)), pick("plate", FeatureSel::SketchChain(island))];
    create(&world, &mut history, "Pocket", picks, pocket_params(OpType::Pocket));
    generate(&world, &mut history, "Pocket");
    let before = bounds_of(&cut_xyz(&world, "Pocket"));

    // Move the profile to a new place and turn it 90 degrees, then generate again.
    run(&world, &mut history, MoveSketch::new(&world, "plate", 100.0, 60.0, 90.0), "move and turn the profile");
    generate(&world, &mut history, "Pocket");
    let after = bounds_of(&cut_xyz(&world, "Pocket"));

    let (w1, h1) = (before[2] - before[0], before[3] - before[1]);
    let (w2, h2) = (after[2] - after[0], after[3] - after[1]);
    assert!((w2 - h1).abs() < 0.05 && (h2 - w1).abs() < 0.05, "a 90 degree turn swaps the width and height: {before:?} -> {after:?}");
    assert!(
        (after[0] - before[0]).abs() > 1.0 || (after[1] - before[1]).abs() > 1.0,
        "the pocket follows the new place: {before:?} -> {after:?}"
    );
    assert_floor(&cut_xyz(&world, "Pocket"));
}
