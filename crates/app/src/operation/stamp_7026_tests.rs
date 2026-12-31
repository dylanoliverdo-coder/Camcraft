//! #7026: the seam-arc salt moves the stamp of a 2D Contour only. A Face
//! keeps its stamp. Provenance: our own staleness design (see `stamp`),
//! the #6168 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::links::Links;
use crate::machining2d::{Lead, Side};
use crate::machining3d::Entry3D;
use crate::operation::{Height, HeightReference};
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-1000-4FL";

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
    let stock = StockShape::Box { dx: 32.0, dy: 32.0, dz: 22.0 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn contour() -> OpParams {
    OpParams::Contour {
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.0),
        retract_z: Height::of(HeightReference::TopOfStock, 5.0),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::TopOfModel, -8.0),
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        picks: Default::default(),
        finish: None,
        finish_feed: None,
    }
}

fn face() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        floor_stock: 0.0,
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

fn now_and_before(world: &World, params: &OpParams) -> (GenStamp, GenStamp) {
    let part = SrcRef::Entity("part".into());
    let now = current_stamp(world, TOOL, &part, params, "Op", None).expect("digest");
    SKIP_SEAM_ARC_SALT.with(|c| c.set(true));
    let old = current_stamp(world, TOOL, &part, params, "Op", None);
    SKIP_SEAM_ARC_SALT.with(|c| c.set(false));
    (now, old.expect("digest"))
}

#[test]
fn the_7026_salt_moves_a_contour_stamp_only() {
    let world = world();
    let (now, old) = now_and_before(&world, &contour());
    assert_ne!(now, old, "a 2D Contour cache saved before reads Stale");
    let (now, old) = now_and_before(&world, &face());
    assert_eq!(now, old, "a Face keeps its stamp");
}
