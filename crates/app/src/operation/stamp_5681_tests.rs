//! #5681: a 3D Pocket on a stock read from a model is stamped with the
//! thin-stock salt. A cache saved before #5681 (it can hold an air plunge
//! through a thin flange, with no law (d4) verdict) reads Stale after a
//! load, and the post refuses it until the op is generated again. A box
//! stock's stamp does not move. Provenance: our own staleness design (see
//! `stamp`), the #3704 / #5609 pattern.

use super::*;

use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{cube, Point3};
use crate::links::Links;
use crate::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::catalog;

/// A 30 x 30 part under a 30 x 30 stock to Z 26 - read from a model body
/// (`from_model`) or as a box - and an Adaptive 3D Pocket, generated.
fn generated(from_model: bool) -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let block = |top: f64| cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, top));
    h.execute(&world, ImportModel::from_mesh("part", block(20.0)));
    let stock = if from_model {
        h.execute(&world, ImportModel::from_mesh("blank", block(26.0)));
        StockShape::FromModel { source: "blank".into() }
    } else {
        StockShape::Box { dx: 30.0, dy: 30.0, dz: 26.0 }
    };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM", t).expect("tool"));
    let params = OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(46.0),
        retract_z: None,
        top_z: Height::fixed(26.0),
        bottom_z: Height::fixed(20.0),
        stepdown: 3.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Rough", "EM", SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Rough").expect("generate"));
    world
}

/// The op's current stamp and the stamp a document saved before #5681
/// carries (the thin-stock salt off).
fn stamps(world: &World) -> (u64, u64) {
    let e = crate::model::find_by_name(world, "Rough").expect("op");
    let op = crate::model::operation_of(world, &e).expect("op");
    let current = op.stamp.expect("generated").0;
    let old = stamp_salted(world, &op.tool, &op.src, &op.params, "Rough", op.setup.as_deref(), GENERATOR_OUTPUT_VERSION, false)
        .expect("the old stamp digests")
        .0;
    (current, old)
}

#[test]
fn a_box_stock_pocket_keeps_its_stamp() {
    let world = generated(false);
    let (current, old) = stamps(&world);
    assert_eq!(current, old, "a box stock's sliced footprint is its silhouette: no churn");
}

#[test]
fn a_model_stock_pocket_saved_before_5681_reads_stale_and_does_not_post() {
    let world = generated(true);
    let e = crate::model::find_by_name(&world, "Rough").expect("op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "the regenerated cache is current");
    let (current, old) = stamps(&world);
    assert_ne!(current, old, "the salt separates a pre-#5681 cache from a fresh one");

    let path = std::env::temp_dir().join(format!("camcraft-5681-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the pocket");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the pre-#5681 file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "Rough").expect("the op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved before #5681 reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("Rough: inputs moved since generation"), "{err}");

    let mut h = History::default();
    h.execute(&back, GenerateOperation::new(&back, "Rough").expect("generate"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok, "generated again, the cache is current");
}
