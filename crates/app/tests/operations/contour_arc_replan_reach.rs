//! #9115: a whole-model Contour with an Arc entry after a pocket that clears
//! the stock only near the wall. The plan from the lower stock top starts its
//! arc further out than the plan that the stock was read over. There the stock
//! can still stand, and the axial drop to the arc went into it.
//!
//! Gate map (#9115): covers app::operation (generate, contour_first_plan,
//! contour_travel, top_stock).
//!
//! Provenance: our own synthetic block, sketch and program.

use super::*;
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{FeatureSel, GeoSel, OpType, seed_params};

/// The tool of the contour (D4) and the name it has in the document.
const SMALL: (&str, &str) = ("EM-0400-2FL", "small");
const STOCK: f64 = 28.5;

/// The corners of a square of half side `half`, turned by 45 degrees.
fn turned(half: f64) -> [(f64, f64); 4] {
    let r = half * std::f64::consts::SQRT_2;
    [(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)]
}

fn turned_block() -> Mesh {
    let o = turned(20.0);
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, None, TOP, true, &mut f);
    Mesh::from_facets(f)
}

/// A turned square of half side `half` as a closed sketch chain.
fn square_chain(world: &World, h: &mut History, half: f64) -> SrcRef {
    let verts: String = turned(half).iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect();
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nring\n90\n4\n70\n1\n{verts}0\nENDSEC\n0\nEOF\n"
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("square.dxf");
    std::fs::write(&path, dxf).expect("write dxf");
    h.execute(world, ImportDxf::new(world, None, &path, &DxfOptions::default()).expect("import"));
    let (_, sk) = camcraft_app::sketch::find(world, "square").expect("sketch");
    let chains = sk.data.chains().by_layer("ring");
    SrcRef::Selection(vec![GeoSel { entity: "square".into(), feature: FeatureSel::SketchChain(chains[0].id()) }])
}

/// The posted dives of the contour as (distance from the middle in the turned
/// frame, Z of the end), after a pocket to Top Z of half side `clear`; or the
/// refusal of the contour.
fn dives(sweep: f64, clear: f64, cc: bool) -> Result<Vec<(f64, f64)>, String> {
    dives_in(STOCK, TOP, sweep, clear, cc)
}

/// [`dives`] in a box stock to `stock`, with the pocket down to `floor`.
fn dives_in(stock: f64, floor: f64, sweep: f64, clear: f64, cc: bool) -> Result<Vec<(f64, f64)>, String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", turned_block()));
    let shape = StockShape::Box { dx: 180.0, dy: 180.0, dz: stock };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting: true, ..tool(TOOL) }).expect("tool"));
    h.execute(&world, AddTool::new(&world, SMALL.1, Tool { center_cutting: cc, ..tool(SMALL.0) }).expect("small tool"));

    let mut pocket = seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, strategy, entry, .. } = &mut pocket else {
        panic!("a pocket");
    };
    (*stepover, *stepdown, *strategy, *entry) = (4.0, 5.0, PocketStrategy::Zigzag, Entry3D::Plunge);
    (*clearance_z, *retract_z) = (Height::fixed(stock + 10.0), Some(Height::fixed(stock + 3.5)));
    (*top_z, *bottom_z) = (Height::fixed(stock), Height::fixed(floor));
    let chain = square_chain(&world, &mut h, clear);
    h.execute(&world, CreateOperation::new(&world, "Clear", TOOL, chain, pocket).expect("pocket"));
    h.execute(&world, GenerateOperation::new(&world, "Clear").expect("generate pocket"));

    let (_, _, mut op) = job(stock, cc);
    op.tool = SMALL.1.into();
    let OpParams::Contour { clearance_z, retract_z, bottom_z, stepdown, lead, links, .. } = &mut op.params else {
        panic!("a contour");
    };
    (*clearance_z, *retract_z) = (Height::fixed(stock + 10.0), Height::fixed(stock + 0.5));
    (*bottom_z, *stepdown, *lead) = (Height::fixed(21.0), 8.0, Lead::Perpendicular { length: 6.0 });
    (links.approach.arc_radius, links.approach.arc_sweep) = (40.0, sweep);
    h.execute(&world, CreateOperation::new(&world, "OP", SMALL.1, op.src.clone(), op.params.clone()).expect("create"));
    let (t, _) = operation::generate(&world, &op, "OP").map_err(|e| e.to_string())?;
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("sweep {sweep}, cleared to {clear}, centre-cutting {cc}: held: {e}"));
    let out = |x: f64, y: f64| (x.abs() + y.abs()) * std::f64::consts::FRAC_1_SQRT_2;
    Ok(t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (out(m.to.x, m.to.y), m.to.z)).collect())
}

/// Sweep, and the half side of the cleared square. The dive of the plan from
/// the lower top is 0.012, 0.304 and 0.191 mm outside of that square.
const ROWS: [(f64, f64); 3] = [(32.0, 44.4), (33.0, 44.6), (34.0, 45.2)];

#[test]
fn an_arc_that_starts_past_the_cleared_stock_is_refused() {
    for (sweep, clear) in ROWS {
        match dives(sweep, clear, false) {
            Err(e) => assert!(e.contains(CENTER_CUT_REFUSAL), "sweep {sweep}, cleared to {clear}: {e}"),
            Ok(ends) => panic!("sweep {sweep}, cleared to {clear}: posts, and its dives end at (out, Z) {ends:?}"),
        }
    }
}

#[test]
fn the_same_arc_posts_over_a_wide_clearing_or_with_a_centre_cutting_tool() {
    let mut wrong = Vec::new();
    for (sweep, clear, cc) in [(32.0, 60.0, false), (33.0, 60.0, false), (34.0, 60.0, false), (32.0, 44.4, true), (33.0, 44.6, true), (34.0, 45.2, true)] {
        let end = 21.0 + 40.0 * (1.0 - f64::to_radians(sweep).cos());
        match dives(sweep, clear, cc) {
            Ok(ends) if ends.iter().any(|(_, z)| (z - end).abs() < 1e-3) => {}
            other => wrong.push(format!("sweep {sweep}, cleared to {clear}, centre-cutting {cc}: no dive to Z{end:.3}: {other:?}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
