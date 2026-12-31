//! Retained straight boundary spans cannot hide behind an empty Boolean (#4649).
//! Gate map: covers app::operation (chamfer_sketch, contour_sketch_pick),
//! app::commands::import_dxf, app::posting.
//! Provenance: synthetic thin triangles, rectangles and exact line geometry.

use super::*;
use camcraft_app::geo2d::Point2;

fn polygon(points: &[Point2], layer: &str) -> String {
    let mut text = format!("0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n1\n", points.len());
    for point in points {
        text.push_str(&format!("10\n{}\n20\n{}\n", point.x, point.y));
    }
    dxf(&text)
}

fn box_points(left: f64, bottom: f64, right: f64, top: f64) -> Vec<Point2> {
    vec![Point2::new(left, bottom), Point2::new(right, bottom),
         Point2::new(right, top), Point2::new(left, top)]
}

fn pair_fixture(tag: &str, first: &[Point2], second: &[Point2], at: f64, reverse: bool)
    -> (PathBuf, World, History, Vec<String>)
{
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, SetStock::new(&world,
        StockShape::Box { dx: 8000.0, dy: 8000.0, dz: 10.0 }, Location::default()), "boundary-span synthetic stock");
    let tool = catalog().into_iter().find(|(name, _)| *name == CHAMFER_TOOL).expect("cone").1;
    run(&world, &mut history, AddTool::new(&world, CHAMFER_TOOL, tool), "cone");
    let options = DxfOptions { join_tolerance: Some(1e-5), ..Default::default() };
    let mut picks = Vec::new();
    let mut labels = Vec::new();
    for (name, layer, source) in [("rim", "first", first), ("other", "second", second)] {
        let shifted: Vec<_> = source.iter().map(|p| Point2::new(p.x + at, p.y + at)).collect();
        let path = write_dxf(&dir, &format!("{name}.dxf"), &polygon(&shifted, layer));
        run(&world, &mut history, ImportDxf::new(&world, None, &path, &options), "exact thin-chain import");
        let (entity, sketch) = sketch::find(&world, name).expect("imported profile");
        assert_eq!(sketch.data.chains().all().count(), 1, "{tag}: one chain per profile");
        let chain = sketch.data.chains().all().next().expect("closed chain");
        assert!(chain.is_closed());
        assert_eq!(chain.segments().len(), source.len(), "{tag}: no short segment was joined away");
        let sampled = chain.sample(0.01);
        assert_eq!(sampled.len(), shifted.len(), "{tag}: line sampling preserves every vertex");
        for expected in &shifted {
            assert!(sampled.iter().any(|p| (p.x - expected.x).hypot(p.y - expected.y) < 1e-10),
                "{tag}: import changed authored vertex {expected:?}");
        }
        let pose = sketch::world_pose(&world, &entity).expect("placed on stock");
        assert_eq!(pose.pos.x, 0.0, "the far coordinates must not be recentered");
        assert_eq!(pose.pos.y, 0.0);
        let pick = GeoSel { entity: name.into(), feature: FeatureSel::SketchChain(chain.id()) };
        labels.push(camcraft_app::pick::geo_label(&world, &pick));
        picks.push(pick);
    }
    if reverse { picks.reverse(); }
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, minimum_cone_radius, .. } = &mut params {
        *side = Side::Outside;
        *minimum_cone_radius = 0.0;
    }
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL,
        SrcRef::Selection(picks), params), "selected straight chains");
    (dir, world, history, labels)
}

fn require_two_rides(world: &World, history: &mut History, case: &str) {
    run(world, history, GenerateOperation::new(world, "Break"), "legal pair still generates");
    let entity = model::find_by_name(world, "Break").expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("legal pair path");
    assert_eq!(cache.path.breaks.len(), 2, "{case}: both selected rides survive");
    assert!(!cache.path.moves.is_empty());
    // These new controls pin admission/generation. No clean-post oracle is
    // inferred from their warnings; existing Crossing/post controls stay fixed.
    eprintln!("{case}: two rides, warnings {:?}; generation control only", cache.warnings);
}

fn refusal_matrix(tag: &str, first: &[Point2], second: &[Point2]) {
    let mut failures = Vec::new();
    for at in [0.0, 2968.0] {
        for swap in [false, true] {
            let (a, b) = if swap { (second, first) } else { (first, second) };
            for reverse in [false, true] {
                let case = format!("{tag}-at-{at}-roles-{swap}-reverse-{reverse}");
                let (dir, world, mut history, labels) = pair_fixture(&case, a, b, at, reverse);
                if !named_refusal(&world, &mut history, &labels, "sampled boundaries conflict", &case) { failures.push(case); }
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
    assert!(failures.is_empty(), "retained boundary spans require named early refusals: {failures:?}");
}

#[test]
fn sub_grid_clipped_triangle_refuses_for_both_profile_roles_and_pick_orders() {
    // The triangle has 50 grid units across its base. At y=-4 the
    // intersections are x=+-0.0000002, so a polygon Boolean can lose
    // their width. Its retained apex is still 4 mm inside the square.
    let triangle = vec![Point2::new(-0.000025, -500.0), Point2::new(0.000025, -500.0), Point2::new(0.0, 0.0)];
    refusal_matrix("sub-grid-clipped-triangle", &triangle, &box_points(-4.0, -4.0, 4.0, 4.0));
}

#[test]
fn thin_triangle_stopping_on_the_square_edge_still_generates() {
    let triangle = vec![Point2::new(-0.000025, -500.0), Point2::new(0.000025, -500.0), Point2::new(0.0, -4.0)];
    let square = box_points(-4.0, -4.0, 4.0, 4.0);
    for at in [0.0, 2968.0] {
        for swap in [false, true] {
            let (a, b) = if swap { (&square, &triangle) } else { (&triangle, &square) };
            for reverse in [false, true] {
                let case = format!("triangle-edge-stop-{at}-{swap}-{reverse}");
                let (dir, world, mut history, _) = pair_fixture(&case, a, b, at, reverse);
                require_two_rides(&world, &mut history, &case);
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}

#[test]
fn wide_inside_boundary_with_a_thin_outside_tip_refuses() {
    let tongue = vec![Point2::new(-3.0, -3.0), Point2::new(3.0, -3.0),
                      Point2::new(0.000025, 500.0), Point2::new(-0.000025, 500.0)];
    refusal_matrix("wide-inside-thin-outside", &tongue, &box_points(-4.0, -4.0, 4.0, 4.0));
}

#[test]
fn crossing_bars_refuse_when_every_authored_corner_is_outside_the_other() {
    let horizontal = box_points(-10.0, -1.0, 10.0, 1.0);
    let vertical = box_points(-1.0, -10.0, 1.0, 10.0);
    assert!(horizontal.iter().all(|p| p.x.abs() > 1.0));
    assert!(vertical.iter().all(|p| p.y.abs() > 1.0));
    refusal_matrix("crossed-bars-interior-spans", &horizontal, &vertical);
}

#[test]
fn strictly_nested_gap_above_the_pair_allowance_still_generates() {
    let gap = 32e-6;
    let outer = box_points(-4.0, -4.0, 4.0, 4.0);
    let inner = box_points(-4.0 + gap, -4.0 + gap, 4.0 - gap, 4.0 - gap);
    for at in [0.0, 2968.0] {
        for swap in [false, true] {
            let (a, b) = if swap { (&outer, &inner) } else { (&inner, &outer) };
            for reverse in [false, true] {
                let case = format!("nested-thin-positive-gap-{at}-{swap}-{reverse}");
                let (dir, world, mut history, _) = pair_fixture(&case, a, b, at, reverse);
                require_two_rides(&world, &mut history, &case);
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}
