//! #7211: the machine power gate charges a 2D Pocket pass the depth that
//! it bites in the stock the operations ahead leave. A floor pass that
//! takes the skin a rough left is not held on a 1.1 kW spindle; the rough
//! itself, and a pass into fresh material behind it, still are.
//!
//! Gate map (M4.4): covers app::cutting, app::cutting_bite, app::machine, app::rest.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SetStock, SetWorkMaterial};
use camcraft_app::machine::{Machine, check_document};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::cutting_bite::Bite;
use camcraft_app::{cutting, cutting_bite, model};

const TOOL: &str = "EM-1000-4FL";
const SKIN: f64 = 0.127;

fn tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry")
}

/// A one-level zigzag pocket over the whole stock, `top` to `bottom`.
fn pocket(top: f64, bottom: f64, floor_stock: f64) -> OpParams {
    OpParams::Pocket {
        floor_stock,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// Stock 60 x 60 x 20 of 6061. "Rough" clears 20 -> 15 leaving a
/// 0.127 mm floor; "Floor" takes that skin to 15 with the same numbers;
/// "Deeper" then cuts fresh material 15 -> 10 at the same feed.
fn doc() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, TOOL, tool()).expect("tool"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"));
    for (name, params) in [
        ("Rough", pocket(20.0, 15.0, SKIN)),
        ("Floor", pocket(20.0, 15.0, 0.0)),
        ("Deeper", pocket(15.0, 10.0, 0.0)),
    ] {
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    world
}

fn bite(world: &World, name: &str) -> Option<Bite> {
    let e = model::find_by_name(world, name).expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    let cache = model::toolpath_of(world, &e).expect("toolpath");
    cutting_bite::bitten(world, name, &op, &tool(), &cache.path.moves)
}

#[test]
fn a_floor_skin_pass_is_not_held_but_full_depth_cuts_are() {
    let world = doc();
    let t = tool();
    let nominal = cutting::power_of(&pocket(20.0, 15.0, 0.0), &t, WorkMaterial::Aluminium6061)
        .expect("a stated pocket claims an estimate");
    // The nominal (stepdown x D) estimate is over the 1.1 kW motor: the
    // number the issue saw for the floor pass.
    assert!(nominal.kw > 1.1, "{nominal:?}");

    // Nothing cut ahead of the rough: no read, the nominal stands.
    assert_eq!(bite(&world, "Rough"), None);
    // The floor pass bites the skin, far under its 5 mm stepdown, and
    // the grid's wall allowance (one cell).
    let floor = bite(&world, "Floor").expect("the stock ahead reads");
    assert!((SKIN - 1e-6..1.0).contains(&floor.floor) && floor.skin < 1.0, "floor bite {floor:?}");
    let at_bite = cutting_bite::power_bitten(&pocket(20.0, 15.0, 0.0), &t, WorkMaterial::Aluminium6061, t.rpm, floor)
        .expect("the bite claims an estimate");
    assert!(at_bite.kw < 0.5 && at_bite.mrr < nominal.mrr / 5.0, "{at_bite:?}");
    // Fresh material under the rough: the whole stepdown.
    let deeper = bite(&world, "Deeper").expect("the stock ahead reads");
    assert!(deeper.floor >= 5.0 - 1e-9, "deeper bite {deeper:?}");

    let m = Machine { model: "Tormach-like".into(), spindle_power: Some(1.1), ..Default::default() };
    let c = check_document(&world, &m).expect("checks");
    let held = |op: &str| c.problems.iter().any(|p| p.starts_with(&format!("{op}: spindle power estimated")));
    assert!(held("Rough"), "{:?}", c.problems);
    assert!(held("Deeper"), "{:?}", c.problems);
    assert!(!held("Floor"), "{:?}", c.problems);
}

/// #9847: a suppressed operation ahead is not in the program, so its cut lowers no
/// estimate: the pass meets the full depth, and the nominal one stands.
#[test]
fn a_suppressed_cut_ahead_gives_no_smaller_bite() {
    let world = doc();
    let mut h = History::default();
    assert!(bite(&world, "Floor").is_some(), "Rough is in the program");
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Rough", true).expect("suppress"));
    assert_eq!(bite(&world, "Floor"), None);
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Rough", false).expect("unsuppress"));
    assert!(bite(&world, "Floor").is_some(), "back in the program");
}

/// An adaptive pass (ae = 0.2 D) that takes only a wall skin is charged
/// the skin's whole area (skin x nominal depth), at the thinner chip of
/// the skin's own width - not the skin area over D (one fifth of it).
#[test]
fn an_adaptive_wall_skin_is_charged_its_whole_area_at_its_own_chip() {
    let t = tool();
    let mut p = pocket(20.0, 15.0, 0.0);
    if let OpParams::Pocket { strategy, optimal_load, .. } = &mut p {
        *strategy = PocketStrategy::Adaptive;
        *optimal_load = 0.2;
    }
    let m = WorkMaterial::Aluminium6061;
    let full = cutting::power_of_rpm(&p, &t, m, t.rpm).expect("a stated adaptive claims an estimate");
    let skin = 0.8;
    let q = cutting_bite::power_bitten(&p, &t, m, t.rpm, Bite { floor: 0.0, skin }).expect("the skin claims");
    let want = skin * 5.0 * 1200.0;
    assert!((q.mrr - want).abs() < 1e-6 * want, "skin charged {} mm3/min, want {want}", q.mrr);
    assert!(q.kc > full.kc, "a skin {skin} mm wide has a thinner chip than 0.2 D: {q:?} vs {full:?}");
}

#[test]
fn a_pass_in_declared_stock_beside_the_carried_block_keeps_the_nominal_power_limit() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::geometry::Point3;
    use camcraft_app::operation::{FeatureSel, GeoSel};
    use camcraft_app::setup_stock::StockSource;

    // #9091 Row 2: Setup1 carries a 40 x 40 x 20 box (X -20..20). Setup2 takes
    // FromPrevious and declares a wider 100 x 40 x 20 box (X -50..50). A 2D Pocket
    // cutting in X 28..48 (strictly beside the carried block) must NOT be acquitted
    // by the carried grid: `bitten` returns None and the 1.1 kW spindle power gate holds it.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, TOOL, tool()).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock1"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock2"));

    let beside = camcraft_app::geometry::cube(Point3::new(28.0, -10.0, 0.0), Point3::new(48.0, 10.0, 15.0));
    h.execute(&world, camcraft_app::commands::ImportModel::from_mesh("beside", beside));
    let beside_e = model::find_by_name(&world, "beside").expect("beside");
    let feats = model::features_of(&world, &beside_e).expect("features");
    let top_face = feats.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    let src = SrcRef::Selection(vec![GeoSel { entity: "beside".into(), feature: FeatureSel::Face(top_face.id) }]);

    let p = pocket(20.0, 15.0, 0.0);
    h.execute(&world, CreateOperation::new(&world, "CutBeside", TOOL, src, p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "CutBeside").expect("generate"));

    assert_eq!(bite(&world, "CutBeside"), None, "distrusted prior must not acquit passes beside the carried block");
    let m = Machine { model: "Tormach-like".into(), spindle_power: Some(1.1), ..Default::default() };
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|msg| msg.starts_with("CutBeside: spindle power estimated")),
        "expected spindle power refusal for pass in declared stock beside carried block: {:?}",
        c.problems
    );
}

#[test]
fn a_carried_setup_with_no_declared_block_keeps_its_power_bite_reading() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;

    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, TOOL, tool()).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock1"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Rough", TOOL, SrcRef::Stock, pocket(20.0, 15.0, SKIN)).expect("create rough"));
    h.execute(&world, GenerateOperation::new(&world, "Rough").expect("gen rough"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, CreateOperation::new(&world, "Floor", TOOL, SrcRef::Stock, pocket(20.0, 15.0, 0.0)).expect("create floor"));
    h.execute(&world, GenerateOperation::new(&world, "Floor").expect("gen floor"));

    let floor = bite(&world, "Floor").expect("carried setup without a declared block still reads the carried skin");
    assert!((SKIN - 1e-6..1.0).contains(&floor.floor) && floor.skin < 1.0, "floor bite {floor:?}");

    let m = Machine { model: "Tormach-like".into(), spindle_power: Some(1.1), ..Default::default() };
    let c = check_document(&world, &m).expect("checks");
    assert!(!c.problems.iter().any(|p| p.starts_with("Floor: spindle power estimated")), "{:?}", c.problems);
}
