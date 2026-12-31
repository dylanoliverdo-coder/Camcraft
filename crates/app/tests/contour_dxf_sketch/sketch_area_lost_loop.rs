//! A layer picked for a 2D Pocket never loses a loop without a word (#5609).
//! Gate map: covers app::operation (area_sketch, job, generate), app::sketch_model.
//! Provenance: synthetic ASCII DXF fixtures and planar geometry.

use super::*;

use camcraft_app::geometry::sketch_chains::ChainError;

/// A rectangle as (min x, min y, max x, max y), in mm.
pub(super) type Rect = (f64, f64, f64, f64);

/// The 130 x 90 mm outer rectangle.
pub(super) const OUTER: Rect = (20.0, 20.0, 150.0, 110.0);
/// The 100 x 60 mm island.
pub(super) const ISLAND: Rect = (35.0, 35.0, 135.0, 95.0);
/// A 100 x 10 mm rectangle under the island and inside the outer rectangle. Its top edge is the island's bottom edge.
pub(super) const UNDER: Rect = (35.0, 25.0, 135.0, 35.0);
/// The tool radius of the 4 mm endmill.
const R: f64 = 2.0;
/// Slack for a point against a straight edge.
const TOL: f64 = 1e-3;
/// Slack round the island's corners. The cutter rounds a corner on short chords, and the middle of a chord lies inside the true arc by its sagitta.
const CORNER_TOL: f64 = 0.01;
/// The pocket floor: 3 mm below the top of the 10 mm stock.
pub(super) const FLOOR: f64 = 7.0;
/// Points sampled along each straight floor move.
pub(super) const SAMPLES: usize = 8;

pub(super) fn rect_entity(layer: &str, (x0, y0, x1, y1): Rect) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n"
    )
}

fn line_entity(layer: &str, (x0, y0, x1, y1): Rect) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{x0}\n20\n{y0}\n11\n{x1}\n21\n{y1}\n")
}

/// A 300 x 240 x 10 mm sheet with the suite's tool, and the profile `part` of the entities.
pub(super) fn world_with(entities: &[String]) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "sheet stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    let mut text = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for entity in entities {
        text.push_str(entity);
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    let options = DxfOptions { name: Some("part".into()), ..Default::default() };
    run(&world, &mut history, ImportDxf::from_bytes(&world, None, "part.dxf", text.as_bytes(), &options), "import dxf");
    (world, history)
}

/// A 2D Pocket 3 mm deep from the top of the stock.
fn pocket_params() -> OpParams {
    let mut params = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Some(Height::of(HeightReference::TopOfStock, 5.0));
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -3.0);
    }
    params
}

/// The picks of the layers `outer` and `island` of the profile.
pub(super) fn layer_picks() -> Vec<GeoSel> {
    ["outer", "island"].into_iter().map(|layer| GeoSel { entity: "part".into(), feature: FeatureSel::SketchLayer(layer.into()) }).collect()
}

/// The number of chains that the profile has on `layer`.
fn chains_on(world: &World, layer: &str) -> usize {
    let (_, sk) = sketch::find(world, "part").expect("profile sketch");
    sk.data.chains().by_layer(layer).len()
}

/// The errors of the primitives that the chainer rejected on `layer`.
fn rejected_on(world: &World, layer: &str) -> Vec<ChainError> {
    let (_, sk) = sketch::find(world, "part").expect("profile sketch");
    sk.data.chains().rejected.iter().filter(|r| r.layer == layer).map(|r| r.error.clone()).collect()
}

/// Creates and generates the pocket on the two layers. Returns its floor points: each floor feed end, and samples along each straight floor feed.
fn pocket_floor(world: &World, history: &mut History) -> Vec<(f64, f64)> {
    run(world, history, CreateOperation::new(world, "Pocket", TOOL, SrcRef::Selection(layer_picks()), pocket_params()), "create");
    run(world, history, GenerateOperation::new(world, "Pocket"), "generate");
    let entity = model::find_by_name(world, "Pocket").expect("operation");
    assert_eq!(operation::status_of(world, &entity), OpStatus::Ok, "the pocket should generate");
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
    assert!(!points.is_empty(), "no feed at the floor");
    points
}

/// The distance from a point to a rectangle. It is zero inside.
pub(super) fn dist_to_rect(x: f64, y: f64, r: Rect) -> f64 {
    let dx = (r.0 - x).max(x - r.2).max(0.0);
    let dy = (r.1 - y).max(y - r.3).max(0.0);
    dx.hypot(dy)
}

/// Every floor point lies in the outer rectangle and the tool radius away from the island.
fn assert_round_the_island(points: &[(f64, f64)]) {
    for &(x, y) in points {
        let inside = x >= OUTER.0 + R - TOL && x <= OUTER.2 - R + TOL && y >= OUTER.1 + R - TOL && y <= OUTER.3 - R + TOL;
        assert!(inside, "cut at ({x}, {y}) leaves the outer rectangle");
        assert!(dist_to_rect(x, y, ISLAND) >= R - CORNER_TOL, "cut at ({x}, {y}) enters the island");
    }
}

/// The bounds of the points as [min x, min y, max x, max y].
fn bounds_of(points: &[(f64, f64)]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for &(x, y) in points {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

#[test]
fn a_loop_of_an_unpicked_layer_on_the_edge_of_the_island_changes_nothing() {
    // The third layer is absent, present with its top edge on the island's bottom edge, and moved 0.1 mm away.
    let moved = (UNDER.0, UNDER.1 - 0.1, UNDER.2, UNDER.3 - 0.1);
    let mut cuts = Vec::new();
    for under in [None, Some(UNDER), Some(moved)] {
        let mut entities = vec![rect_entity("outer", OUTER), rect_entity("island", ISLAND)];
        entities.extend(under.map(|r| rect_entity("ref", r)));
        let (world, mut history) = world_with(&entities);
        assert_eq!((chains_on(&world, "outer"), chains_on(&world, "island")), (1, 1), "{under:?}");
        let (notes, refusal) = operation::selection_account(&world, None, &layer_picks(), &pocket_params());
        assert!(refusal.is_none(), "{under:?}: {refusal:?}");
        assert!(notes.iter().any(|n| n == "DXF sketch area: 2 closed chains, 1 as islands"), "{under:?}: {notes:?}");
        let floor = pocket_floor(&world, &mut history);
        assert_round_the_island(&floor);
        cuts.push((floor.len(), bounds_of(&floor)));
    }
    assert_eq!(cuts[0], cuts[1], "the loop of the unpicked layer changed the pocket");
    assert_eq!(cuts[0], cuts[2], "the moved loop of the unpicked layer changed the pocket");
}

#[test]
fn a_picked_layer_that_lost_a_loop_refuses_the_pocket_by_name() {
    // Two loops of the island's own layer share an edge. The chainer joins nothing at a branch, so the layer has no chain.
    let (world, mut history) = world_with(&[rect_entity("outer", OUTER), rect_entity("island", ISLAND), rect_entity("island", UNDER)]);
    assert_eq!(chains_on(&world, "island"), 0, "the two loops share an edge, so neither chains");
    assert!(rejected_on(&world, "island").iter().any(|e| matches!(e, ChainError::Branch { .. })), "{:?}", rejected_on(&world, "island"));

    let (notes, refusal) = operation::selection_account(&world, None, &layer_picks(), &pocket_params());
    let refusal = refusal.unwrap_or_else(|| panic!("the pick lost the island and was not refused: {notes:?}"));
    assert!(refusal.contains("unusable geometry on layer 'island'"), "{refusal}");

    // Whichever door refuses, no pocket is generated without its island.
    let why = match CreateOperation::new(&world, "Pocket", TOOL, SrcRef::Selection(layer_picks()), pocket_params()) {
        Err(e) => e.to_string(),
        Ok(create) => {
            history.execute(&world, create);
            match GenerateOperation::new(&world, "Pocket") {
                Err(e) => e.to_string(),
                Ok(generate) => {
                    history.execute(&world, generate);
                    let entity = model::find_by_name(&world, "Pocket").expect("operation");
                    assert!(!model::has_toolpath(&world, &entity), "a pocket was generated without its island");
                    format!("{:?}", operation::status_of(&world, &entity))
                }
            }
        }
    };
    assert!(why.contains("unusable geometry on layer 'island'"), "{why}");
}

#[test]
fn a_line_drawn_twice_on_a_picked_layer_still_pockets_round_the_island() {
    // The bottom edge of the island is drawn a second time. The repeat is rejected, and the loop is whole without it.
    let again = line_entity("island", (ISLAND.0, ISLAND.1, ISLAND.2, ISLAND.1));
    let (world, mut history) = world_with(&[rect_entity("outer", OUTER), rect_entity("island", ISLAND), again]);
    assert_eq!(chains_on(&world, "island"), 1);
    let rejected = rejected_on(&world, "island");
    assert!(rejected.len() == 1 && matches!(rejected[0], ChainError::DuplicatePrimitive { .. }), "{rejected:?}");

    let (notes, refusal) = operation::selection_account(&world, None, &layer_picks(), &pocket_params());
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(notes.iter().any(|n| n == "DXF sketch area: 2 closed chains, 1 as islands"), "{notes:?}");
    assert_round_the_island(&pocket_floor(&world, &mut history));
}
