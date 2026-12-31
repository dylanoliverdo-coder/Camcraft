//! #10214: the entry, the leads and the links of a closed DXF chain stay clear of
//! each other closed contour of its drawing, picked or not.
//!
//! The drawing is the one of the issue: a plate, three holes, and an island that
//! stays in the third hole. Each distance is read from the segments of the path,
//! not from its points: the fault was a feed with its two ends beside the island.
//! Gate map: covers app::operation (contour_sketch, contour_sketch_clear, stamp)
//! and camcraft_motion::machining2d (contour_keep, contour_parts).
//! Provenance: our own tests over our own made-up drawings.

use super::*;
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::ImportModel;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::geometry::{Point3, cube};

const SMALL: &str = "EM-0300-2FL";
const RADIUS: f64 = 1.5;
const TOP: f64 = 6.0;
/// The island of the third hole: its centre and its radius.
const ISLAND: [f64; 3] = [80.0, 60.0, 5.0];
/// What a check of a path may read under the radius: the graze that the wall check permits.
const GRAZE: f64 = 0.011;

fn circle(layer: &str, [x, y, r]: [f64; 3]) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{r}\n")
}

/// The plate (20, 20)-(140, 100) with `rings`.
fn plate(rings: &[(&str, [f64; 3])]) -> String {
    let rings: String = rings.iter().map(|(layer, c)| circle(layer, *c)).collect();
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n20\n20\n20\n10\n140\n20\n20\n10\n140\n20\n100\n10\n20\n20\n100\n\
         {rings}0\nENDSEC\n0\nEOF\n"
    )
}

const HOLES: [(&str, [f64; 3]); 3] = [("holes", [40.0, 60.0, 8.0]), ("holes", [120.0, 60.0, 9.0]), ("holes", [80.0, 60.0, 14.0])];

fn mixed(island: f64) -> String {
    let [x, y, _] = ISLAND;
    plate(&[HOLES[0], HOLES[1], HOLES[2], ("stays", [x, y, island])])
}

fn sheet(tag: &str, dxf: &str) -> (PathBuf, World, History) {
    let dir = tmp_dir(&format!("islands-{tag}"));
    let world = new_world();
    let mut h = History::default();
    let shape = StockShape::Box { dx: 700.0, dy: 600.0, dz: TOP };
    run(&world, &mut h, SetStock::new(&world, shape, Location::default()), "stock");
    let mut tool = catalog().into_iter().find(|(n, _)| *n == SMALL).expect("catalog tool").1;
    tool.rpm = 6000.0; // inside the limit of the default machine
    run(&world, &mut h, AddTool::new(&world, SMALL, tool), "tool");
    let path = write_dxf(&dir, "plate.dxf", dxf);
    run(&world, &mut h, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "dxf");
    let _ = std::fs::remove_dir_all(&dir);
    (dir, world, h)
}

fn layers(names: &[&str]) -> SrcRef {
    let pick = |l: &&str| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer((*l).into()) };
    SrcRef::Selection(names.iter().map(pick).collect())
}

/// The chain on `layer` whose circle has the radius `r`.
fn ring(world: &World, layer: &str, r: f64) -> ChainId {
    let (_, sk) = sketch::find(world, "plate").expect("plate");
    let all = sk.data.chains().by_layer(layer);
    all.iter().find(|c| (c.length() - std::f64::consts::TAU * r).abs() < 0.1).expect("ring").id()
}

fn one(world: &World, layer: &str, r: f64) -> SrcRef {
    let feature = FeatureSel::SketchChain(ring(world, layer, r));
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature }])
}

/// The defaults of 2D Contour, from the top to the bottom of the stock, with `way` as the side.
fn contour(way: Side) -> OpParams {
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { side, top_z, bottom_z, .. } = &mut params {
        *side = way;
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::BottomOfStock, 0.0);
    }
    params
}

fn rows(world: &World, sides: &[(&str, f64, ChainSide)]) -> Vec<ChainOverride> {
    let row = |&(layer, r, side): &(&str, f64, ChainSide)| ChainOverride {
        entity: "plate".into(), chain: ring(world, layer, r), side: Some(side), reverse: false,
    };
    sides.iter().map(row).collect()
}

fn made(world: &World, h: &mut History, src: SrcRef, params: OpParams) -> Result<Toolpath, String> {
    run(world, h, CreateOperation::new(world, "Cut", SMALL, src, params), "operation");
    let cmd = GenerateOperation::new(world, "Cut").map_err(|e| e.to_string())?;
    h.execute(world, cmd);
    let op = model::find_by_name(world, "Cut").expect("op");
    Ok(model::toolpath_of(world, &op).expect("toolpath").path)
}

fn cut(tag: &str, dxf: &str, of: impl FnOnce(&World) -> (SrcRef, OpParams)) -> Result<Toolpath, String> {
    let (_, world, mut h) = sheet(tag, dxf);
    let (src, params) = of(&world);
    made(&world, &mut h, src, params)
}

/// How near the axis of the tool comes to `centre` in the stock, over each segment that cuts.
fn nearest(path: &Toolpath, [x, y, _]: [f64; 3]) -> f64 {
    let mut near = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.0005) {
            if a.z.min(b.z) > TOP { continue }
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { (((x - a.x) * dx + (y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            near = near.min((a.x + t * dx - x).hypot(a.y + t * dy - y));
        }
    }
    near
}

fn stays_clear(tag: &str, path: &Toolpath, island: f64) {
    let near = nearest(path, ISLAND);
    assert!(near.is_finite(), "{tag}: the path cuts nothing");
    assert!(near >= island + RADIUS - GRAZE, "{tag}: the tool comes to {near:.3} mm of the centre of an island of radius {island}");
}

/// The moves that go round the hole of radius `r` at `x`, y = 60.
fn round(path: &Toolpath, x: f64, r: f64) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed && ((m.to.x - x).hypot(m.to.y - 60.0) - (r - RADIUS)).abs() < 0.02).count()
}

#[test]
fn the_holes_with_inside_stay_clear_of_an_island_that_is_not_picked() {
    for side in [Side::Inside, Side::Auto] {
        let (_, world, mut h) = sheet(&format!("holes-{side:?}"), &mixed(ISLAND[2]));
        let path = made(&world, &mut h, layers(&["holes"]), contour(side)).expect("there is room for the entry");
        stays_clear(&format!("{side:?}"), &path, ISLAND[2]);
        for (x, r) in [(40.0, 8.0), (120.0, 9.0), (80.0, 14.0)] {
            assert!(round(&path, x, r) > 0, "{side:?}: the hole at X{x} is not cut");
        }
        posting::post_setup_unwritten(&world).expect("a clear path posts");
    }
}

#[test]
fn each_entry_of_the_window_stays_clear_of_the_island() {
    for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        let path = cut(&format!("arm-{arm:?}"), &mixed(ISLAND[2]), |world| {
            let mut params = contour(Side::Inside);
            if let OpParams::Contour { entry, .. } = &mut params { *entry = arm; }
            (one(world, "holes", 14.0), params)
        });
        stays_clear(&format!("{arm:?}"), &path.expect("there is room"), ISLAND[2]);
    }
}

#[test]
fn all_contours_with_the_right_side_on_each_chain_stay_clear_and_post() {
    let (_, world, mut h) = sheet("sides", &mixed(ISLAND[2]));
    let mut params = contour(Side::Outside);
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        let inside = ChainSide::Inside;
        *chain_overrides = rows(&world, &[("holes", 8.0, inside), ("holes", 9.0, inside), ("holes", 14.0, inside), ("stays", 5.0, ChainSide::Outside)]);
    }
    let path = made(&world, &mut h, layers(&["cut", "holes", "stays"]), params).expect("there is room");
    stays_clear("sides", &path, ISLAND[2]);
    // The entry of the island stays clear of the wall of the window also.
    let far = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(0.0005)).filter(|(a, b)| a.z.min(b.z) <= TOP)
        .flat_map(|(a, b)| [a, b]).map(|p| (p.x - 80.0).hypot(p.y - 60.0)).filter(|d| *d < 20.0).fold(0.0, f64::max);
    assert!(far <= 14.0 - RADIUS + GRAZE, "the tool comes to {far:.3} mm of the centre of a window of radius 14");
    posting::post_setup_unwritten(&world).expect("a clear path posts");
}

#[test]
fn a_hole_with_no_island_has_the_same_moves_as_in_a_drawing_of_its_own() {
    let hole = |tag: &str, dxf: &str| cut(tag, dxf, |world| (one(world, "holes", 8.0), contour(Side::Inside))).expect("a plain hole");
    let lone = hole("lone", &plate(&HOLES[..1]));
    assert_eq!(hole("beside", &mixed(ISLAND[2])).moves, lone.moves);
    assert!(round(&lone, 40.0, 8.0) > 0);
}

#[test]
fn a_window_with_no_room_beside_its_island_refuses_and_names_the_island() {
    // 14 - 12 = 2 mm of room for a 3 mm tool.
    let tight = mixed(12.0);
    let why = cut("tight", &tight, |world| (one(world, "holes", 14.0), contour(Side::Inside))).expect_err("no room");
    for text in ["stays", "is not picked", "smaller tool"] {
        assert!(why.contains(text), "'{text}' is not in: {why}");
    }
    let why = cut("tight-picked", &tight, |world| {
        let mut params = contour(Side::Outside);
        if let OpParams::Contour { chain_overrides, .. } = &mut params {
            *chain_overrides = rows(world, &[("holes", 14.0, ChainSide::Inside)]);
        }
        let mut picks = Vec::new();
        for src in [one(world, "holes", 14.0), one(world, "stays", 12.0)] {
            if let SrcRef::Selection(items) = src { picks.extend(items); }
        }
        (SrcRef::Selection(picks), params)
    }).expect_err("no room");
    assert!(!why.contains("not picked"), "each contour is picked: {why}");
}

#[test]
fn two_rings_that_are_both_cut_inside_keep_their_moves() {
    // A counterbore: what stands in the small ring is waste too, so nothing is there to keep.
    let dxf = plate(&[("holes", [80.0, 60.0, 14.0]), ("holes", [80.0, 60.0, 5.0])]);
    let both = cut("bore", &dxf, |_| (layers(&["holes"]), contour(Side::Inside))).expect("a counterbore");
    let lone = cut("bore-lone", &plate(&[("holes", [80.0, 60.0, 14.0])]), |_| (layers(&["holes"]), contour(Side::Inside))).expect("a hole");
    assert!(lone.moves.iter().all(|m| both.moves.iter().any(|n| n.to == m.to)), "the large ring has other moves");
}

#[test]
fn the_window_stays_clear_beside_a_do_not_touch_item() {
    let (_, world, mut h) = sheet("avoid", &mixed(ISLAND[2]));
    run(&world, &mut h, CreateOperation::new(&world, "Cut", SMALL, layers(&["holes"]), contour(Side::Inside)), "operation");
    // The item stands far away: it is here for the emitter that keeps clear of such items.
    h.execute(&world, ImportModel::from_mesh("guard", cube(Point3::new(300.0, 300.0, 0.0), Point3::new(310.0, 310.0, TOP))));
    let guard = model::find_by_name(&world, "guard").expect("guard");
    let features = model::features_of(&world, &guard).expect("guard faces");
    let picks = features.faces.iter().map(|f| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(f.id) }).collect();
    run(&world, &mut h, SetOperationDoNotTouch::new(&world, "Cut", operation::DoNotTouch { clearance: 0.5, picks }), "protect");
    run(&world, &mut h, GenerateOperation::new(&world, "Cut"), "generate");
    let op = model::find_by_name(&world, "Cut").expect("op");
    stays_clear("avoid", &model::toolpath_of(&world, &op).expect("toolpath").path, ISLAND[2]);
}

/// Projects saved with their paths on the code of 8e7b87d082, before #10214: the window with
/// its entry through the island, and the hole of radius 8 beside it. Never record them again.
fn saved(name: &str) -> World {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/clear_of_islands_8e7b87d_{name}.camproj"));
    let world = new_world();
    project::open(&world, &std::fs::read_to_string(file).expect("the recorded project")).expect("opens");
    world
}

#[test]
fn a_saved_path_through_the_island_reads_stale_and_a_saved_hole_beside_it_stays() {
    let world = saved("window");
    let op = model::find_by_name(&world, "Cut").expect("op");
    assert!(nearest(&model::toolpath_of(&world, &op).expect("the old cache").path, ISLAND) < 1.0, "the old path goes through the island");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Stale);
    let why = posting::post_setup_unwritten(&world).expect_err("an old path never posts");
    assert!(why.contains("regenerate before posting"), "{why}");

    let world = saved("hole");
    let op = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Ok, "no contour is in the way of this hole");
}

