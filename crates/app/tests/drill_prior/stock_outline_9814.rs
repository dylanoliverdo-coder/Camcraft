//! #9814: a Trace or an Engrave of the outline of the stock, 22 mm deep on 8 mm of flute. The neck, or a shank wider than the
//! cutter, went through the stock over the flutes with no finding, and the program posted. The rows are the tables of the issue.
//!
//! #10008: the carried-stock rows - the stock comes from the setup before, the row runs in the setup that carries it, and the
//! rows answer as the upright ones.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.
//!
//! Gate map (#9814): covers sim::verify (kerf_reach, wide_reach, reach), app::operation (generate's mode, mark_law),
//! app::posting (the gate).

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, SetSetupStockSource, SetStock, SetStockSourceOnly};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting, setup};

struct Row {
    kind: OpType,
    /// Shank diameter and flute length of the 6 mm mill.
    shank_d: f64,
    flute_len: f64,
    bottom: f64,
    stepdown: f64,
    /// The Bottom of a Trace with a 12 mm mill that runs first.
    ahead: Option<f64>,
    /// The Y of a drawn line that is the source.
    line: Option<f64>,
    /// #10008: the stock is carried from the setup before (Setup2 takes it), the row runs in Setup2.
    carried: bool,
}

/// The steps of the issue with a neck of 4 mm.
const STEPS: Row = Row { kind: OpType::Trace, shank_d: 4.0, flute_len: 8.0, bottom: 8.0, stepdown: 22.0, ahead: None, line: None, carried: false };

fn params(kind: OpType, bottom: f64, step: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    let (OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }
    | OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }) = &mut p
    else {
        panic!("a Trace or an Engrave");
    };
    (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(bottom), step);
    p
}

/// The shank findings of the row, and what the post says.
fn run(row: &Row) -> (usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    if row.carried {
        // #10008: Setup2 carries the stock of Setup1, and the row runs in Setup2.
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried stock"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    } else {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    }
    let of = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    let mill = Tool { flute_len: row.flute_len, shank_d: row.shank_d, shank_len: 30.0, ..of("EM-0600-4FL") };
    h.execute(&world, AddTool::new(&world, "Mill", mill).expect("tool"));
    h.execute(&world, AddTool::new(&world, "Wide", of("EM-1200-2FL")).expect("tool"));
    let src = row.line.map_or(SrcRef::Stock, |y| {
        let head = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
        let dxf = format!("{head}0\nLINE\n8\n0\n10\n0\n20\n{y}\n11\n60\n21\n{y}\n0\nENDSEC\n0\nEOF\n");
        h.execute(&world, ImportDxf::from_bytes(&world, None, "line.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("import"));
        SrcRef::Entity("line".into())
    });
    let mut add = |name: &str, tool: &str, src: SrcRef, p: OpParams| {
        h.execute(&world, CreateOperation::new(&world, name, tool, src, p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    };
    if let Some(bottom) = row.ahead {
        add("Ahead", "Wide", SrcRef::Stock, params(OpType::Trace, bottom, 5.0));
    }
    add("Op", "Mill", src, params(row.kind, row.bottom, row.stepdown));
    let e = model::find_by_name(&world, "Op").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    let shank = warns.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    (shank, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn held(name: &str, row: &Row) {
    let (shank, posted) = run(row);
    assert!(shank > 0, "{name}: no shank finding");
    let refusal = posted.expect_err(name);
    assert!(refusal.contains("shank/holder at move") && refusal.contains("collides with the uncut stock"), "{name}: {refusal}");
}

fn clear(name: &str, row: &Row) {
    assert_eq!(run(row), (0, Ok(())), "{name}");
}

#[test]
fn a_stack_in_stock_over_the_flutes_holds_the_post() {
    for shank_d in [3.0, 4.0, 5.0, 6.0, 10.0] {
        held(&format!("one level, shank {shank_d}"), &Row { shank_d, ..STEPS });
    }
    held("Engrave", &Row { kind: OpType::Engrave, ..STEPS });
}

#[test]
fn levels_deeper_than_the_flutes_hold_the_post() {
    for step in [10.0, 9.0, 8.1] {
        held(&format!("two levels of {step}"), &Row { bottom: 30.0 - 2.0 * step, stepdown: step, ..STEPS });
    }
}

#[test]
fn an_outline_that_is_not_opened_deep_enough_holds_the_post() {
    held("opened to Z20", &Row { ahead: Some(20.0), ..STEPS });
}

#[test]
fn a_clear_trace_of_the_stock_posts() {
    clear("two levels of 8", &Row { bottom: 14.0, stepdown: 8.0, ..STEPS });
    for shank_d in [4.0, 6.0] {
        clear(&format!("levels of 5, shank {shank_d}"), &Row { shank_d, stepdown: 5.0, ..STEPS });
    }
    clear("24 mm of flute", &Row { flute_len: 24.0, ..STEPS });
    for floor in [8.0, 16.0] {
        clear(&format!("opened to Z{floor}"), &Row { ahead: Some(floor), ..STEPS });
    }
}

/// #10008: the three rows of the issue with a carried stock. The carried stock is read as the box it is, so the rows
/// answer as the upright ones: a shallow opening holds, and a deep opening or levels of 5 posts.
#[test]
fn the_rows_with_a_carried_stock_answer_as_upright() {
    let carried = |ahead: Option<f64>, stepdown: f64| Row { ahead, stepdown, carried: true, ..STEPS };
    held("carried, opened to Z28", &carried(Some(28.0), 22.0));
    held("carried, opened to Z20", &carried(Some(20.0), 22.0));
    clear("carried, opened to Z16", &carried(Some(16.0), 22.0));
    clear("carried, opened to Z8", &carried(Some(8.0), 22.0));
    clear("carried, levels of 5", &carried(None, 5.0));
}

/// The mark law keeps the drawn lines: one in air posts, and one through the block is held as before.
#[test]
fn a_drawn_line_keeps_the_mark_law() {
    clear("10 mm outside of the block", &Row { line: Some(30.0), ..STEPS });
    held("through the block", &Row { line: Some(14.0), ..STEPS });
}

/// A casting is the stock: a plate to Z5, a ridge to Z10 from Y0 to Y20, and a wall to Z40 that ends `gap` before it.
/// An Engrave 0.5 deep round the top face of the ridge, picked on the stock. 8 mm of flute, and a shank of `shank_d`.
/// Top of Part is that of the wall: the tool feeds down through the air.
fn on_a_casting(gap: f64, shank_d: f64) -> (usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let ends = [(-60.0, 0.0), (40.0, 0.0), (40.0, 5.0), (20.0, 5.0), (20.0, 10.0), (0.0, 10.0), (0.0, 5.0)];
    let wall = [(-gap, 5.0), (-gap, 40.0), (-60.0, 40.0)];
    let outline: Vec<(f64, f64)> = ends.into_iter().chain(wall).collect();
    let cast = Mesh::from_facets(camcraft_app::accessory::mesh::prism(&outline, -30.0, 30.0).expect("the casting"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 3.0))));
    h.execute(&world, ImportModel::from_mesh("cast", cast));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "cast".into() }, Default::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Mill", Tool { flute_len: 8.0, shank_d, shank_len: 40.0, ..mill }).expect("tool"));
    let entity = setup::stock_entity_name(&world, None);
    let e = model::find_by_name(&world, &entity).expect("stock");
    let f = model::features_of(&world, &e).expect("features");
    let ridge = f.faces.iter().find(|f| f.normal[2] > 0.999 && (f.offset - 10.0).abs() < 1e-6).expect("the ridge").id;
    let mut p = params(OpType::Engrave, 9.5, 40.0);
    if let OpParams::Engrave { top_z, .. } = &mut p {
        *top_z = Height::fixed(40.0);
    }
    let src = SrcRef::Selection(vec![GeoSel { entity, feature: FeatureSel::Face(ridge) }]);
    h.execute(&world, CreateOperation::new(&world, "Op", "Mill", src, p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generate"));
    let e = model::find_by_name(&world, "Op").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    let shank = warns.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    (shank, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// `main` posts each of these. A shank wider than the cutter was read as if all outside the picked loop were the part.
#[test]
fn a_clear_mark_on_a_casting_still_posts() {
    for (gap, shank_d) in [(20.0, 4.0), (20.0, 10.0), (20.0, 20.0), (6.0, 10.0), (4.0, 6.0)] {
        assert_eq!(on_a_casting(gap, shank_d), (0, Ok(())), "the wall {gap} away, shank {shank_d}");
    }
}

/// The rub test: the shank reaches 1 mm over the wall.
#[test]
fn a_shank_in_the_wall_of_a_casting_holds_the_post() {
    let (shank, posted) = on_a_casting(4.0, 10.0);
    assert!(shank > 0);
    let refusal = posted.expect_err("held");
    assert!(refusal.contains("collides with the uncut stock"), "{refusal}");
}
