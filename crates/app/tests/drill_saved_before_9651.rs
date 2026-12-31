//! #9651: a project saved before the drill's opening rapid moved inside the
//! cycle group holds a cached chain whose first recorded motion is the hole's
//! cut - a feed out of the tool-change position - when the clearance stands at
//! or below the R plane. The Drill stamp carries a salt since #9651, so those
//! paths load Stale and the post refuses them until the op is generated
//! again. A cache whose clearance stands over R keeps the generator's own
//! rapid (real length, chain unchanged) and loads Ok: the control.
//!
//! The fixture `fixtures/drill_opening_rapid_pre_9651.camproj` was recorded
//! by `record_the_pre_9651_fixture` on the tree before #9651
//! (`RECORD_PRE_9651_DRILL=1`, main at 35a7785693). Never record it again on
//! a later tree: it must hold the old law's path.
//!
//! The second fixture `fixtures/drill_refheights_pre_9651.camproj` carries
//! the reviews' BLOCKER rows: Drills whose heights are references - the
//! shape the panel makes - resolve to at-or-under the R plane and salt too;
//! the reference clearance over R keeps its stamp. RN is the pair the second
//! review named: the clearance reads from the stock, the R plane from the
//! model - the shape a fresh Drill takes from the panel. The world's part
//! stands beside the hole with its top at the stock top (Z40), so both
//! heights resolve to 42 and the clearance is not over R. The part does not
//! stand under the hole: the model is the part's final geometry, and a solid
//! part under the hole is a true gouge the post gate blocks. The fixture was
//! recorded once more on the same tree before #9651 when RN joined the rows;
//! it is never recorded on a later tree.
//!
//! The three clearances (50 at R, 45 under R, 60 over R) all stand above the
//! stock top (40), so #9585's under-stock gate holds nothing and the
//! regenerated document posts; the salt reads the R plane, not the stock.
//!
//! Gate map (M4.4): covers app::operation (the Drill stamp), app::project
//! (load), app::posting (the Stale refusal).
//! Lane shape: seconds.

use std::path::PathBuf;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

/// The stock top: every clearance of the three ops stands above it, so the
/// #9585 gate holds nothing and the regenerated document posts.
const STOCK_TOP: f64 = 40.0;
/// The R plane (`top_z`) of every op. The salt's comparison reads it.
const R_PLANE: f64 = 50.0;
const FLOOR: f64 = 10.0;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/drill_opening_rapid_pre_9651.camproj")
}

/// The reference-heights fixture: a project saved before #9651 whose Drill
/// heights are references, the shape the panel makes (a fresh Drill's R is a
/// reference and its clearance reads from the stock). The salt resolves the
/// heights as the generator reads them, so these rows pin the resolved
/// comparison, not the fixed words.
fn refheights_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/drill_refheights_pre_9651.camproj")
}

fn drill_tool() -> Tool {
    let mut t = catalog()
        .into_iter()
        .find(|(n, _)| *n == "DR-0400")
        .map(|(_, t)| t)
        .expect("catalog drill DR-0400");
    t.diameter = 5.0;
    t.shank_d = 5.0;
    t.rpm = 1800.0;
    t.feed = 180.0;
    // #84's reach law holds a drill to its usable flute: the 30 mm deep hole
    // needs a flute that reaches it, else generate refuses by name.
    t.flute_len = 40.0;
    t
}

/// One drill op at the stated heights, the hole 30 mm deep from the stock
/// top.
fn drill_op_with(clearance_z: Height, top_z: Height) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z,
        retract_z: None,
        top_z,
        bottom_z: Some(Height::fixed(FLOOR)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(20.0, 20.0),
            radius: 2.5,
            entry_z: STOCK_TOP,
            floor_z: FLOOR,
            through: false,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// One drill op at the stated clearance, the R plane fixed at `R_PLANE`.
fn drill_op(clearance_z: f64) -> OpParams {
    drill_op_with(Height::fixed(clearance_z), Height::fixed(R_PLANE))
}

/// The document as a user saved it before #9651: DR at the R plane, DU under
/// it, DO over it (the control whose chain the fix does not move).
fn saved_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("Haas"));
    for (name, clearance) in [("DR", R_PLANE), ("DU", R_PLANE - 5.0), ("DO", R_PLANE + 10.0)] {
        h.execute(
            &world,
            CreateOperation::new(&world, name, "5MM DRILL", SrcRef::Stock, drill_op(clearance)).expect("create"),
        );
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    world
}

/// The document as a user saved it before #9651 with reference heights: RR
/// carries both heights as references ("Top of stock" + 2, the shape the
/// panel makes - both resolve to the R plane at 42), RM mixes one reference
/// and one fixed height (both resolve to 42), RC is the control - a
/// reference clearance 8 over the stock top (48) over the fixed R plane
/// (42): over R the chain is unchanged and the stamp is kept - and RN is
/// the second review's pair: the clearance reads from the stock, the R
/// plane from the model, the shape a fresh Drill takes from the panel. The
/// part stands beside the hole with its top at the stock top, so both of
/// RN's heights resolve to 42 and the clearance is not over R.
fn saved_refheights_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    // The part of the reviews' probe, standing BESIDE the hole: its top at
    // the stock top (Z40), so "Top of model" + 2 resolves to the same 42 the
    // stock reference does. It does not stand under the hole: the model is
    // the part's final geometry, and a solid part under the hole would make
    // the program drill a hole the model does not have - a true gouge the
    // post gate blocks (and the sim's drill atom cuts the hole into the
    // stock, which the deviation then reads as cut below the model). Beside
    // the hole the drill cuts where the model has no material.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(-10.0, 20.0, STOCK_TOP))));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("Haas"));
    let at_r = Height::of(HeightReference::TopOfStock, 2.0);
    for (name, clearance, top) in [
        ("RR", at_r, at_r),
        ("RM", at_r, Height::fixed(STOCK_TOP + 2.0)),
        ("RC", Height::of(HeightReference::TopOfStock, 8.0), Height::fixed(STOCK_TOP + 2.0)),
        ("RN", at_r, Height::of(HeightReference::TopOfModel, 2.0)),
    ] {
        h.execute(
            &world,
            CreateOperation::new(&world, name, "5MM DRILL", SrcRef::Stock, drill_op_with(clearance, top)).expect("create"),
        );
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    world
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

#[test]
fn record_the_pre_9651_fixture() {
    // Records only on request, and only on a tree before #9651.
    if std::env::var_os("RECORD_PRE_9651_DRILL").is_none() {
        return;
    }
    let world = saved_world();
    for name in ["DR", "DU", "DO"] {
        assert_eq!(status(&world, name), OpStatus::Ok, "{name} generates clean on the old tree");
    }
    project::save(&world, &fixture()).expect("save the fixture");
}

#[test]
fn a_drill_saved_before_9651_loads_stale_and_does_not_post() {
    let world = new_world();
    project::load_noted(&world, &fixture()).expect("the fixture opens");
    // The salt reads the two heights as they stand: at or under the R plane
    // the cached chain moved (the opening rapid replaced the dropped
    // zero-length move), so those caches read Stale once.
    assert_eq!(status(&world, "DR"), OpStatus::Stale, "the clearance at the R plane must be generated again");
    assert_eq!(status(&world, "DU"), OpStatus::Stale, "the clearance under the R plane must be generated again");
    // Over R the generator's own rapid has real length and the chain is
    // unchanged: the control keeps its stamp.
    assert_eq!(status(&world, "DO"), OpStatus::Ok, "the clearance over the R plane keeps the generator's own approach");
    let err = posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a stale cache never posts");
    // The refusal names the first stale operation it reaches (DR, the first
    // op of the setup) and stops there: no NC file is written from a stale
    // cache.
    assert!(err.contains("DR: inputs moved since generation"), "{err}");
    // Generated again, every op follows the new law and the document posts.
    let mut h = History::default();
    for name in ["DR", "DU", "DO"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        assert_eq!(status(&world, name), OpStatus::Ok, "{name} after regenerate");
    }
    posting::post_setup_unwritten(&world).expect("it posts once generated again");
}

#[test]
fn record_the_pre_9651_refheights_fixture() {
    // Records only on request, and only on a tree before #9651.
    if std::env::var_os("RECORD_PRE_9651_DRILL").is_none() {
        return;
    }
    let world = saved_refheights_world();
    for name in ["RR", "RM", "RC", "RN"] {
        assert_eq!(status(&world, name), OpStatus::Ok, "{name} generates clean on the old tree");
    }
    project::save(&world, &refheights_fixture()).expect("save the fixture");
}

#[test]
fn a_drill_with_reference_heights_saved_before_9651_loads_stale_and_does_not_post() {
    let world = new_world();
    project::load_noted(&world, &refheights_fixture()).expect("the fixture opens");
    // The review's BLOCKER: a Drill whose heights are references - the shape
    // the panel makes - salts too. The salt resolves the heights as the
    // generator reads them: RR's two references resolve to the R plane (42
    // at 42) and RM's reference resolves to the same number - both chains
    // moved, both read Stale once.
    assert_eq!(status(&world, "RR"), OpStatus::Stale, "two reference heights at the R plane must be generated again");
    assert_eq!(status(&world, "RM"), OpStatus::Stale, "a reference and a fixed height at the R plane must be generated again");
    // The second review's pair: the clearance reads from the stock, the R
    // plane from the model - the shape a fresh Drill takes from the panel.
    // Both heights resolve (the part's top at the stock top), to 42 and 42:
    // the clearance is not over R, so the salt is written and the old path
    // reads Stale once.
    assert_eq!(status(&world, "RN"), OpStatus::Stale, "the panel's pair - clearance from the stock, R from the model - must be generated again");
    // The control: a reference clearance over R keeps the generator's own
    // approach, and its stamp.
    assert_eq!(status(&world, "RC"), OpStatus::Ok, "a reference clearance over the R plane keeps its stamp");
    let err = posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a stale cache never posts");
    // The refusal names the first stale operation it reaches (RR, the first
    // op of the setup) and stops there.
    assert!(err.contains("RR: inputs moved since generation"), "{err}");
    // Generated again, every op follows the new law and the document posts.
    let mut h = History::default();
    for name in ["RR", "RM", "RC", "RN"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        assert_eq!(status(&world, name), OpStatus::Ok, "{name} after regenerate");
    }
    posting::post_setup_unwritten(&world).expect("it posts once generated again");
}
