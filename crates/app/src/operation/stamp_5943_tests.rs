//! #5943: Multi-Axis Deburr is stamped with a scoped salt so a cache saved
//! before convex-corner riding reads Stale after load and cannot post until
//! regenerated, while every other operation kind (including 3D Deburr) keeps
//! its stamp unchanged. Provenance: our own staleness design (`stamp`), the
//! #3704 / #5766 / #5681 / #5636 scoped-salt pattern.

use crate::operation::stamp::*;
use crate::operation::*;

use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::finishing3d::{DeburrBreak, UnreachableEdges};
use crate::geometry::{cube, Point3};
use crate::multiaxis::DeburrAxisMode;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::catalog;

const CONE: &str = "CM-0600-90";

fn stamp_before_5943(world: &World, op: &crate::schema::Operation, name: &str) -> GenStamp {
    let old = super::at_version(2, || current_stamp(world, &op.tool, &op.src, &op.params, name, op.setup.as_deref()));
    old.expect("pre-#5943 stamp digests")
}

fn deburr_world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("plate", part));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::FromModel { source: "plate".into() }, Location::default()).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, CONE, tool).expect("tool"));
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM", em).expect("tool"));
    world
}

#[test]
fn unrelated_operations_keep_their_stamps_across_the_5943_salt() {
    let world = deburr_world();
    let mut h = History::default();
    let d3 = OpParams::Deburr {
        width: 0.5,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(1.0),
        feed: 500.0,
        plunge_feed: 100.0,
        exclude_edges: Vec::new(),
        min_edge_angle_deg: 30.0,
        exclude_holes: false,
        hole_min_diameter: 0.0,
        hole_max_diameter: 0.0,
        unreachable: UnreachableEdges::SkipWithNote,
        sizing: DeburrBreak::default(),
        picks: Default::default(),
    };
    let face = crate::operation::seed_params(crate::operation::OpType::Face.ordinal());
    h.execute(&world, CreateOperation::new(&world, "D3", CONE, SrcRef::Entity("plate".into()), d3).expect("op"));
    h.execute(&world, CreateOperation::new(&world, "F", "EM", SrcRef::Stock, face).expect("op"));
    for name in ["D3", "F"] {
        let e = crate::model::find_by_name(&world, name).expect("op");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let now = current_stamp(&world, &op.tool, &op.src, &op.params, name, op.setup.as_deref()).expect("digest");
        let old = stamp_before_5943(&world, &op, name);
        assert_eq!(now, old, "{name} stamp must not move across the #5943 salt");
    }
}

#[test]
fn a_multiaxis_deburr_cache_saved_before_5943_reads_stale_and_does_not_post() {
    let world = deburr_world();
    let mut h = History::default();
    let params = OpParams::MultiAxisDeburr {
        width: 0.5,
        clearance_z: Height::fixed(120.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(1.0),
        feed: 500.0,
        plunge_feed: 100.0,
        exclude_edges: Vec::new(),
        min_edge_angle_deg: 30.0,
        exclude_holes: false,
        hole_min_diameter: 0.0,
        hole_max_diameter: 0.0,
        unreachable: UnreachableEdges::SkipWithNote,
        sizing: DeburrBreak::default(),
        axis_mode: DeburrAxisMode::Axis5,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 30.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "MAD", CONE, SrcRef::Entity("plate".into()), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "MAD").expect("generate"));
    let e = crate::model::find_by_name(&world, "MAD").expect("op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "the generated cache is current");
    let op = crate::model::operation_of(&world, &e).expect("op");
    let current = op.stamp.expect("generated").0;
    let old = stamp_before_5943(&world, &op, "MAD").0;
    assert_ne!(current, old, "the #5943 salt separates a pre-change cache from a fresh one");

    let path = std::env::temp_dir().join(format!("camcraft-5943-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on Multi-Axis Deburr");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load pre-#5943 file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "MAD").expect("the op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved before #5943 reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("MAD: inputs moved since generation"), "{err}");

    let mut h = History::default();
    h.execute(&back, GenerateOperation::new(&back, "MAD").expect("generate"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok, "generated again, the cache is current");
}
