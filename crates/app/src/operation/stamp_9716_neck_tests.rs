//! The salt of #9716 reads the cutter that the laws read: the neck that is drawn on the tool (#852), and the widest sweep of a
//! Face (#8826). The pre-check of the pull request found the first one: with a wide stated shank over a drawn neck, a path saved
//! before stayed current and posted with the neck in solid stock.
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.

use flecs_ecs::prelude::World;

use super::SKIP_NECK_SALT;
use crate::commands::{AddTool, CreateIndexableMill, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock, SetToolCutter};
use crate::finishing3d::FinishPattern;
use crate::geometry::{Point3, cube};
use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};
use camcraft_tools::spun::SpunPoint;

/// The stamp now, and as a build before the salt wrote it.
fn stamps(world: &World, tool: &str, src: &SrcRef, p: &OpParams, op: &str, setup: Option<&str>) -> (u64, u64) {
    let read = || current_stamp(world, tool, src, p, op, setup).expect("digest").0;
    let now = read();
    SKIP_NECK_SALT.with(|c| c.set(true));
    let before = read();
    SKIP_NECK_SALT.with(|c| c.set(false));
    (now, before)
}

/// A 6 mm tool with 8 mm of flute and a 10 mm shank, 48 mm long.
fn wide(name: &str) -> Tool {
    let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    Tool { flute_len: 8.0, shank_d: 10.0, shank_len: 40.0, holder_d: 20.0, holder_len: 25.0, ..tool }
}

/// Adds `tool` with a neck drawn from `foot` to 35 over the tip, of radius `low` at its foot and `high` at its top.
fn add_necked(world: &World, h: &mut History, name: &str, tool: &Tool, (foot, low, high): (f64, f64, f64)) {
    let mut points = vec![(0.0, 0.0), (0.0, 3.0), (8.0, 3.0)];
    if foot > 8.0 {
        points.extend([(8.0, 5.0), (foot, 5.0)]);
    }
    points.extend([(foot, low), (35.0, high), (35.0, 5.0), (48.0, 5.0), (48.0, 0.0)]);
    h.execute(world, AddTool::new(world, name, tool.clone()).expect("tool"));
    let points = points.into_iter().map(|(z, r)| SpunPoint::line(z, r)).collect();
    h.execute(world, SetToolCutter::new(world, name, Some(points)).expect("drawn cutter"));
    let e = crate::model::find_by_name(world, name).expect("tool");
    assert!(!crate::tool_cutter::neck_of(world, &e, tool).is_empty(), "{name}: the laws read this neck");
}

fn block(world: &World, h: &mut History) {
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
}

fn slot(bottom: f64) -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    if let OpParams::Slot { clearance_z, top_z, bottom_z, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(30.0), Height::fixed(bottom));
    }
    p
}

fn salted(world: &World, tool: &str, p: &OpParams) -> bool {
    let (now, before) = stamps(world, tool, &SrcRef::Stock, p, "Op", None);
    now != before
}

/// A block 30 high.
#[test]
fn a_neck_drawn_under_a_wide_shank_reads_stale_where_it_can_enter_the_stock() {
    let world = crate::world::new_world();
    let mut h = History::default();
    let mill = wide("EM-0600-4FL");
    for (name, neck) in [("Drawn", (8.0, 2.0, 2.0)), ("Cone", (8.0, 1.5, 2.5)), ("High", (15.0, 2.0, 2.0)), ("Thick", (8.0, 4.0, 4.0))] {
        add_necked(&world, &mut h, name, &mill, neck);
    }
    block(&world, &mut h);
    assert!(salted(&world, "Drawn", &slot(10.0)), "the drawn neck starts at Z18: stale");
    assert!(!salted(&world, "Drawn", &slot(22.0)), "the flutes reach the top: kept");
    assert!(salted(&world, "Cone", &slot(10.0)), "a neck that is a cone: stale");
    assert!(salted(&world, "High", &slot(10.0)), "a neck from Z25: stale");
    assert!(!salted(&world, "High", &slot(16.0)), "a neck from Z31, over the top: kept");
    assert!(!salted(&world, "Thick", &slot(10.0)), "a neck wider than the cutter is of law (c5): kept");
}

/// Typed at its nominal 50 mm, the edges of this mill sweep 60 mm. A shank of 55 mm stands in the kerf of a Face, and only there.
#[test]
fn a_shank_under_the_widest_sweep_of_a_face_reads_stale() {
    let world = crate::world::new_world();
    let mut h = History::default();
    let part_of = |id: &str| crate::component_library::builtins().into_iter().find(|c| c.component.id() == id).expect("built-in");
    let (body, insert) = (part_of("builtin:body:face-mill-50-se1204"), part_of("builtin:insert:SEHT120408"));
    h.execute(&world, CreateIndexableMill::new(&world, "FM60", &body, Some(&insert), 4, &[]).expect("face mill"));
    let made = crate::model::find_by_name(&world, "FM60").and_then(|e| crate::model::tool_of(&world, &e)).expect("tool");
    let nominal = Tool { diameter: 50.0, shank_d: 55.0, shank_len: 60.0, holder_d: 80.0, holder_len: 25.0, ..made };
    assert!(nominal.swept_diameter() > 55.0, "the edges sweep past the shank");
    let flutes = nominal.flute_len;
    h.execute(&world, AddTool::new(&world, "FM50", nominal).expect("nominal size"));
    block(&world, &mut h);
    let face = |z: f64| {
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { cut_z, clearance_z, .. } = &mut p {
            (*cut_z, *clearance_z) = (Height::fixed(z), Height::fixed(50.0));
        }
        p
    };
    assert!(salted(&world, "FM50", &face(29.0 - flutes)), "the shank starts at Z29 in the kerf: stale");
    assert!(!salted(&world, "FM50", &face(30.0 - flutes)), "the flutes reach the top: kept");
    assert!(!salted(&world, "FM50", &slot(29.0 - flutes)), "each other kind plans with the typed diameter: kept");
}

/// The third row of the pre-check: the 3D Finish of the issue, with a 10 mm shank and a 4 mm neck drawn under it. The wide shank
/// stays over the block. The file holds what the build before wrote: its stamp, and a path with no finding.
#[test]
fn a_path_saved_before_with_a_drawn_neck_does_not_post() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    block(&world, &mut h);
    add_necked(&world, &mut h, "Necked", &wide("BN-0600"), (8.0, 2.0, 2.0));
    let mut params = seed_params(OpType::Finish3D.ordinal());
    if let OpParams::Finish3D { pattern, stepover, tolerance, clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
        (*pattern, *stepover, *tolerance) = (FinishPattern::Scallop, Some(2.0), 0.05);
        (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
        (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(8.0));
    }
    h.execute(&world, CreateOperation::new(&world, "Op", "Necked", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generate"));
    let e = crate::model::find_by_name(&world, "Op").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let (now, before) = stamps(&world, "Necked", &op.src, &op.params, "Op", op.setup.as_deref());
    let refusal = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("the neck is in stock");
    assert!(refusal.contains("shank/holder at move"), "{refusal}");

    let cache = crate::model::toolpath_of(&world, &e).expect("path");
    e.entity_view(&world).set(crate::schema::Toolpath::new(cache.path, Vec::new()));
    let file = std::env::temp_dir().join(format!("camcraft-9716-{}.camproj", std::process::id()));
    crate::project::save(&world, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    let stamp = format!("\"stamp\": {now}");
    assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
    std::fs::write(&file, text.replace(&stamp, &format!("\"stamp\": {before}"))).expect("write");
    let old = crate::world::new_world();
    let loaded = crate::project::load(&old, &file);
    let _ = std::fs::remove_file(&file);
    loaded.expect("load");
    let posted = crate::posting::post_setup_unwritten(&old).map(|_| ()).expect_err("a path saved before does not post");
    assert!(posted.contains("Op: inputs moved since generation"), "{posted}");
    assert_eq!(status_of(&old, &crate::model::find_by_name(&old, "Op").expect("op")), OpStatus::Stale);
}
