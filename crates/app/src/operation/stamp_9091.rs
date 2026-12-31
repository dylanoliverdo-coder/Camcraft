//! The scoped salt of #9091: a setup-managed work-offset probe in a setup that
//! carries stock from an earlier one while declaring a stock extending beyond
//! the uncut carried stock (in XY, +Z, or at the probe column). A cache made
//! before #9091 could aim inside the declared block with `OpStatus::Ok`, so each
//! affected probe reads `Stale` once and cannot post before regeneration (which
//! surfaces the refusal). A probe in a setup with no declared block, or with a
//! declared block equal to or inside the uncut carried stock, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, `stamp_8755` pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

#[cfg(test)]
thread_local!(static BEFORE_9091: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn law_before_9091() -> bool {
    #[cfg(test)]
    let before = BEFORE_9091.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// Write the #9091 salt into `h` for a setup-managed probe whose setup declares
/// stock extending beyond the uncut carried stock.
pub(in crate::operation) fn write(
    world: &World,
    op_name: &str,
    setup: Option<&str>,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if law_before_9091() {
        return;
    }
    let OpParams::Probe { target, .. } = params else {
        return;
    };
    if !super::job::setup_probe_aim::is_setup_probe(world, op_name) {
        return;
    }
    if !(crate::setup_stock::uses_carried_stock(world, setup)
        && crate::setup_stock::has_declared_stock(world, setup))
    {
        return;
    }
    if super::carried_stock::declared_beyond_block(world, op_name, setup)
        || super::job::setup_probe_aim::declared_hits_above_uncut(world, setup, target[0], target[1])
    {
        h.write(b"setup-probe-beyond-carried-9091");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{
        ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History,
        SetSetupProbeWorkOffset, SetSetupStockSource, SetStock,
    };
    use crate::geometry::Point3;
    use crate::model;
    use crate::operation::{Height, OpParams, OpStatus, SrcRef, current_stamp, status_of};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;
    use crate::tools::catalog;

    fn at(x: f64, y: f64, z: f64) -> Location {
        Location { pos: Point3::new(x, y, z), ..Default::default() }
    }

    fn probe_stamp(world: &World) -> (u64, u64) {
        let e = model::find_by_name(world, "ProbeWCS1").expect("ProbeWCS1");
        let op = model::operation_of(world, &e).expect("op");
        let read = || {
            current_stamp(world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref())
                .expect("stamp")
                .0
        };
        let now = read();
        BEFORE_9091.set(true);
        let before = read();
        BEFORE_9091.set(false);
        (now, before)
    }

    #[test]
    fn old_probe_over_taller_declared_stock_opens_stale_once_and_equal_keeps_stamp() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe");
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("mill");
        h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("probe tool"));
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("mill tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s1"));
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::fixed(35.0), cut_z: Height::fixed(9.0), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));

        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("act2"));
        // First declare an equal 60x60x10 box: probe generates cleanly and keeps pre-#9091 stamp.
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("equal"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
        let (eq_now, eq_before) = probe_stamp(&world);
        assert_eq!(eq_now, eq_before, "declared box equal to carried block keeps pre-#9091 stamp");

        // Now simulate a pre-#9091 file whose Setup2 declared a taller 60x60x30 block and cached ProbeWCS1.
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, at(40.0, 20.0, 0.0)).expect("taller"));
        let (now, before) = probe_stamp(&world);
        assert_ne!(now, before, "probe over taller declared stock shifts stamp");

        let path = std::env::temp_dir().join(format!("camcraft-9091-probe-{}.camproj", std::process::id()));
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        // Put the pre-#9091 stamp into the saved file so it loads as an old main-era cache.
        let pe = model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let stored_stamp = model::operation_of(&world, &pe).expect("op").stamp.expect("stored").0;
        let updated = text.replacen(&format!("\"stamp\": {stored_stamp}"), &format!("\"stamp\": {before}"), 1);
        assert_ne!(updated, text, "replaced stored stamp");
        std::fs::write(&path, updated).expect("write");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let be = model::find_by_name(&back, "ProbeWCS1").expect("probe");
        assert_eq!(status_of(&back, &be), OpStatus::Stale, "old probe over taller declared stock must load Stale");
        let post_err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale probe must block post");
        assert!(post_err.contains("ProbeWCS1: inputs moved since generation"), "{post_err}");
        let gen_err = GenerateOperation::new(&back, "ProbeWCS1").map(|_| ()).expect_err("regenerate must refuse").to_string();
        assert!(gen_err.contains("cannot use declared stock beyond carried stock"), "{gen_err}");
    }
}
