//! #9329: a rotary operation that starts under the bar, on the standing stock.
//! Its first tool axis points down, so a lower Z is not a lower start.
//! Gate map: covers app::operation::on_standing_top and app::operation::first_traverse_live.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{face, generate, low_tops};
use super::standing_stock_gaps::next;
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, at, model, new_world};
use crate::common::rotary_bar::{Kind, laid, params};
use camcraft_app::commands::{AlignPartToSetup, ChangeTool, ImportModel, SetSetupMachine, SetSetupWcsFromPivot, SetSetupWorkOffset, SetStock};
use camcraft_app::posting;
use camcraft_app::tools::Tool;
use camcraft_app::geometry::Mesh;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

/// The strips of the r6 wall (X-16 to X-2) whose normal is `from` degrees or
/// more from up. The lowest ones touch at the bottom line of the bar.
fn strips_from(world: &World, from: f64) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let (features, tris) = (model::features_of(world, &e).expect("features"), model::facets_of(world, &e).expect("facets"));
    let picks: Vec<GeoSel> = features
        .faces
        .iter()
        .filter(|f| {
            let points: Vec<_> = f.facets.iter().flat_map(|&i| [tris[i as usize].a, tris[i as usize].b, tris[i as usize].c]).collect();
            let n = points.len() as f64;
            let (y, z) = points.iter().fold((0.0, 0.0), |(y, z), p| (y + p.y / n, z + p.z / n));
            let on_wall = points.iter().all(|p| (-16.0 - 1e-6..=-2.0 + 1e-6).contains(&p.x));
            on_wall && y.hypot(z) > 5.0 && (z / y.hypot(z)).acos().to_degrees() >= from
        })
        .map(|f| GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert!(!picks.is_empty(), "strips {from} degrees from up");
    picks
}

/// Setup1 is a square block round the X axis, `side` wide and faced to `face_z`.
/// Setup2 is a block of 32 x 14 x 14 on the same axis, with a Rotary Parallel on
/// the lowest strips of the bar. A mill with a 4th axis about X runs the two.
fn job((length, side, face_z): (f64, f64, f64), clearance: f64) -> World {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "BN-0600");
    let stock = |h: &mut History, dx: f64, side: f64| {
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy: side, dz: side }, at(0.0, 0.0, -0.5 * side)).expect("stock"));
    };
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    stock(&mut h, length, side);
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(Height::fixed(45.0), face_z)).expect("face"));
    generate(&world, &mut h, "Face1");
    next(&world, &mut h, "Setup1", "Setup2", StockSource::Own);
    for (i, setup) in ["Setup1", "Setup2"].into_iter().enumerate() {
        h.execute(&world, SetSetupMachine::builtin(&world, setup, "Tormach 770MX + microARC 4").expect("machine"));
        h.execute(&world, SetSetupWcsFromPivot::new(&world, setup, Some([0.0; 3])).expect("the pivot"));
        h.execute(&world, SetSetupWorkOffset::new(&world, setup, Some(i + 1)).expect("offset"));
    }
    for tool in ["EM-0400-2FL", "BN-0600"] {
        let slow = Tool { rpm: 8000.0, ..super::catalog_tool(tool) };
        h.execute(&world, ChangeTool::new(&world, tool, slow).expect("a speed of the machine"));
    }
    stock(&mut h, 32.0, 14.0);
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid())));
    let mut p = params(Kind::Parallel);
    if let OpParams::RotaryParallel { clearance_z, bottom_z, .. } = &mut p {
        *clearance_z = Height::fixed(clearance);
        *bottom_z = Height::fixed(-6.2);
    }
    let picks = SrcRef::Selection(strips_from(&world, 140.0));
    h.execute(&world, CreateOperation::new(&world, "Rotary", "BN-0600", picks, p).expect("a rotary operation"));
    generate(&world, &mut h, "Rotary");
    world
}

/// Setup1 is a block of 32 x 14 x 14 from Z-5 to Z9, faced to 8.1. Setup2 takes what
/// is left and has the part turned 90 degrees about X, with the Rotary Parallel.
/// The faced top is then a side, 8.1 from the axis.
fn turned_job(clearance: f64) -> World {
    let (world, mut h) = (new_world(), History::default());
    for tool in ["EM-0400-2FL", "BN-0600"] {
        add_tool(&world, &mut h, tool);
        let slow = Tool { rpm: 8000.0, ..super::catalog_tool(tool) };
        h.execute(&world, ChangeTool::new(&world, tool, slow).expect("a speed of the machine"));
    }
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid())));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 14.0, dz: 14.0 }, at(0.0, 0.0, -5.0)).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(Height::fixed(45.0), 8.1)).expect("face"));
    generate(&world, &mut h, "Face1");
    next(&world, &mut h, "Setup1", "Setup2", StockSource::FromPrevious);
    for (i, setup) in ["Setup1", "Setup2"].into_iter().enumerate() {
        h.execute(&world, SetSetupMachine::builtin(&world, setup, "Tormach 770MX + microARC 4").expect("machine"));
        h.execute(&world, SetSetupWcsFromPivot::new(&world, setup, Some([0.0; 3])).expect("the pivot"));
        h.execute(&world, SetSetupWorkOffset::new(&world, setup, Some(i + 1)).expect("offset"));
    }
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side"));
    let mut p = params(Kind::Parallel);
    if let OpParams::RotaryParallel { clearance_z, bottom_z, .. } = &mut p {
        *clearance_z = Height::fixed(clearance);
        *bottom_z = Height::fixed(-6.2);
    }
    let picks = SrcRef::Selection(strips_from(&world, 140.0));
    h.execute(&world, CreateOperation::new(&world, "Rotary", "BN-0600", picks, p).expect("a rotary operation"));
    generate(&world, &mut h, "Rotary");
    world
}

/// #9330: a rotary kind reads the sides of a carried stock, and after a quarter turn
/// a side can be the face that Setup1 cut. 8.1 is between two cells of 0.25, so the
/// cells end at 8. The farthest corner is hypot(8.1, 7) from the axis: a start on it
/// is held, and so is one 0.03 inside.
#[test]
fn a_rotary_start_reads_the_whole_side_that_a_cut_left() {
    let top = 8.1f64.hypot(7.0);
    for (over, held) in [(-0.03, true), (0.0, true), (0.05, false)] {
        let tops = low_tops(&turned_job(top + over), "Rotary");
        assert_eq!(tops.len(), usize::from(held), "{over} over {top}: {tops:?}");
    }
}

/// The program that the post of the machine writes, or why it is held.
fn post(world: &World) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("camcraft-9329-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = posting::post_mounts(world, &dir.join("bar.nc")).map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    out.map(|files| files.iter().map(|f| f.posted.program.clone()).collect::<Vec<_>>().join("\n"))
}

/// How far the first tool axis of "Rotary" is from up, in degrees.
fn first_tilt(world: &World) -> f64 {
    let e = model::find_by_name(world, "Rotary").expect("the operation");
    let axis = model::toolpath_of(world, &e).expect("a path").path.moves[0].axis.expect("a rotary move has its axis");
    axis[2].clamp(-1.0, 1.0).acos().to_degrees()
}

/// The own block covers what stands of the first one, which fills it to its
/// corners (its Face takes nothing off): hypot(7, 7) = 9.899 from the axis. No other law holds this program,
/// so the start on the swept corner posted.
#[test]
fn a_rotary_start_under_the_bar_on_the_standing_stock_does_not_post() {
    let first = (32.0, 14.0, 7.0);
    let top = 7.0 * 2f64.sqrt();
    for (over, held) in [(0.0, true), (0.001, true), (0.0019, true), (0.01, false)] {
        let world = job(first, top + over);
        assert!(first_tilt(&world) > 128.0, "the start is under the bar: {}", first_tilt(&world));
        let tops = low_tops(&world, "Rotary");
        match post(&world) {
            Err(why) if held => {
                assert!(tops.len() == 1 && (tops[0] - top).abs() < 1e-9, "{over} over the top: {tops:?}");
                assert!(why.contains("Rotary") && why.contains("on the stock top at Z9.899"), "{over} over the top: {why}");
            }
            Ok(text) if !held => assert!(tops.is_empty() && text.contains("A-138.765"), "{over} over the top: {tops:?}\n{text}"),
            other => panic!("{over} over the top: {tops:?} {}", other.map_or_else(|why| why, |_| "posts".into())),
        }
    }
}

/// The job of the issue: a rim of 28.284 stands beside the own block. The path
/// law of #9175 holds this post at each clearance, so only the finding is read.
#[test]
fn a_rotary_start_under_the_bar_is_named_on_a_rim_beside_its_block() {
    let first = (60.0, 40.0, 19.0);
    let top = low_tops(&job(first, 12.0), "Rotary")[0];
    assert!((top - 20.0 * 2f64.sqrt()).abs() < 1e-9, "{top}");
    for (over, held) in [(0.0, true), (0.001, true), (0.01, false)] {
        let expected = if held { vec![top] } else { Vec::new() };
        assert_eq!(low_tops(&job(first, top + over), "Rotary"), expected, "{over} over the rim");
    }
}

/// The control: what stands is lower than the corners of the own block, so a
/// start on those corners is the choice of the user, as before.
#[test]
fn a_rotary_start_under_the_bar_on_its_own_block_is_judged_as_before() {
    let world = job((32.0, 13.0, 6.0), 7.0 * 2f64.sqrt());
    assert_eq!(low_tops(&world, "Rotary"), Vec::<f64>::new());
    post(&world).unwrap_or_else(|why| panic!("{why}"));
}
