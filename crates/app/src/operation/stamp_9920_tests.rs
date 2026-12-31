//! #9920: the salts of #9000 and #9716 on a round bar that the setup takes from the setup before. The box of its mesh ends under the
//! true top, 0.24 mm on 100 mm and 0.72 mm on 300 mm, and the laws read the true top (#9412). A band that started between the two
//! was held on a new path, but a saved one stayed current and posted.
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.

use flecs_ecs::prelude::World;

use super::SKIP_WIDE_BAND_SALT;
use crate::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupStockSource, SetStock};
use crate::geo2d::Point2;
use crate::geometry::{Point3, quat_from_axis_angle, quat_mul};
use crate::operation::stamp_9716::SKIP_NECK_SALT;
use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::schema::Location;
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};

const LENGTH: f64 = 120.0;
const FLUTE: f64 = 8.0;
/// The turn of the bar about its own axis, in degrees: the middle of a side of the mesh on top, and a corner.
const SIDE: f64 = 5.625;
const CORNER: f64 = 0.0;
/// The tool of each salt: a shank wider than the cutter (#9000), and a neck in the kerf (#9716).
const TOOLS: [&str; 2] = ["Wide", "Necked"];

/// A bar that lies along Y on Z0, so its true top is at Z `dia`.
fn lying(dia: f64, turn: f64) -> (StockShape, Location) {
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let rot = quat_mul(lay, quat_from_axis_angle(2, turn.to_radians()));
    (StockShape::Cylinder { diameter: dia, height: LENGTH }, Location { pos: Point3::new(0.0, -LENGTH / 2.0, dia / 2.0), rot })
}

/// Setup2 with the uncut stock of Setup1, and 6 mm mills with 8 mm of flute. Their holder is far over the stock.
fn job((shape, at): (StockShape, Location)) -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for (name, shank_d) in TOOLS.into_iter().zip([10.0, 4.0]) {
        let tool = Tool { flute_len: FLUTE, shank_d, shank_len: 40.0, holder_d: 20.0, holder_len: 25.0, ..mill.clone() };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    (world, h)
}

/// One level along the crest. The shank or the neck starts `under` mm under `top`.
fn slot(top: f64, under: f64) -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
        (*a, *b) = (Point2::new(0.0, -30.0), Point2::new(0.0, 30.0));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - under - FLUTE));
        (*width, *stepdown) = (6.0, 20.0);
    }
    p
}

/// The stamp now, and as a build before the salt of `tool` wrote it.
fn stamps(world: &World, tool: &str, p: &OpParams) -> (u64, u64) {
    let read = || current_stamp(world, tool, &SrcRef::Stock, p, "Op", Some("Setup2")).expect("digest").0;
    let now = read();
    let salt = if tool == "Wide" { &SKIP_WIDE_BAND_SALT } else { &SKIP_NECK_SALT };
    salt.with(|c| c.set(true));
    let before = read();
    salt.with(|c| c.set(false));
    (now, before)
}

#[test]
fn a_path_on_a_carried_round_that_was_saved_before_does_not_post() {
    let mut posted = Vec::new();
    for (dia, turn, under) in [(300.0, SIDE, 0.5), (300.0, SIDE, 0.15), (100.0, SIDE, 0.15), (300.0, CORNER, 0.15), (100.0, CORNER, 0.15)] {
        for tool in TOOLS {
            let row = format!("{tool}, {dia} mm turned {turn}, {under} mm under the top");
            let (world, mut h) = job(lying(dia, turn));
            h.execute(&world, CreateOperation::new(&world, "Op", tool, SrcRef::Stock, slot(dia, under)).expect("create"));
            h.execute(&world, GenerateOperation::new(&world, "Op").expect("generate"));
            crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err(&row);
            let e = crate::model::find_by_name(&world, "Op").expect("op");
            let op = crate::model::operation_of(&world, &e).expect("operation");
            let (now, before) = stamps(&world, tool, &op.params);

            // The file holds what the build before wrote: its stamp, and a path with no finding.
            let cache = crate::model::toolpath_of(&world, &e).expect("path");
            e.entity_view(&world).set(crate::schema::Toolpath::new(cache.path, Vec::new()));
            let file = std::env::temp_dir().join(format!("camcraft-9920-{}-{now}.camproj", std::process::id()));
            crate::project::save(&world, &file).expect("save");
            let text = std::fs::read_to_string(&file).expect("read");
            let stamp = format!("\"stamp\": {now}");
            assert_eq!(text.matches(&stamp).count(), 1, "{row}: the file holds the stamp one time");
            std::fs::write(&file, text.replace(&stamp, &format!("\"stamp\": {before}"))).expect("write");
            let old = crate::world::new_world();
            let loaded = crate::project::load(&old, &file);
            let _ = std::fs::remove_file(&file);
            loaded.expect("load");
            let status = status_of(&old, &crate::model::find_by_name(&old, "Op").expect("op"));
            match crate::posting::post_setup_unwritten(&old) {
                Ok(_) => posted.push(format!("{row}: {status:?}")),
                Err(e) => {
                    assert!(e.contains("Op: inputs moved since generation"), "{row}: {e}");
                    assert_eq!(status, OpStatus::Stale, "{row}");
                }
            }
        }
    }
    assert!(posted.is_empty(), "these old files post:\n{}", posted.join("\n"));
}

/// The top of a box is exact, so its height test stays.
#[test]
fn a_carried_box_keeps_its_height_test() {
    let (world, _h) = job((StockShape::Box { dx: 100.0, dy: LENGTH, dz: 30.0 }, Location::default()));
    for tool in TOOLS {
        let salted = |under: f64| {
            let (now, before) = stamps(&world, tool, &slot(30.0, under));
            now != before
        };
        assert!(salted(0.15), "{tool}: under the top: stale");
        assert!(!salted(-0.5), "{tool}: over the top: kept");
    }
}
