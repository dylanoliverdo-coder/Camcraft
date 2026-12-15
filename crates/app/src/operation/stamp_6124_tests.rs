//! #6124: the wall-reach salt moves the stamp of a whole-model 3D Pocket
//! and a whole-model Multi-Axis Rough only: a 3D Pocket on another source
//! and a Face keep theirs. Provenance: our own staleness design (see
//! `stamp`), the #5766 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::links::Links;
use crate::machining2d::{AdaptiveMethod, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::operation::Height;
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-1000-4FL";

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 32.0, dz: 22.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn pocket3d() -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: Height::fixed(2.0),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn multi_axis_rough() -> OpParams {
    OpParams::MultiAxisRough {
        links: Links::ROUGH3D,
        tolerance: 0.1,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: Height::fixed(2.0),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 1.0,
        shank_avoid: false,
        picks: Default::default(),
    }
}

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(21.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The stamp now, and as a document saved before the #6124 salt wrote it.
fn now_and_before(world: &World, src: &SrcRef, params: &OpParams) -> (GenStamp, GenStamp) {
    let now = current_stamp(world, TOOL, src, params, "Op", None).expect("digest");
    SKIP_WALL_REACH_SALT.with(|c| c.set(true));
    let old = current_stamp(world, TOOL, src, params, "Op", None);
    SKIP_WALL_REACH_SALT.with(|c| c.set(false));
    (now, old.expect("digest"))
}

#[test]
fn the_6124_salt_moves_whole_model_3d_pocket_and_multi_axis_rough_stamps_only() {
    let world = world();
    let part = SrcRef::Entity("part".into());
    let (now, old) = now_and_before(&world, &part, &pocket3d());
    assert_ne!(now, old, "a whole-model 3D Pocket cache saved before reads Stale");
    let (now, old) = now_and_before(&world, &part, &multi_axis_rough());
    assert_ne!(now, old, "a whole-model Multi-Axis Rough cache saved before reads Stale");
    let (now, old) = now_and_before(&world, &SrcRef::Stock, &pocket3d());
    assert_eq!(now, old, "a 3D Pocket on the stock keeps its stamp");
    let (now, old) = now_and_before(&world, &SrcRef::Stock, &face());
    assert_eq!(now, old, "a Face keeps its stamp");
}
