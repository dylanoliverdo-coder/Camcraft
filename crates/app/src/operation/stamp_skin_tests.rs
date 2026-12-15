//! #5680: the skin-lift salt. A 3D Pocket that keeps less stock than an
//! operation ahead of it now feeds its links through that skin and has a
//! verify law judge its rapids, so a cache saved before the change reads
//! Stale and never posts its old rapids. The salt is scoped: the rough
//! ahead and a 2D Pocket keep their stamps, so no other cache churns.
//!
//! #6190 moved the salt: a rapid's own corner band stopped reading cleared,
//! so a cache saved under the #5680 law reads Stale too.
//!
//! Provenance: our own staleness design (see `stamp`); the issue's part.

use super::*;

use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{cube, Mesh, Point3, Triangle};
use crate::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::{catalog, ToolKind};

const TOOL: &str = "FACE D50 R4";

/// The salt a stamp saved under the #5680 skin law carries.
const SALT_5680: &[u8] = b"pocket3d-skin-lift-5680";

fn stamp_before_5680(world: &World, tool: &str, src: &SrcRef, params: &OpParams, name: &str, setup: Option<&str>) -> Option<GenStamp> {
    stamp_skin_era(world, tool, src, params, name, setup, b"")
}

/// The issue's part: a 160 x 160 x 15 base with a 60 x 40 tower to Z75.
fn part() -> Mesh {
    let mut facets = Vec::new();
    let base = cube(Point3::new(-80.0, -80.0, 0.0), Point3::new(80.0, 80.0, 15.0));
    facets.extend(base.facets[0..2].iter().cloned());
    facets.extend(base.facets[4..12].iter().cloned());
    let tower = cube(Point3::new(-30.0, -20.0, 15.0), Point3::new(30.0, 20.0, 75.0));
    facets.extend(tower.facets[2..12].iter().cloned());
    let o = [(-80.0, -80.0), (80.0, -80.0), (80.0, 80.0), (-80.0, 80.0)].map(|(x, y)| Point3::new(x, y, 15.0));
    let i = [(-30.0, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0)].map(|(x, y)| Point3::new(x, y, 15.0));
    for k in 0..4 {
        let (a, b, c, d) = (o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]);
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    }
    Mesh::from_facets(facets)
}

fn pocket3d(top: f64, bottom: f64, stepdown: f64, leave: f64, entry: Entry3D) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: crate::links::Links::ROUGH3D,
        stepover: 34.0,
        stock_to_leave: leave,
        clearance_z: Height::fixed(100.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown,
        feed: 3600.0,
        plunge_feed: 1200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry,
        helix_radius: 10.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn pocket2d() -> OpParams {
    OpParams::Pocket {
        rest: None,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        tilt: None,
        stepover: 20.0,
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::fixed(100.0),
        retract_z: None,
        top_z: Height::fixed(15.6),
        bottom_z: Height::fixed(15.001),
        stepdown: 0.6,
        feed: 3600.0,
        plunge_feed: 1200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 10.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// The rough leaving 0.3 on the tower, then the floor pass keeping none.
fn rough_then_floor() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog entry");
    tool.kind = ToolKind::BullNose;
    tool.diameter = 50.0;
    tool.corner_r = 4.0;
    tool.flute_len = 14.0;
    tool.shank_d = 40.0;
    tool.shank_len = 60.0;
    tool.holder_d = 63.0;
    tool.holder_len = 70.0;
    tool.flutes = Some(4);
    tool.center_cutting = false;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("the face mill"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 170.0, dy: 170.0, dz: 80.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("PART", part()));
    for (name, params) in [
        ("rough", pocket3d(80.0, 15.3, 6.0, 0.3, Entry3D::Helix)),
        ("floor", pocket3d(15.6, 15.001, 0.6, 0.0, Entry3D::Plunge)),
    ] {
        let cmd = CreateOperation::new(&world, name, TOOL, SrcRef::Entity("PART".into()), params);
        h.execute(&world, cmd.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    world
}

#[test]
fn the_salt_moves_only_a_3d_pocket_stamp_behind_a_thicker_leave() {
    let world = rough_then_floor();
    let src = SrcRef::Entity("PART".into());
    // The floor pass keeps 0 behind a rough that keeps 0.3: its stamp moves.
    let floor = pocket3d(15.6, 15.001, 0.6, 0.0, Entry3D::Plunge);
    let now = current_stamp(&world, TOOL, &src, &floor, "floor", None).expect("digests");
    let before = stamp_before_5680(&world, TOOL, &src, &floor, "floor", None).expect("digests");
    assert_ne!(now, before, "a 3D Pocket behind a thicker leave reads a new stamp");
    // Keeping the same leave as the rough: no skin, the stamp stays.
    let same = pocket3d(15.6, 15.001, 0.6, 0.3, Entry3D::Plunge);
    assert_eq!(current_stamp(&world, TOOL, &src, &same, "floor", None), stamp_before_5680(&world, TOOL, &src, &same, "floor", None));
    // The rough has nothing ahead: its stamp stays.
    let rough = pocket3d(80.0, 15.3, 6.0, 0.3, Entry3D::Helix);
    assert_eq!(current_stamp(&world, TOOL, &src, &rough, "rough", None), stamp_before_5680(&world, TOOL, &src, &rough, "rough", None));
    // A 2D Pocket in the floor's place keeps its stamp.
    let flat = pocket2d();
    assert_eq!(current_stamp(&world, TOOL, &src, &flat, "floor", None), stamp_before_5680(&world, TOOL, &src, &flat, "floor", None));
}

/// Saves the generated floor pass with the stamp of an older skin law and
/// loads it back: it reads Stale and the post refuses it.
fn floor_cache_of_old_law_reads_stale(salt: &[u8], tag: &str) {
    let world = rough_then_floor();
    let e = crate::model::find_by_name(&world, "floor").expect("the floor op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "the cache is current");
    let op = crate::model::operation_of(&world, &e).expect("op");
    let current = op.stamp.expect("generated").0;
    let old = stamp_skin_era(&world, &op.tool, &op.src, &op.params, "floor", op.setup.as_deref(), salt).expect("digests").0;
    assert_ne!(current, old);

    let path = std::env::temp_dir().join(format!("camcraft-{tag}-skin-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the floor op");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the old file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "floor").expect("the floor op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved under the {tag} law reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("floor: inputs moved since generation"), "{err}");
}

#[test]
fn a_floor_pass_cache_saved_before_5680_reads_stale_and_does_not_post() {
    floor_cache_of_old_law_reads_stale(b"", "pre-5680");
}

#[test]
fn a_floor_pass_cache_saved_under_the_5680_law_reads_stale_and_does_not_post() {
    // #6190: the 5680 law read a ball's or bull nose's own corner band as
    // cleared; a cache judged under it must not post its rapid.
    floor_cache_of_old_law_reads_stale(SALT_5680, "5680");
}

#[test]
fn the_6190_salt_moves_only_the_stamps_the_5680_salt_moved() {
    let world = rough_then_floor();
    let src = SrcRef::Entity("PART".into());
    let floor = pocket3d(15.6, 15.001, 0.6, 0.0, Entry3D::Plunge);
    let at_5680 = stamp_skin_era(&world, TOOL, &src, &floor, "floor", None, SALT_5680);
    assert_ne!(current_stamp(&world, TOOL, &src, &floor, "floor", None), at_5680, "a 3D Pocket behind a thicker leave moves again");
    let same = pocket3d(15.6, 15.001, 0.6, 0.3, Entry3D::Plunge);
    assert_eq!(current_stamp(&world, TOOL, &src, &same, "floor", None), stamp_skin_era(&world, TOOL, &src, &same, "floor", None, SALT_5680));
    let flat = pocket2d();
    assert_eq!(current_stamp(&world, TOOL, &src, &flat, "floor", None), stamp_skin_era(&world, TOOL, &src, &flat, "floor", None, SALT_5680));
}
