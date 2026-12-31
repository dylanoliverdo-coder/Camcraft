//! #5878: a 3D Pocket over a part whose stock is a blank imported as a
//! second model. The blank stands above the part's top, so the levels at
//! Z 23 and Z 20.3 cut only blank. Whether those cuts are a gouge is the
//! #1094 law: the stock's source model is judged as a part until the user
//! ticks "The source model is raw stock only" (`SetStockSourceOnly`).
//!
//! These tests pin both readings on the issue's fixture, and that the
//! tick takes only the blank out of the verdict: a cut into the part
//! itself is convicted with the tick on.
//!
//! Provenance: our own fixture (the 40 x 40 column of
//! `pocket3d_air_thin_stock.rs`, #5681), specced from the Prime Directive
//! and the #1094 entry of `RECOMMENDED.md`; no vendor material.
//!
//! A submodule of the `keep_law` directory suite (#3187), not a binary
//! of its own.
//!
//! Gate map (#5878): covers app::stock_source, app::operation (keep_law's
//! kept models, generate's Pocket3D arm), app::posting (the gouge line).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetStockSourceOnly,
};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_source::{stock_only_model, RAW_STOCK_ONLY};
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The catalog's 10 mm end mill, marked not centre-cutting (the face mill
/// of the #5681 fixture the issue was read on).
const TOOL: &str = "EM-1000-4FL";
const FM: &str = "FM";
/// The catalog's 8 mm end mill for the bore that cuts into the part.
const BORE_TOOL: &str = "EM-0800-4FL";
const HALF: f64 = 20.0;
const PART_TOP: f64 = 20.0;
const BLANK_TOP: f64 = 26.0;

/// The issue's job: a 40 x 40 part to Z 20, a 40 x 40 blank to Z 26
/// imported as a second model and copied into the stock, and the tools.
/// `raw_stock_only` ticks the stock page's checkbox on the blank.
fn job(raw_stock_only: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let lo = Point3::new(-HALF, -HALF, 0.0);
    h.execute(&world, ImportModel::from_mesh("part", cube(lo, Point3::new(HALF, HALF, PART_TOP))));
    h.execute(&world, ImportModel::from_mesh("blank", cube(lo, Point3::new(HALF, HALF, BLANK_TOP))));
    let shape = StockShape::FromModel { source: "blank".into() };
    h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    if raw_stock_only {
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("mark"));
    }
    let find = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, ..find(TOOL) }).expect("tool"));
    h.execute(&world, AddTool::new(&world, BORE_TOOL, find(BORE_TOOL)).expect("bore tool"));
    (world, h)
}

/// The issue's 3D Pocket: from the blank's top down to the part's top in
/// 3 mm steps with 0.3 mm left - levels Z 23 and Z 20.3, both above the
/// part.
fn pocket() -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.3,
        clearance_z: Height::fixed(BLANK_TOP + 20.0),
        retract_z: None,
        top_z: Height::fixed(BLANK_TOP),
        bottom_z: Height::fixed(PART_TOP),
        stepdown: 3.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// A milled bore of a 16 mm hole at the origin from the blank's top to
/// Z 15: 5 mm into the solid part, which models no hole there.
fn bore_into_the_part() -> OpParams {
    OpParams::Bore {
        entry: Entry3D::Plunge,
        pass_start: PassStart::Auto,
        break_through: None,
        strategy: Default::default(),
        links: Links::PLANAR,
        clearance_z: Height::fixed(BLANK_TOP + 20.0),
        retract_z: None,
        top_z: Height::fixed(BLANK_TOP),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes: vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius: 8.0,
            entry_z: BLANK_TOP,
            floor_z: PART_TOP - 5.0,
            through: false,
            stepped: false,
        }],
        picks: Default::default(),
    }
}

/// Create and generate `name` on the part; its verify findings.
fn generated(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Vec<String> {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    assert!(!tp.path.moves.is_empty(), "{name}: the op has a path");
    tp.warnings.iter().map(|w| format!("{w:?}")).collect()
}

fn gouges(warnings: &[String]) -> usize {
    warnings.iter().filter(|w| w.contains("Gouge")).count()
}

fn gouge_line(world: &World) -> Option<String> {
    posting::verification_gate(world).into_iter().find(|l| l.starts_with("gouge"))
}

fn post(world: &World, tag: &str) -> Result<(), String> {
    let out = std::env::temp_dir().join(format!("camcraft-5878-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let posted = posting::post_setup(world, &out).map(|_| ());
    let _ = std::fs::remove_file(&out);
    posted
}

/// The issue's reading, with the blank marked raw stock only: the levels
/// above the part's top cut only blank, so nothing is a gouge and the
/// program posts.
#[test]
fn a_3d_pocket_above_the_part_top_in_a_raw_stock_only_blank_is_no_gouge() {
    let (world, mut h) = job(true);
    assert_eq!(stock_only_model(&world), model::find_by_name(&world, "blank"), "the mark holds");
    let warnings = generated(&world, &mut h, "Rough", FM, pocket());
    assert_eq!(gouges(&warnings), 0, "cuts above the part's top were convicted: {:?}", warnings.first());
    assert_eq!(gouge_line(&world), None);
    let posted = post(&world, "marked");
    assert!(posted.is_ok(), "a legal program over the part was refused: {posted:?}");
}

/// The same job with the box unticked (the default, and the issue's
/// fixture): the blank is judged as a part (#1094), the cuts inside it
/// are refused, and the refusal names the blank and the checkbox.
#[test]
fn unmarked_the_blank_is_judged_and_the_refusal_names_the_raw_stock_tick() {
    let (world, mut h) = job(false);
    assert_eq!(stock_only_model(&world), None, "off is the default");
    let warnings = generated(&world, &mut h, "Rough", FM, pocket());
    assert!(gouges(&warnings) > 0, "the unmarked blank left the verdict with no word from the user");
    let line = gouge_line(&world).expect("the cut into the judged blank blocks the post");
    assert!(line.contains("'blank'") && line.contains(RAW_STOCK_ONLY), "the refusal does not say how to mark it: {line}");
    assert!(post(&world, "unmarked").is_err());
}

/// The tick takes the blank out of the verdict, never the part: a bore
/// 5 mm into the solid part on the same marked fixture is a gouge and
/// blocks the post.
#[test]
fn marked_a_cut_into_the_part_itself_is_still_convicted() {
    let (world, mut h) = job(true);
    let warnings = generated(&world, &mut h, "Bore", BORE_TOOL, bore_into_the_part());
    assert!(gouges(&warnings) > 0, "a bore 5 mm into the part went unjudged: {warnings:?}");
    assert!(gouge_line(&world).is_some(), "the program gate missed it");
    let why = post(&world, "deep").expect_err("a bore 5 mm into the part posted");
    assert!(why.contains("gouge"), "refused, but not as a gouge: {why}");
}
