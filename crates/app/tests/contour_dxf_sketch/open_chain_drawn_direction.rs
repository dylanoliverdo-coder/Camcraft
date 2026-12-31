//! An open sketch chain with no side cuts in its drawn direction (#5606).
//! Gate map: covers app::operation (contour_sketch_open, contour_sketch_pick,
//! stamp), app::project.
//! Provenance: synthetic directed LINE entities on one DXF layer.

use super::review_direction::{entity_lines, four_mm_tool, placed_world, replace_drawing};
use super::*;

/// Two rows on the layer `edge`: Y10 drawn east, Y30 drawn west.
const ROWS: [((f64, f64), (f64, f64)); 2] = [((0.0, 10.0), (50.0, 10.0)), ((50.0, 30.0), (0.0, 30.0))];

/// Both rows, each picked by itself: a layer does not say that its lines are open runs (#9574).
fn rows_source(world: &World) -> SrcRef {
    let pick = |y| GeoSel { entity: "edge".into(), feature: FeatureSel::SketchChain(row_chain(world, y)) };
    SrcRef::Selection(vec![pick(10.0), pick(30.0)])
}

fn row_chain(world: &World, y: f64) -> ChainId {
    let (_, profile) = sketch::find(world, "edge").expect("profile");
    profile.data.chains().all().find(|chain| chain.sample(0.01).iter().all(|p| (p.y - y).abs() < 1e-6))
        .unwrap_or_else(|| panic!("row Y{y}")).id()
}

fn params(climb: bool, reverse: &[ChainId], side: Option<(ChainId, ChainSide)>) -> OpParams {
    let mut params = stock_contour_params();
    if let OpParams::Contour { climb: c, chain_overrides, .. } = &mut params {
        *c = climb;
        for chain in reverse {
            chain_overrides.push(ChainOverride { entity: "edge".into(), chain: *chain, side: None, reverse: true });
        }
        if let Some((chain, side)) = side {
            chain_overrides.push(ChainOverride { entity: "edge".into(), chain, side: Some(side), reverse: false });
        }
    }
    params
}

/// +1 east, -1 west: the sign of every feed move along the row at `y`.
fn row_direction(path: &camcraft_app::cl::Toolpath, y: f64) -> f64 {
    let along: Vec<f64> = path.moves.iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.y - y).abs() < 1e-6 && (m.to.y - y).abs() < 1e-6)
        .map(|m| m.to.x - m.from.x).filter(|dx| dx.abs() > 1e-9).collect();
    assert!(!along.is_empty(), "no cut along Y{y}");
    let east = along.iter().all(|dx| *dx > 0.0);
    assert!(east || along.iter().all(|dx| *dx < 0.0), "Y{y} cuts both ways: {along:?}");
    if east { 1.0 } else { -1.0 }
}

fn two_rows(tag: &str) -> (PathBuf, World, History) {
    let (dir, world, mut history, _) = placed_world(tag, &[(0.0, 10.0), (50.0, 10.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&ROWS));
    (dir, world, history)
}

fn generate(world: &World, history: &mut History, name: &str, params: OpParams) -> camcraft_app::cl::Toolpath {
    run(world, history, CreateOperation::new(world, name, TOOL, rows_source(world), params), "create");
    run(world, history, GenerateOperation::new(world, name), "generate");
    cached_path(world, name)
}

#[test]
fn open_centre_rows_cut_in_their_drawn_directions_for_either_climb() {
    let (dir, world, mut history) = two_rows("drawn-5606-rows");
    for climb in [true, false] {
        let name = format!("Rows{climb}");
        let path = generate(&world, &mut history, &name, params(climb, &[], None));
        assert_eq!(row_direction(&path, 10.0), 1.0, "climb={climb}: the Y10 row is drawn east");
        assert_eq!(row_direction(&path, 30.0), -1.0, "climb={climb}: the Y30 row is drawn west");
        for (y, word) in [(10.0, "drawn"), (30.0, "drawn")] {
            let label = label(&world, "edge", row_chain(&world, y));
            assert!(path.notes.iter().any(|n| n.starts_with(&label) && n.contains(word)),
                "a note names the direction of {label}: {:?}", path.notes);
        }
    }
    // The direction survives save and reopen: the cache stays current.
    let file = dir.join("drawn.camproj");
    project::save(&world, &file).expect("save");
    let fresh = new_world();
    project::load(&fresh, &file).expect("reopen");
    let back = cached_path(&fresh, "Rowsfalse");
    assert_eq!((row_direction(&back, 10.0), row_direction(&back, 30.0)), (1.0, -1.0));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn reverse_flips_one_open_centre_row_against_its_drawn_direction() {
    let (dir, world, mut history) = two_rows("drawn-5606-reverse");
    let west = row_chain(&world, 30.0);
    for climb in [true, false] {
        let path = generate(&world, &mut history, &format!("Rev{climb}"), params(climb, &[west], None));
        assert_eq!(row_direction(&path, 10.0), 1.0, "climb={climb}: the unreversed row keeps its drawn east");
        assert_eq!(row_direction(&path, 30.0), 1.0, "climb={climb}: Reverse turns the west row east");
        let label = label(&world, "edge", west);
        assert!(path.notes.iter().any(|n| n.starts_with(&label) && n.contains("reversed")), "{:?}", path.notes);
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn a_sided_open_row_still_rides_climb_order() {
    let (dir, world, mut history) = two_rows("drawn-5606-sided");
    let west = row_chain(&world, 30.0);
    // Left of the westbound row is south (Y28). A climb ride keeps the row's
    // material on its right, so it travels west; conventional travels east.
    for climb in [true, false] {
        let mut p = params(climb, &[], Some((west, ChainSide::Left)));
        if let OpParams::Contour { stock_to_leave, .. } = &mut p { *stock_to_leave = 0.0; }
        let path = generate(&world, &mut history, &format!("Sided{climb}"), p);
        assert_eq!(row_direction(&path, 10.0), 1.0, "the unset row keeps its drawn east");
        let ride = if climb { -1.0 } else { 1.0 };
        assert_eq!(row_direction(&path, 28.0), ride, "climb={climb}: the sided row rides climb order");
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn a_direction_only_redraw_stales_only_the_row_that_turns() {
    let (dir, world, mut history) = two_rows("drawn-5606-stale");
    let path = generate(&world, &mut history, "Rows", params(true, &[], None));
    assert_eq!(row_direction(&path, 30.0), -1.0);
    let entity = model::find_by_name(&world, "Rows").expect("rows");
    // The same rows drawn the same way: the cache stays current.
    replace_drawing(&world, &entity_lines(&ROWS));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
    // The Y30 row drawn east now: its cut turns, so the cache is stale.
    replace_drawing(&world, &entity_lines(&[ROWS[0], ((0.0, 30.0), (50.0, 30.0))]));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale, "a turned row is a different cut");
    run(&world, &mut history, GenerateOperation::new(&world, "Rows"), "regenerate");
    assert_eq!(row_direction(&cached_path(&world, "Rows"), 30.0), 1.0);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
