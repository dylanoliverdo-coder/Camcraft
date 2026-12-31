//! The scoped salt of #8755: the probe of "Probe work offset" in a setup that
//! takes the stock of the one before it. A cache made before #8755 can hold
//! the height of the setup's own old copy of the block, and its stamp read the
//! right stock already. So each such probe reads Stale once. A probe of a user
//! and a probe in a setup with its own stock keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

#[cfg(test)]
thread_local!(static BEFORE_9266: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #9266.
fn law_before_9266() -> bool {
    #[cfg(test)]
    let before = BEFORE_9266.get();
    #[cfg(not(test))]
    let before = false;
    before
}

#[cfg(test)]
thread_local!(static BEFORE_9432: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #9432.
fn law_before_9432() -> bool {
    #[cfg(test)]
    let before = BEFORE_9432.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// Whether the stock of a setup is so long that its grid has a larger cell than
/// the probe `op_name` needs. A stock that a setup turns can lie on any side, so
/// the longest side of each counts, its height too.
fn coarse_for_the_probe(world: &World, op_name: &str) -> bool {
    let tool = model::find_by_name(world, op_name).and_then(|e| model::operation_of(world, &e)).and_then(|op| model::find_by_name(world, &op.tool));
    let radius = tool.and_then(|e| model::tool_of(world, &e)).map_or(0.0, |t| t.diameter * 0.5);
    let fine = crate::stock_sim::auto_cell(radius, 0.0, 0.0);
    let long = |setup: Option<&str>| {
        crate::stock_sim::stock_bounds(world, setup).is_some_and(|(lo, hi)| {
            let side = (hi.x - lo.x).max(hi.y - lo.y).max(hi.z - lo.z);
            crate::stock_sim::auto_cell(radius, side, side) > fine
        })
    };
    long(None) || crate::setup::names(world).iter().any(|s| long(Some(s)))
}

/// Write the #8755 salt into `h` for the setup probe on a carried stock.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let managed = || model::find_by_name(world, op_name).is_some_and(|e| model::operation_meta_of(world, &e).setup_work_offset_probe);
    if !matches!(params, OpParams::Probe { .. }) || !managed() {
        return;
    }
    if super::stamp_stock::carried_heights_salt(world, setup) {
        h.write(b"setup-probe-on-the-carried-stock-8755");
    }
    let clipped = crate::rest::clipped_digest(world, op_name, setup);
    // #9432: a height made before it can be the one of a wall beside the touch.
    if !law_before_9432() && (clipped.is_some() || crate::rest::cuts_ahead(world, op_name, setup) || crate::rest::carried_placed_digest(world, op_name, setup).is_some()) && coarse_for_the_probe(world, op_name) {
        h.write(b"setup-probe-on-a-long-stock-9432");
    }
    // #8770: the cuts that stand in the stock of a setup in the same hold.
    if let Some(d) = clipped {
        h.write(b"setup-probe-after-a-cut-in-the-same-hold-8770");
        h.write_u64(d);
        // #9266: a height made before it came from a grid with no cell for the probe.
        if !law_before_9266() {
            h.write(b"setup-probe-resolved-9266");
        }
    } else if let Some(d) = crate::rest::carried_placed_digest(world, op_name, setup) {
        // #9266: carried pattern placements ahead of the setup probe.
        h.write(b"setup-probe-carried-pattern-9266");
        h.write_u64(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateSetup, History, SetSetupProbeWorkOffset, SetSetupStockSource, SetStock};
    use crate::operation::{SrcRef, current_stamp};
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;

    /// The stamps of the setup probe of Setup2, and of the same operation as a
    /// probe of a user.
    fn stamps(source: StockSource) -> [Option<crate::operation::GenStamp>; 2] {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "PRB-0400", tool).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
        }
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        let e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let op = model::operation_of(&world, &e).expect("op");
        let stamp = || current_stamp(&world, &op.tool, &SrcRef::Stock, &op.params, "ProbeWCS1", Some("Setup2"));
        let managed = stamp();
        let mut meta = model::operation_meta_of(&world, &e);
        meta.setup_work_offset_probe = false;
        e.entity_view(&world).set(meta);
        [managed, stamp()]
    }

    #[test]
    fn only_the_setup_probe_on_a_carried_stock_moves_its_stamp() {
        let [managed, own] = stamps(StockSource::FromPrevious);
        assert!(managed.is_some() && own.is_some());
        assert_ne!(managed, own, "an old cache of the setup probe reads stale");
        let [managed, own] = stamps(StockSource::Own);
        assert_eq!(managed, own, "its own stock: the target did not change");
    }

    /// #9432: the stamp now, and of a file from before, with a Face ahead or none.
    fn long_stock_stamps(length: f64, source: StockSource, cut: bool) -> [Option<crate::operation::GenStamp>; 2] {
        use crate::commands::{ActivateSetup, CreateOperation, RegenerateProgram, SetSetupWorkOffset};
        use crate::operation::{Height, HeightReference};
        let world = crate::world::new_world();
        let mut h = History::default();
        for name in ["PRB-0400", "EM-0400-2FL"] {
            let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let block = |dx: f64| StockShape::Box { dx, dy: 40.0, dz: 20.0 };
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, block(length), Default::default()).expect("stock"));
        if cut {
            let face = OpParams::Face {
                floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
                clearance_z: Height::of(HeightReference::TopOfStock, 25.0), cut_z: Height::fixed(19.6), top_z: None, stepdown: None,
                feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
            };
            h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("Face1"));
        }
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("G57"));
        if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
        }
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
        if source == StockSource::Own {
            h.execute(&world, SetStock::new(&world, block(30.0), Default::default()).expect("own"));
        }
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        h.execute(&world, RegenerateProgram::new(&world));
        let e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let op = model::operation_of(&world, &e).expect("op");
        let stamp = || current_stamp(&world, &op.tool, &SrcRef::Stock, &op.params, "ProbeWCS1", Some("Setup2"));
        let now = stamp();
        BEFORE_9432.set(true);
        let old_file = stamp();
        BEFORE_9432.set(false);
        assert!(now.is_some() && old_file.is_some(), "{length} mm, {source:?}: a stamp");
        [now, old_file]
    }

    #[test]
    fn a_probe_after_a_cut_on_a_long_stock_reads_stale_once() {
        for source in [StockSource::Own, StockSource::FromPrevious] {
            let [now, old_file] = long_stock_stamps(400.0, source, true);
            assert_ne!(now, old_file, "{source:?}: the height can be the one of a wall beside the touch");
            // A grid that is fine enough gives the height of before.
            let [now, old_file] = long_stock_stamps(250.0, source, true);
            assert_eq!(now, old_file, "{source:?}: a short stock");
        }
        let [now, old_file] = long_stock_stamps(400.0, StockSource::FromPrevious, false);
        assert_eq!(now, old_file, "no cut ahead: no grid is read");
    }

    #[test]
    fn no_folder_keeps_stamp_unchanged_and_pattern_folder_rotates_carried_and_clipped_stamps() {
        use crate::commands::{
            ActivateSetup, CreateOperation, CreatePatternFolder, EditPatternFolder, PatternEdit, RegenerateProgram, SetPatternInstanceEnabled,
            SetSetupWorkOffset,
        };
        use crate::operation::{Height, HeightReference, OpParams};
        use crate::schema::{PatternKind, PatternOrder};

        // Without any pattern folder, carried_placed_digest stays None (zero stamp shift).
        for source in [StockSource::Own, StockSource::FromPrevious] {
            let world = crate::world::new_world();
            let mut h = History::default();
            let probe = crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("catalog");
            let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("probe tool"));
            h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("mill tool"));
            h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            let face = OpParams::Face {
                floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
                clearance_z: Height::of(HeightReference::TopOfStock, 25.0), cut_z: Height::fixed(19.6), top_z: None, stepdown: None,
                feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
            };
            h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("Face1"));
            h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("G57"));
            if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
                h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
            }
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            if source == StockSource::Own {
                h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("own"));
            }
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
            h.execute(&world, RegenerateProgram::new(&world));

            assert_eq!(crate::rest::carried_placed_digest(&world, "ProbeWCS1", Some("Setup2")), None);

            // Putting Face1 in an active folder (both copy 1 on and copy 1 off) changes the stamp
            // relative to a pre-fix stamp that omitted pattern placement terms.
            let e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
            let op = model::operation_of(&world, &e).expect("op");
            let stamp = || current_stamp(&world, &op.tool, &SrcRef::Stock, &op.params, "ProbeWCS1", Some("Setup2"));
            let before_folder = stamp();
            // With no folder, only the height behind a clip came from another grid before.
            BEFORE_9266.set(true);
            let old_file = stamp();
            BEFORE_9266.set(false);
            assert_eq!(old_file != before_folder, source == StockSource::Own, "{source:?}: the stamp of a file from before #9266");
            let folder_cmd = CreatePatternFolder::new(
                &world,
                &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 1.0 },
                PatternOrder::ByTool,
                &["Face1".to_owned()],
            )
            .expect("folder");
            let folder = folder_cmd.name().to_owned();
            h.execute(&world, folder_cmd);
            h.execute(&world, RegenerateProgram::new(&world));
            let with_copy1_on = stamp();
            assert_ne!(with_copy1_on, before_folder, "{source:?}: pre-fix cache without folder term goes stale");

            h.execute(&world, SetPatternInstanceEnabled::new(&world, &folder, 1, false).expect("copy 1 off"));
            let with_copy1_off = stamp();
            assert_ne!(with_copy1_off, with_copy1_on);
            assert_ne!(with_copy1_off, before_folder);

            h.execute(
                &world,
                EditPatternFolder::new(&world, &folder, &PatternEdit { suppressed: Some(true), ..Default::default() }).expect("suppress"),
            );
            let suppressed = stamp();
            assert_eq!(suppressed, before_folder, "{source:?}: suppressed folder falls back to unfoldered stamp");
        }
    }
}
