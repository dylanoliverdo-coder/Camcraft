//! The salt of #9814 and #9822: which Trace and which Engrave read stale, and a path saved before that does not post.
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.

use flecs_ecs::prelude::World;

use super::SKIP_STOCK_MARK_SALT;
use crate::commands::{ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::{Point3, cube, quat_from_axis_angle, quat_mul};
use crate::operation::{EdgeFollow, EdgeFollowSide, FeatureSel, GeoSel, Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::schema::{Location, PatternKind};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};
use crate::verify::Warning;

const LINE: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n14\n11\n60\n21\n14\n0\nENDSEC\n0\nEOF\n";

/// The stamp now, and as a build before the salt wrote it.
fn stamps(world: &World, tool: &str, src: &SrcRef, p: &OpParams, setup: Option<&str>) -> (u64, u64) {
    let read = || current_stamp(world, tool, src, p, "Op", setup).expect("digest").0;
    let now = read();
    SKIP_STOCK_MARK_SALT.with(|c| c.set(true));
    let before = read();
    SKIP_STOCK_MARK_SALT.with(|c| c.set(false));
    (now, before)
}

/// The job of the issue: a block 30 high, a part 8 high, and mills with 8 mm of flute (the holder starts 38 over the tip).
fn job() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for (name, shank_d) in [("Necked", 4.0), ("Wide", 10.0)] {
        let tool = Tool { flute_len: 8.0, shank_d, shank_len: 30.0, ..mill.clone() };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    (world, h)
}

fn cut(kind: OpType, bottom: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    if let OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }
    | OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut p
    {
        (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(bottom), 22.0);
    }
    p
}

#[test]
fn only_a_mark_whose_stack_can_enter_the_stock_reads_stale() {
    let (world, mut h) = job();
    h.execute(&world, ImportDxf::from_bytes(&world, None, "line.dxf", LINE, &DxfOptions::default()).expect("import"));
    let setup = crate::setup::names(&world).into_iter().next();
    let salted = |tool: &str, src: &SrcRef, p: &OpParams| {
        let (now, before) = stamps(&world, tool, src, p, setup.as_deref());
        now != before
    };
    let block = SrcRef::Entity(crate::setup::stock_entity_name(&world, setup.as_deref()));
    for kind in [OpType::Trace, OpType::Engrave] {
        for tool in ["Necked", "Wide"] {
            assert!(salted(tool, &SrcRef::Stock, &cut(kind, 8.0)), "{kind:?}, {tool}: the shank starts at Z16: stale");
            assert!(salted(tool, &block, &cut(kind, 8.0)), "{kind:?}, {tool}: the stock by its name: stale");
            assert!(!salted(tool, &SrcRef::Stock, &cut(kind, 22.0)), "{kind:?}, {tool}: the flutes reach the top: kept");
        }
        // #9822: the raw stock stands to Z30 over the part.
        for tool in ["Necked", "Wide"] {
            assert!(salted(tool, &SrcRef::Entity("part".into()), &cut(kind, 7.0)), "{kind:?}, {tool}: the part under raw stock: stale");
            assert!(!salted(tool, &SrcRef::Entity("part".into()), &cut(kind, 22.0)), "{kind:?}, {tool}: the flutes reach the top: kept");
        }
        assert!(!salted("Necked", &SrcRef::Entity("line".into()), &cut(kind, 8.0)), "{kind:?}: a mark of a sketch: kept");
    }
    // An edge follow goes under its edge, whatever Bottom says.
    let mut follow = cut(OpType::Trace, 22.0);
    if let OpParams::Trace { edge, .. } = &mut follow {
        *edge = Some(EdgeFollow { radial: 4.0, depth: 1.0, side: EdgeFollowSide::Left, keep: None });
    }
    assert!(salted("Necked", &SrcRef::Entity("part".into()), &follow), "an edge follow: stale");
    assert!(!salted("Necked", &SrcRef::Stock, &seed_params(OpType::Slot.ordinal())), "a Slot has the salts of #9000 and #9716: kept");
}

#[test]
fn a_part_with_no_stock_keeps_its_stamp() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Necked", Tool { flute_len: 2.0, shank_d: 4.0, ..mill }).expect("tool"));
    let setup = crate::setup::names(&world).into_iter().next();
    let (now, before) = stamps(&world, "Necked", &SrcRef::Entity("part".into()), &cut(OpType::Trace, 1.0), setup.as_deref());
    assert_eq!(now, before, "the mark law alone reads it, as before");
}

/// The feeds are read at each copy of a folder, and beside a block that another folder shows (#9342). Such a block can stand higher
/// along the tool than the stock of the op, so the heights over that stock say nothing.
#[test]
fn a_mark_that_is_read_beside_another_block_reads_stale() {
    let clear = cut(OpType::Trace, 22.0);
    for (what, folder, stale) in [("no folder", None, false), ("its own folder", Some("Op"), true), ("the folder of another op ahead", Some("Ahead"), true)] {
        let (world, mut h) = job();
        for name in ["Ahead", "Op"] {
            h.execute(&world, CreateOperation::new(&world, name, "Necked", SrcRef::Stock, clear.clone()).expect("create"));
        }
        if let Some(member) = folder {
            let row = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 60.0 };
            h.execute(&world, CreatePatternFolder::new(&world, &row, Default::default(), &[member.to_owned()]).expect("folder"));
        }
        // An operation ahead shows a block only with a path.
        h.execute(&world, GenerateOperation::new(&world, "Ahead").expect("generate"));
        let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "Op").expect("op")).expect("operation");
        let (now, before) = stamps(&world, "Necked", &op.src, &op.params, op.setup.as_deref());
        assert_eq!(now != before, stale, "{what}");
    }
}

#[test]
fn a_trace_saved_before_does_not_post() {
    saved_before(SrcRef::Stock, cut(OpType::Trace, 8.0));
}

/// #9822: the same on the part, 22 mm of raw stock over it.
#[test]
fn a_mark_on_a_part_saved_before_does_not_post() {
    for kind in [OpType::Trace, OpType::Engrave] {
        saved_before(top_of_the_part(), cut(kind, 7.0));
    }
}

/// The face at Z8 of the part of [`job`].
fn top_of_the_part() -> SrcRef {
    let world = job().0;
    let features = crate::model::features_of(&world, &crate::model::find_by_name(&world, "part").expect("part")).expect("features");
    let face = features.faces.iter().find(|f| f.normal[2] > 0.999 && (f.offset - 8.0).abs() < 1e-6).expect("the top").id;
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face) }])
}

/// Setup2 takes the uncut `shape` of Setup1. It lies along Y with its true top at Z `dia`, turned by `turn` degrees about its own axis.
fn carried(shape: StockShape, dia: f64, turn: f64) -> (World, History) {
    let (world, mut h) = (crate::world::new_world(), History::default());
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Necked", Tool { flute_len: 8.0, shank_d: 4.0, shank_len: 30.0, ..mill }).expect("tool"));
    let rot = quat_mul(quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2), quat_from_axis_angle(2, turn.to_radians()));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, shape, Location { pos: Point3::new(0.0, -60.0, dia / 2.0), rot }).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    (world, h)
}

/// A mark whose neck starts `under` the true top of a stock with its top at Z `dia`.
fn neck_under(kind: OpType, dia: f64, under: f64) -> OpParams {
    let mut p = cut(kind, dia - 8.0 - under);
    if let OpParams::Trace { clearance_z, retract_z, top_z, .. } | OpParams::Engrave { clearance_z, retract_z, top_z, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(dia + 30.0), Some(Height::fixed(dia + 15.0)), Height::fixed(dia));
    }
    p
}

/// The mesh of a round stands inside its circle: with a side of the mesh on top (a turn of 5.625 degrees), its top is 0.24 mm under the true
/// top of a 100 mm bar and 0.72 mm under that of a 300 mm bar (#9412). The laws read the true top, so a neck between the two is held.
#[test]
fn a_mark_on_a_carried_round_saved_before_does_not_post() {
    let bar = |dia: f64, turn: f64| carried(StockShape::Cylinder { diameter: dia, height: 120.0 }, dia, turn);
    let mut rows = Vec::new();
    for (dia, under) in [(300.0, 0.5), (100.0, 0.15)] {
        for turn in [5.625, 0.0] {
            rows.extend([OpType::Trace, OpType::Engrave].map(|kind| (dia, under, turn, kind)));
        }
    }
    let same = |&&(dia, under, turn, kind): &&(f64, f64, f64, OpType)| {
        let (now, before) = stamps(&bar(dia, turn).0, "Necked", &SrcRef::Stock, &neck_under(kind, dia, under), Some("Setup2"));
        now == before
    };
    let kept: Vec<_> = rows.iter().filter(same).collect();
    assert!(kept.is_empty(), "a path saved before reads Ok (diameter, neck under the top, turn, kind): {kept:?}");
    for (dia, under, turn, kind) in rows {
        let warnings = saved_from(bar(dia, turn), SrcRef::Stock, neck_under(kind, dia, under));
        assert!(warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{kind:?}, {dia} mm turned {turn}: made again, the neck is held");
    }
}

/// On a carried round no height is asked. A carried box is exact: its height test stays.
#[test]
fn each_mark_on_a_carried_round_reads_stale() {
    let salted = |shape: StockShape, dia: f64| {
        let (world, _h) = carried(shape, dia, 5.625);
        let (now, before) = stamps(&world, "Necked", &SrcRef::Stock, &neck_under(OpType::Trace, dia, -20.0), Some("Setup2"));
        now != before
    };
    assert!(salted(StockShape::Cylinder { diameter: 100.0, height: 120.0 }, 100.0), "a round: stale");
    assert!(!salted(StockShape::Box { dx: 100.0, dy: 100.0, dz: 120.0 }, 100.0), "a box, and the flutes reach over it: kept");
}

fn saved_before(src: SrcRef, params: OpParams) {
    saved_from(job(), src, params);
}

/// The file holds what the build before wrote: its stamp, and a path with no finding. Returns the findings of this build.
fn saved_from((world, mut h): (World, History), src: SrcRef, params: OpParams) -> Vec<Warning> {
    h.execute(&world, CreateOperation::new(&world, "Op", "Necked", src, params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generate"));
    let e = crate::model::find_by_name(&world, "Op").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let (now, before) = stamps(&world, "Necked", &op.src, &op.params, op.setup.as_deref());
    assert_ne!(now, before);

    let cache = crate::model::toolpath_of(&world, &e).expect("path");
    e.entity_view(&world).set(crate::schema::Toolpath::new(cache.path, Vec::new()));
    let file = std::env::temp_dir().join(format!("camcraft-9814-{}-{now}.camproj", std::process::id()));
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
    cache.warnings
}
