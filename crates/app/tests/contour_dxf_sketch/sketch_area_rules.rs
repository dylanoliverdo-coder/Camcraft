//! The refusals and the allowed shapes of 2D Pocket picks on DXF chains (#1867).
//! Gate map: covers app::operation (area_sketch, job, selection_memo, generate), app::pick, app::sketch_model.
//! Provenance: synthetic ASCII DXF fixtures and planar geometry.

use super::*;

/// A rectangle as (min x, min y, max x, max y), in mm.
type Rect = (f64, f64, f64, f64);

/// The tool radius of the 4 mm endmill.
const R: f64 = 2.0;
/// Slack for a point against a straight edge.
const TOL: f64 = 1e-3;
/// The pocket floor: 3 mm below the top of the 10 mm stock.
const FLOOR: f64 = 7.0;
/// Points sampled along each straight floor move.
const SAMPLES: usize = 8;

/// An open polyline from (70, 10) to (120, 10) to (120, 30), with no closing edge.
const OPEN_PATH: &str = "0\nLWPOLYLINE\n8\nopen\n90\n3\n70\n0\n10\n70\n20\n10\n10\n120\n20\n10\n10\n120\n20\n30\n";

fn rect_entity(layer: &str, (x0, y0, x1, y1): Rect) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n"
    )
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

/// A pocket from its seed. The heights are read from the stock, as a DXF setup requires.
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

/// Creates a Pocket on `picks` without generating it.
fn create_pocket(world: &World, history: &mut History, name: &str, picks: Vec<GeoSel>) {
    run(world, history, CreateOperation::new(world, name, TOOL, SrcRef::Selection(picks), pocket_params(OpType::Pocket)), "create");
}

/// The create door refuses `src` for `name`. Returns the refusal text, and
/// panics when the create door accepts the pick.
fn door_refusal_of(world: &World, name: &str, src: SrcRef, params: OpParams) -> String {
    match CreateOperation::new(world, name, TOOL, src, params) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("{name}: the create door did not refuse"),
    }
}

/// The create door accepts `src` for `name`, and then only Generate refuses
/// it. Returns the Generate refusal text. Panics when either door goes the
/// other way.
fn generate_refusal_of(world: &World, history: &mut History, name: &str, src: SrcRef, params: OpParams) -> String {
    match CreateOperation::new(world, name, TOOL, src, params) {
        Err(e) => panic!("{name}: the create door refused, so generation was not reached: {e}"),
        Ok(cmd) => {
            history.execute(world, cmd);
        }
    }
    match GenerateOperation::new(world, name) {
        Err(e) => e.to_string(),
        Ok(cmd) => {
            history.execute(world, cmd);
            panic!("{name}: generation was not refused");
        }
    }
}

/// True when no toolpath landed on the operation `name`, or it does not exist.
fn no_toolpath(world: &World, name: &str) -> bool {
    match model::find_by_name(world, name) {
        Some(entity) => !model::has_toolpath(world, &entity),
        None => true,
    }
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
    cache
        .path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| (m.to.x, m.to.y, m.to.z))
        .collect()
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

/// Every floor point lies inside `area` and at least the tool radius from its edges.
fn assert_inside_rect(points: &[(f64, f64)], area: Rect) {
    for &(x, y) in points {
        let inside = x >= area.0 + R - TOL && x <= area.2 - R + TOL && y >= area.1 + R - TOL && y <= area.3 - R + TOL;
        assert!(inside, "cut at ({x}, {y}) leaves the area {area:?}");
    }
}

/// The distance from a point to a rectangle. It is zero inside.
fn dist_to_rect(x: f64, y: f64, r: Rect) -> f64 {
    let dx = (r.0 - x).max(x - r.2).max(0.0);
    let dy = (r.1 - y).max(y - r.3).max(0.0);
    dx.hypot(dy)
}

/// Every floor point stays the tool radius away from an island rectangle.
fn assert_clear_of_rect(points: &[(f64, f64)], island: Rect) {
    for &(x, y) in points {
        assert!(dist_to_rect(x, y, island) >= R - TOL, "cut at ({x}, {y}) enters the island {island:?}");
    }
}

/// The lowest cut is the floor, 3 mm below the top of the stock.
fn assert_floor(cut: &[(f64, f64, f64)]) {
    let lowest = cut.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    assert!((lowest - FLOOR).abs() < 1e-6, "lowest cut z {lowest}, expected {FLOOR}");
}

#[test]
/// An open chain is refused at the create door, by the chain's label, before any generation.
fn an_open_chain_is_refused_by_name_at_the_pick() {
    let (world, _) = world_with(&[("plate", vec![rect_entity("outer", (20.0, 20.0, 80.0, 60.0)), OPEN_PATH.to_owned()])]);
    let open = chain_ids(&world, "plate", "open")[0];
    let open_pick = pick("plate", FeatureSel::SketchChain(open));
    let label = camcraft_app::pick::geo_label(&world, &open_pick);
    let why = door_refusal_of(&world, "Pocket", SrcRef::Selection(vec![open_pick]), pocket_params(OpType::Pocket));
    let expected = format!("{label} is an open chain, and a pocket needs closed chains");
    assert!(why.contains(&expected), "{why}");
    assert!(no_toolpath(&world, "Pocket"), "no toolpath lands for an open chain");
}

#[test]
fn a_whole_profile_pocket_is_refused_with_a_pick_hint() {
    let (world, mut history) = world_with(&[("plate", vec![rect_entity("outer", (20.0, 20.0, 80.0, 60.0))])]);
    let why = generate_refusal_of(&world, &mut history, "Pocket", SrcRef::Entity("plate".into()), pocket_params(OpType::Pocket));
    assert!(why.contains("is not generated yet"), "{why}");
    assert!(why.contains(". Pick closed chains or a layer to pocket"), "{why}");
    assert!(no_toolpath(&world, "Pocket"), "no toolpath lands for a whole profile");
}

#[test]
/// Partly overlapping chains are refused at the create door, before any generation.
fn partly_overlapping_chains_are_refused_by_name_before_generation() {
    // Two rectangles that share an area of 10 x 10 mm and do not nest.
    let (world, _) = world_with(&[(
        "plate",
        vec![rect_entity("left", (-15.0, -5.0, 5.0, 5.0)), rect_entity("right", (-5.0, -5.0, 15.0, 5.0))],
    )]);
    let left = pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "left")[0]));
    let right = pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "right")[0]));
    let labels = [camcraft_app::pick::geo_label(&world, &left), camcraft_app::pick::geo_label(&world, &right)];
    let why = door_refusal_of(&world, "Pocket", SrcRef::Selection(vec![left, right]), pocket_params(OpType::Pocket));
    assert!(why.contains("overlap in part"), "{why}");
    for label in &labels {
        assert!(why.contains(label.as_str()), "{why}");
    }
    assert!(no_toolpath(&world, "Pocket"), "no toolpath lands for overlapping chains");
}

#[test]
fn separate_touching_and_nested_chains_are_allowed() {
    // Two rectangles apart.
    let (world, mut history) = world_with(&[(
        "plate",
        vec![rect_entity("a", (20.0, 20.0, 30.0, 30.0)), rect_entity("b", (50.0, 20.0, 60.0, 30.0))],
    )]);
    let picks = vec![
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "a")[0])),
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "b")[0])),
    ];
    create_pocket(&world, &mut history, "Apart", picks);
    generate(&world, &mut history, "Apart");

    // Two rectangles that share one edge and no area.
    let (world, mut history) = world_with(&[(
        "plate",
        vec![rect_entity("a", (20.0, 20.0, 30.0, 30.0)), rect_entity("b", (30.0, 20.0, 40.0, 30.0))],
    )]);
    let picks = vec![
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "a")[0])),
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "b")[0])),
    ];
    create_pocket(&world, &mut history, "Touching", picks);
    generate(&world, &mut history, "Touching");

    // A small rectangle inside a larger one, touching the larger wall from inside.
    let outer: Rect = (20.0, 20.0, 40.0, 40.0);
    let inner: Rect = (20.0, 22.0, 25.0, 38.0);
    let (world, mut history) = world_with(&[("plate", vec![rect_entity("outer", outer), rect_entity("inner", inner)])]);
    let picks = vec![
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "outer")[0])),
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "inner")[0])),
    ];
    let (notes, refusal) = operation::selection_account(&world, None, &picks, &pocket_params(OpType::Pocket));
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(notes.iter().any(|n| n == "DXF sketch area: 2 closed chains, 1 as islands"), "{notes:?}");
    create_pocket(&world, &mut history, "Nested", picks);
    generate(&world, &mut history, "Nested");
    assert_floor(&cut_xyz(&world, "Nested"));
    assert_clear_of_rect(&floor_points(&world, "Nested"), inner);
}

#[test]
fn a_loop_of_another_profile_inside_a_picked_loop_is_cleared_not_kept() {
    let outer: Rect = (20.0, 20.0, 60.0, 60.0);
    let inner: Rect = (35.0, 35.0, 45.0, 45.0);
    let (world, mut history) = world_with(&[
        ("plate", vec![rect_entity("cut", outer)]),
        ("inner", vec![rect_entity("cut", inner)]),
    ]);
    let picks = vec![
        pick("plate", FeatureSel::SketchChain(chain_ids(&world, "plate", "cut")[0])),
        pick("inner", FeatureSel::SketchChain(chain_ids(&world, "inner", "cut")[0])),
    ];
    let (notes, refusal) = operation::selection_account(&world, None, &picks, &pocket_params(OpType::Pocket));
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(notes.iter().any(|n| n == "DXF sketch area: 2 closed chains, 0 as islands"), "{notes:?}");

    create_pocket(&world, &mut history, "Cleared", picks);
    generate(&world, &mut history, "Cleared");
    let points = floor_points(&world, "Cleared");
    assert_inside_rect(&points, outer);
    let reaches_inside = points.iter().any(|&(x, y)| x > inner.0 && x < inner.2 && y > inner.1 && y < inner.3);
    assert!(reaches_inside, "the cut reaches inside the other profile's square");
}
